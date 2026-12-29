//! buzz-store — Tienda de BuzzOS (interfaz gráfica de bpm, al estilo de la tienda de Windows 11)
use buzz_apps::{button, piezas::{self, glyph}, human, icons, root, run_app, sys, theme, Kind, SearchField};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, FontWeight, KeyDownEvent, SharedString, Window};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
enum Tab { Home, Browse, Library }

#[derive(Clone)]
struct Row { name: String, version: String, desc: String, repo: String, installed: Option<String>, depends: Vec<String>, size: u64, license: String }

struct Store {
    tab: Tab,
    rows: Vec<Row>,
    search: SearchField,
    selected: Option<String>,
    busy: bool,
    prog: sys::Progreso,
    log: SharedString,
    ok: bool,
    /// menú contextual sobre un paquete: (posición, nombre)
    menu: Option<(gpui::Point<gpui::Pixels>, String)>,
}

impl Row {
    fn upgradable(&self) -> bool { self.installed.as_ref().is_some_and(|v| v != &self.version && self.repo != "local") }
    fn category(&self) -> &'static str {
        let n = self.name.as_str();
        if n.ends_with("icon-theme") || n.contains("theme") { "Temas e iconos" }
        else if n.starts_with("buzz") || ["foot", "weston", "bedit", "bsvc", "sysfetch", "bpm", "bsh", "badmin", "binstall", "bpower", "bpm-server"].contains(&n) { "Aplicaciones" }
        else if ["mpv", "ffmpeg", "alsa-utils"].contains(&n) { "Multimedia" }
        else if ["brave-browser", "buzz-rdp", "curl", "wget", "openssh", "rsync", "wpa_supplicant", "iw", "dhcpcd", "ca-certificates", "linux-firmware-wifi"].contains(&n) { "Internet y redes" }
        else if ["git", "cmake", "llvm", "nasm", "jq"].contains(&n) || n.starts_with("python-") { "Desarrollo" }
        else if n.starts_with("lib") || n.ends_with("-dev") || n.contains("proto") { "Bibliotecas" }
        else if ["mesa", "wayland", "pixman", "cairo", "freetype", "fontconfig", "harfbuzz", "libdrm", "seatd"].iter().any(|x| n.starts_with(x)) { "Gráficos" }
        else { "Herramientas" }
    }
    fn icon(&self) -> Option<std::path::PathBuf> {
        // iconos para los paquetes propios de BuzzOS
        let own: &[&str] = match self.name.as_str() {
            "bedit" => &["accessories-text-editor", "text-editor"],
            "bpm" | "bpm-server" => &["system-software-install", "package-x-generic"],
            "bsvc" => &["preferences-system-services", "system-run", "utilities-system-monitor"],
            "buzz-apps" => &["system-file-manager", "org.gnome.Nautilus"],
            "buzz-desktop" => &["preferences-desktop", "user-desktop"],
            "buzz-installer" | "binstall" => &["system-os-installer", "system-software-install"],
            "buzz-shell" => &["preferences-desktop-theme", "user-desktop"],
            "sysfetch" => &["utilities-system-monitor", "computer"],
            "bpower" => &["system-shutdown", "system-log-out"],
            "badmin" => &["preferences-system", "system-settings"],
            "bsh" => &["utilities-terminal", "terminal"],
            n if n.ends_with("icon-theme") => &["preferences-desktop-icons", "preferences-desktop-theme"],
            // paquetes populares sin .desktop propio (o con un icono genérico mejor)
            "mpv" => &["mpv", "multimedia-video-player", "video-player"],
            "brave-browser" => &["brave-browser", "web-browser"],
            "buzz-rdp" => &["preferences-desktop-remote-desktop"],
            "ffmpeg" => &["applications-multimedia", "multimedia-video-player"],
            "alsa-utils" => &["audio-card", "multimedia-volume-control", "audio-volume-high"],
            "htop" => &["htop", "utilities-system-monitor"],
            "git" => &["git", "github-desktop", "applications-development"],
            "nano" => &["nano", "accessories-text-editor", "text-editor"],
            "tmux" => &["utilities-terminal", "terminal"],
            "curl" | "wget" => &["emblem-downloads", "folder-download", "network-transmit-receive"],
            "openssh" => &["network-server", "preferences-system-network"],
            "rsync" => &["folder-sync", "emblem-synchronizing", "network-transmit-receive"],
            "wpa_supplicant" | "iw" | "linux-firmware-wifi" => &["network-wireless", "preferences-system-network"],
            "ca-certificates" | "sudo" => &["security-high", "dialog-password", "preferences-system-privacy"],
            "zip" | "libarchive" => &["package-x-generic", "application-x-archive", "file-roller"],
            "jq" => &["text-x-script", "applications-development"],
            "tree" => &["folder", "inode-directory"],
            _ => &[],
        };
        let alt = format!("{}-app", self.name);
        let mut names: Vec<&str> = own.to_vec();
        names.push(self.name.as_str());
        names.push(alt.as_str());
        icons::icon_path(&names, 64)
    }
}

/// Icono del paquete o, si el tema no tiene, una baldosa con su inicial
fn pkg_icon(r: &Row, size: f32) -> AnyElement {
    match r.icon() {
        Some(p) => gpui::img(p).size(px(size)).flex_none().into_any_element(),
        None => {
            let (c, d) = theme::Tono::de(&r.name).da();
            div().size(px(size)).flex_none().rounded(px(size * 0.3)).bg(rgb(c)).flex().items_center().justify_center().text_size(px(size * 0.45)).font_weight(FontWeight::MEDIUM).text_color(rgb(d))
                .child(r.name.chars().next().unwrap_or('?').to_uppercase().to_string()).into_any_element()
        }
    }
}

impl Store {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut search = SearchField::new("Buscar", cx); search.width = 520.;
        let mut s = Store { tab: Tab::Home, rows: vec![], search, selected: None, busy: false, prog: sys::progreso(), log: "".into(), ok: true, menu: None };
        s.load();
        // «Desinstalar» del menú Inicio: la ficha del paquete al que pertenece ese archivo
        let a: Vec<String> = std::env::args().skip(1).collect();
        if let [o, f] = a.as_slice() { if o == "--owner" {
            let f = f.trim_start_matches('/');
            s.selected = std::fs::read_dir("/var/lib/bpm/local").into_iter().flatten().flatten()
                .find(|d| std::fs::read_to_string(d.path().join("files")).is_ok_and(|t| t.lines().any(|l| l == f))).map(|d| d.file_name().to_string_lossy().into_owned());
            if s.selected.is_none() { s.ok = false; s.log = "Esa aplicación no se instaló con un paquete.".into(); }
        } }
        s
    }

    fn load(&mut self) {
        let inst = sys::installed();
        let names: HashSet<_> = inst.iter().map(|p| p.name.clone()).collect();
        let mut rows: Vec<Row> = sys::available().into_iter().map(|(repo, e)| Row {
            installed: inst.iter().find(|p| p.name == e.info.name).map(|p| p.version.clone()),
            name: e.info.name, version: e.info.version, desc: e.info.description, repo, depends: e.info.depends,
            size: e.info.installed_size.unwrap_or(e.size), license: e.info.license,
        }).collect();
        // instalados que no están en ningún repo (p. ej. buzzos-base o paquetes locales)
        for p in inst {
            if !rows.iter().any(|r| r.name == p.name) {
                rows.push(Row { installed: Some(p.version.clone()), name: p.name, version: p.version, desc: p.description,
                    repo: "local".into(), depends: p.depends, size: p.installed_size.unwrap_or(0), license: p.license });
            }
        }
        rows.sort_by(|a, b| a.name.cmp(&b.name));
        let _ = names;
        self.rows = rows;
    }

    fn visible(&self) -> Vec<Row> {
        let q = self.search.text.to_lowercase();
        self.rows.iter().filter(|r| match self.tab { Tab::Library => r.installed.is_some(), _ => r.repo != "local" })
            .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.desc.to_lowercase().contains(&q))
            .cloned().collect()
    }

    /// Ejecuta bpm en segundo plano y recarga al terminar
    fn bpm(&mut self, args: Vec<String>, cx: &mut Context<Self>) {
        if self.busy { return; }
        // root usa bpm directamente; los administradores (grupo wheel), el ayudante badmin
        let root = sys::is_root();
        if !root && !in_wheel() { self.ok = false; self.log = "Instalar y desinstalar necesita una cuenta de administrador (grupo wheel).".into(); return; }
        self.busy = true;
        self.log = format!("$ bpm {}", args.join(" ")).into();
        let p = self.prog.clone(); *p.lock().unwrap() = (-1.0, String::new());
        buzz_apps::repinta_mientras(cx, |s: &Store| s.busy);
        let args2 = args.clone();
        cx.spawn(async move |this, cx| {
            let args = args2;
            let out = cx.background_executor().spawn({ let args = args.clone(); async move {
                let (cmd, a): (&str, Vec<&str>) = if root { ("bpm", args.iter().map(String::as_str).collect()) }
                    else { ("badmin", std::iter::once("pkg").chain(args.iter().map(String::as_str).filter(|a| *a != "-y")).collect()) };
                // con el índice viejo se pedirían versiones que el servidor ya no tiene: primero se refresca
                if matches!(args.first().map(String::as_str), Some("install" | "upgrade")) {
                    let up: Vec<&str> = if root { vec!["update"] } else { vec!["pkg", "update"] };
                    if let Ok((false, o, e)) = sys::run_progreso(cmd, &up, &p) { return format!("ERROR\n{o}{e}"); }
                }
                match sys::run_progreso(cmd, &a, &p) { Ok((true, o, e)) => o + &e, Ok((false, o, e)) => format!("ERROR\n{o}{e}"), Err(e) => format!("ERROR\n{e}") }
            } }).await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.ok = !out.starts_with("ERROR");
                // la última línea con contenido resume lo ocurrido
                let last = sys::strip_ansi(out.trim()).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("hecho").trim().trim_start_matches(":: ").to_string();
                let names = args.iter().skip(1).filter(|a| !a.starts_with('-')).cloned().collect::<Vec<_>>().join(", ");
                s.log = if !s.ok { last } else { match args.first().map(String::as_str) {
                    Some("install") => format!("Instalado: {names}"), Some("remove") => format!("Desinstalado: {names}"),
                    Some("upgrade") if last.contains("al día") => "Todo está al día".into(), Some("upgrade") => "Actualizaciones instaladas".into(), _ => last } }.into();
                s.load(); cx.notify();
            });
        }).detach();
    }
}


/// ¿El usuario actual es administrador (grupo wheel)?
fn in_wheel() -> bool {
    let user = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_default();
    std::fs::read_to_string("/etc/group").unwrap_or_default().lines().any(|l| {
        let f: Vec<_> = l.split(':').collect();
        f.first() == Some(&"wheel") && f.get(3).is_some_and(|m| m.split(',').any(|u| u == user))
    })
}


fn status_text(r: &Row) -> (String, gpui::Rgba) {
    if r.upgradable() { ("Actualización disponible".into(), theme::accent_text()) }
    else if r.installed.is_some() { ("Instalado".into(), piezas::text2()) }
    else { ("Gratis".into(), piezas::text2()) }
}

/// Clic derecho sobre un paquete (tarjeta o fila de la biblioteca)
fn on_menu(name: String, cx: &mut Context<Store>) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static {
    let store = cx.entity().downgrade();
    move |ev, _, app| {
        app.stop_propagation();
        let _ = store.update(app, |s, cx| { s.menu = Some((ev.position, name.clone())); cx.notify(); });
    }
}

impl Store {
    fn menu_entries(&self, name: &str) -> Vec<piezas::MenuEntry> {
        use piezas::entry;
        let Some(r) = self.rows.iter().find(|r| r.name == name) else { return vec![] };
        let mut v = vec![entry("details", "info", "Ver detalles")];
        if r.installed.is_none() { v.push(entry("install", "download", "Instalar").sep().enabled(!self.busy)); }
        if r.upgradable() { v.push(entry("install", "update", "Actualizar").sep().enabled(!self.busy)); }
        if r.installed.is_some() && r.name != "buzzos-base" { v.push(entry("remove", "delete", "Desinstalar").sep().enabled(!self.busy).danger()); }
        v.push(entry("copy", "copy", "Copiar nombre del paquete").sep());
        v
    }

    fn menu_action(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some((_, name)) = self.menu.take() else { return };
        match key {
            "details" => self.selected = Some(name),
            "install" => self.bpm(vec!["install".into(), "-y".into(), name], cx),
            "remove" => self.bpm(vec!["remove".into(), name], cx),
            "copy" => cx.write_to_clipboard(gpui::ClipboardItem::new_string(name)),
            _ => {}
        }
    }

    fn card(&self, i: usize, r: &Row, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let name = r.name.clone();
        let (st, col) = status_text(r);
        div().id(("card", i)).flex_1().min_w(px(190.)).max_w(px(250.)).h(px(176.)).flex().flex_col().gap_1().p_4().rounded(px(14.)).cursor_pointer()
            .bg(piezas::card_bg()).hover(|s| s.bg(theme::border()))
            .on_click({ let name = name.clone(); cx.listener(move |s, _, _, cx| { s.selected = Some(name.clone()); cx.notify(); }) })
            .on_mouse_down(gpui::MouseButton::Right, on_menu(name, cx))
            .child(pkg_icon(r, 56.))
            .child(div().mt_2().text_sm().font_weight(FontWeight::MEDIUM).overflow_hidden().child(r.name.clone()))
            .child(div().text_xs().text_color(piezas::text2()).child(r.category()))
            .child(div().flex_1())
            .child(div().text_xs().text_color(col).child(st))
    }

    fn detail(&self, r: &Row, cx: &mut Context<Self>) -> AnyElement {
        let name = r.name.clone();
        let (n1, n2, n3) = (name.clone(), name.clone(), name.clone());
        let busy = self.busy;
        div().flex().flex_col().gap_4()
            .child(div().flex().gap_6().items_start()
                // ficha
                .child(piezas::card().w(px(340.)).flex_none().p_6().gap_3()
                    .child(pkg_icon(r, 112.))
                    .child(div().mt_2().text_size(px(26.)).font_weight(FontWeight::MEDIUM).child(r.name.clone()))
                    .child(div().text_sm().text_color(theme::accent_text()).child(if r.repo == "local" { "Instalado desde un archivo".to_string() } else { format!("Repositorio {}", r.repo) }))
                    .child(div().flex().gap_2().mt_2()
                        .when(r.installed.is_none(), |d| d.child(button("inst", if busy { "Instalando…" } else { "Instalar" }, Kind::Primary).w(px(160.))
                            .on_click(cx.listener(move |s, _, _, cx| s.bpm(vec!["install".into(), "-y".into(), n1.clone()], cx)))))
                        .when(r.upgradable(), |d| d.child(button("upg", "Actualizar", Kind::Primary)
                            .on_click(cx.listener(move |s, _, _, cx| s.bpm(vec!["install".into(), "-y".into(), n2.clone()], cx)))))
                        .when(r.installed.is_some() && !r.upgradable(), |d| d.child(div().px_3().py(px(6.)).text_sm().text_color(piezas::text2()).child("Instalado en este equipo")))
                        .when(r.installed.is_some() && r.name != "buzzos-base", |d| d.child(button("rm", "Desinstalar", Kind::Normal)
                            .on_click(cx.listener(move |s, _, _, cx| s.bpm(vec!["remove".into(), n3.clone()], cx))))))
                    .child(div().flex().gap_4().mt_3().text_xs().text_color(piezas::text2())
                        .child(div().flex().flex_col().child(div().text_sm().text_color(theme::text()).child(human(r.size))).child("Tamaño"))
                        .child(div().flex().flex_col().child(div().text_sm().text_color(theme::text()).child(r.version.clone())).child("Versión"))
                        .child(div().flex().flex_col().child(div().text_sm().text_color(theme::text()).child(r.category())).child("Categoría"))))
                // descripción e información
                .child(div().flex().flex_col().flex_1().min_w_0().gap_2()
                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Descripción"))
                    .child(piezas::card().p_4().text_sm().child(if r.desc.is_empty() { "Sin descripción.".to_string() } else { r.desc.clone() }))
                    .child(div().mt_3().text_base().font_weight(FontWeight::MEDIUM).child("Más datos"))
                    .child(piezas::card().p_4().flex_row().flex_wrap().gap_y_4()
                        .child(info("Publicado por", "BuzzOS".into()))
                        .child(info("Versión disponible", r.version.clone()))
                        .child(info("Versión instalada", r.installed.clone().unwrap_or("—".into())))
                        .child(info("Licencia", if r.license.is_empty() { "—".into() } else { r.license.clone() }))
                        .child(info("Tamaño instalado", human(r.size)))
                        .when(r.installed.is_some(), |d| d.child(info("Archivos", sys::file_count(&r.name).to_string())))
                        .child(div().w_full().child(info("Depende de", if r.depends.is_empty() { "—".into() } else { r.depends.join(", ") }))))))
            .into_any_element()
    }
}

fn info(k: &str, v: String) -> gpui::Div {
    div().w(px(220.)).flex().flex_col().gap(px(2.)).child(div().text_xs().text_color(piezas::text2()).child(k.to_string())).child(div().text_sm().child(v))
}

impl Render for Store {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.search.text.trim().to_lowercase();
        let tab = if !q.is_empty() && self.tab == Tab::Home { Tab::Browse } else { self.tab };
        let current = self.selected.as_ref().and_then(|n| self.rows.iter().find(|r| &r.name == n)).cloned();
        let upgrades: Vec<Row> = self.rows.iter().filter(|r| r.upgradable()).cloned().collect();
        let n_up = upgrades.len();

        let content: AnyElement = if let Some(r) = current {
            self.detail(&r, cx)
        } else {
            match tab {
                Tab::Home => {
                    let avail: Vec<Row> = self.rows.iter().filter(|r| r.repo != "local").cloned().collect();
                    let mut featured: Vec<Row> = avail.iter().filter(|r| r.category() == "Aplicaciones" || r.icon().is_some()).cloned().collect();
                    featured.truncate(10);
                    let themes: Vec<Row> = avail.iter().filter(|r| r.category() == "Temas e iconos").cloned().collect();
                    let tools: Vec<Row> = avail.iter().filter(|r| r.category() == "Herramientas").take(10).cloned().collect();
                    let cat = |c: &str| -> Vec<Row> { avail.iter().filter(|r| r.category() == c).take(10).cloned().collect() };
                    let (media, net, dev) = (cat("Multimedia"), cat("Internet y redes"), cat("Desarrollo"));
                    let hero = featured.first().cloned();
                    div().flex().flex_col().gap_2()
                        .child(div().text_size(px(20.)).font_weight(FontWeight::MEDIUM).child("Todo lo que necesitas"))
                        .child(div().text_sm().text_color(piezas::text2()).child(format!("{} programas, con la firma comprobada antes de instalarse", avail.len())))
                        .when_some(hero, |d, h| {
                            let n = h.name.clone();
                            d.child(div().id("hero").mt_4().flex().items_center().gap_5().p(px(22.)).rounded(px(16.)).cursor_pointer().bg(theme::accent_dim()).hover(|s| s.bg(theme::accent()))
                                .on_click(cx.listener(move |s, _, _, cx| { s.selected = Some(n.clone()); cx.notify(); }))
                                .child(pkg_icon(&h, 76.))
                                .child(div().flex_1().min_w_0().flex().flex_col().gap_1().child(div().text_size(px(17.)).font_weight(FontWeight::MEDIUM).child(h.name.clone())).child(div().text_sm().line_clamp(2).child(h.desc.clone())))
                                .child(glyph("chevron-right", 18.)))
                        })
                        .children([("Aplicaciones destacadas", featured), ("Multimedia", media), ("Internet y redes", net), ("Herramientas", tools), ("Desarrollo", dev), ("Temas e iconos", themes)].into_iter().enumerate().filter(|(_, (_, v))| !v.is_empty()).map(|(k, (title, v))| {
                            div().flex().flex_col().gap_3().mt_4()
                                .child(div().flex().items_center().gap_2().text_lg().font_weight(FontWeight::MEDIUM).child(title))
                                .child(div().flex().flex_wrap().gap_3().children(v.iter().enumerate().map(|(i, r)| self.card(k * 100 + i, r, cx))))
                        }))
                        .into_any_element()
                }
                Tab::Browse => {
                    let vis = self.visible();
                    let total = vis.len();
                    div().flex().flex_col().gap_3()
                        .child(div().text_size(px(20.)).font_weight(FontWeight::MEDIUM).child(if q.is_empty() { "Explorar".to_string() } else { format!("Resultados de «{}»", self.search.text.trim()) }))
                        .child(div().text_sm().text_color(piezas::text2()).child(format!("{total} paquetes")))
                        .child(div().flex().flex_wrap().gap_3().children(vis.iter().take(150).enumerate().map(|(i, r)| self.card(i, r, cx))))
                        .when(total > 150, |d| d.child(div().text_sm().text_color(piezas::text2()).child("Hay más resultados: escribe en el buscador para afinar.")))
                        .into_any_element()
                }
                Tab::Library => {
                    let vis = self.visible();
                    div().flex().flex_col().gap_2()
                        .child(div().flex().items_center().gap_3().mb_2()
                            .child(div().flex_1().text_size(px(20.)).font_weight(FontWeight::MEDIUM).child("Lo que tienes"))
                            .child(button("update", "Buscar actualizaciones", Kind::Normal).on_click(cx.listener(|s, _, _, cx| s.bpm(vec!["update".into()], cx))))
                            .when(n_up > 0, |d| d.child(button("upgrade", format!("Actualizar todo ({n_up})"), Kind::Primary)
                                .on_click(cx.listener(|s, _, _, cx| s.bpm(vec!["upgrade".into(), "-y".into()], cx))))))
                        .when(n_up > 0, |d| d.child(piezas::section("Hay versión nueva").mt_0()))
                        .children(upgrades.iter().enumerate().map(|(i, r)| lib_row(("up", i), r, cx)))
                        .child(piezas::section(format!("Instalado ({})", vis.len())))
                        .children(vis.iter().enumerate().map(|(i, r)| lib_row(("lib", i), r, cx)))
                        .into_any_element()
                }
            }
        };

        root()
            .track_focus(&self.search.focus)
            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, _w, cx| {
                if ev.keystroke.key == "escape" && s.selected.is_some() { s.selected = None; cx.notify(); return; }
                if s.menu.is_some() && ev.keystroke.key == "escape" { s.menu = None; cx.notify(); return; }
                if s.search.key(ev) { s.selected = None; if s.tab == Tab::Home && !s.search.text.is_empty() { s.tab = Tab::Browse; } cx.notify(); }
            }))
            .child(piezas::barra()
                .when(self.selected.is_some(), |d| d.child(piezas::redondo("back", "back", true).on_click(cx.listener(|s, _, _, cx| { s.selected = None; cx.notify(); }))))
                .child(piezas::nombre("Tienda")).child(piezas::hueco()).child(piezas::buscador(&self.search, window)))
            .child(div().flex().flex_1().min_h_0()
                .child(piezas::lateral(200.)
                    .child(piezas::nav_item("r-home", glyph("home", 18.), "Inicio", tab == Tab::Home && self.selected.is_none()).on_click(cx.listener(|s, _, _, cx| { s.tab = Tab::Home; s.selected = None; s.search.text.clear(); cx.notify(); })))
                    .child(piezas::nav_item("r-browse", glyph("apps", 18.), "Explorar", tab == Tab::Browse && self.selected.is_none()).on_click(cx.listener(|s, _, _, cx| { s.tab = Tab::Browse; s.selected = None; cx.notify(); })))
                    .child(piezas::nav_item("r-lib", glyph("library", 18.), "Lo que tienes", tab == Tab::Library && self.selected.is_none()).on_click(cx.listener(|s, _, _, cx| { s.tab = Tab::Library; s.selected = None; s.search.text.clear(); cx.notify(); }))
                        .when(n_up > 0, |d| d.child(div().min_w(px(22.)).h(px(22.)).px(px(6.)).rounded_full().bg(theme::accent()).text_xs().text_color(theme::on_accent()).flex().items_center().justify_center().child(n_up.to_string())))))
                // contenido
                .child(div().flex().flex_col().flex_1().min_w_0()
                    .when(self.busy, |d| d.child(div().px(px(26.)).pt(px(18.)).child(piezas::card().px_4().py_3().child(buzz_apps::progreso_vista(&self.prog)))))
                    .when(!self.busy && !self.log.is_empty(), |d| d.child(div().px(px(26.)).pt(px(18.)).child(piezas::info_bar(
                        if self.ok { piezas::Severity::Success } else { piezas::Severity::Error }, self.log.to_string()))))
                    .child(div().id("content").flex_1().overflow_y_scroll().px(px(26.)).pt(px(18.)).pb_5().child(content))))
            .when_some(self.menu.clone(), |d, (pos, name)| {
                let (a, b) = (cx.entity(), cx.entity());
                d.child(piezas::context_menu(pos, self.menu_entries(&name),
                    move |k, _, cx| a.update(cx, |s, cx| { s.menu_action(k, cx); cx.notify(); }),
                    move |_, cx| b.update(cx, |s, cx| { s.menu = None; cx.notify(); })))
            })
    }
}

fn lib_row(id: (&'static str, usize), r: &Row, cx: &mut Context<Store>) -> gpui::Stateful<gpui::Div> {
    let name = r.name.clone();
    let (st, col) = status_text(r);
    div().id(id).cursor_pointer().on_click({ let name = name.clone(); cx.listener(move |s, _, _, cx| { s.selected = Some(name.clone()); cx.notify(); }) })
        .on_mouse_down(gpui::MouseButton::Right, on_menu(name, cx))
        .child(piezas::card().flex_row().items_center().gap_4().px_4().min_h(px(60.)).hover(|s| s.bg(theme::border()))
            .child(pkg_icon(r, 32.))
            .child(div().flex().flex_col().flex_1().min_w_0().child(div().text_sm().child(r.name.clone()))
                .child(div().text_xs().text_color(piezas::text2()).overflow_hidden().child(if r.desc.is_empty() { r.category().to_string() } else { r.desc.clone() })))
            .child(div().w(px(130.)).text_xs().text_color(piezas::text2()).child(r.installed.clone().unwrap_or_default()))
            .child(div().w(px(170.)).text_xs().text_color(col).child(st))
            .child(glyph("chevron-right", 14.)))
}

fn main() {
    run_app("Tienda", 1060., 700., |w, cx| {
        let s = Store::new(cx);
        s.search.focus.focus(w, cx);
        s
    });
}
