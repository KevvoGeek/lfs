//! buzz-settings — Ajustes de BuzzOS
//!
//! Lo personal (tema, fondo, letra, muelle) se guarda en ~/.config/buzz-shell y el shell lo aplica en caliente.
//! Lo del sistema (teclado, zona horaria, nombre del equipo, inicio automático) pasa por `badmin`,
//! un ayudante setuid que solo pueden usar los administradores (grupo wheel).
use buzz_apps::{button, piezas::{self, glyph}, icons, root, run_app, sys, theme, Kind, SearchField};
use gpui::{div, prelude::*, px, rgb, AnyElement, App, ClickEvent, Context, FontWeight, KeyDownEvent, SharedString, Window};
use std::{collections::HashSet, fs, path::PathBuf};

#[path = "settings/pages.rs"]
mod pages;
#[path = "settings/account.rs"]
mod account;
#[path = "settings/devices.rs"]
mod devices;

#[derive(Clone, Copy, PartialEq)]
enum Sec { System, About, Notes, Privacy, Appearance, Taskbar, Accounts, Time, Keyboard, Network, Display, Sound, Power, Storage, Remote, Apps, Updates, Devices }

impl Sec {
    /// Página del menú a la que pertenece (las subpáginas marcan a su madre)
    fn top(self) -> Sec { match self { Sec::About | Sec::Storage | Sec::Remote => Sec::System, Sec::Taskbar => Sec::Appearance, Sec::Keyboard => Sec::Time, s => s } }
}

const NAV: [(Sec, &str, &str); 13] = [
    (Sec::Accounts, "Tu cuenta", "person"), (Sec::Network, "Red", "wifi-4"), (Sec::Devices, "Bluetooth", "bluetooth"), (Sec::Display, "Pantalla", "desktop"),
    (Sec::Appearance, "Aspecto", "palette"), (Sec::Sound, "Sonido", "volume"), (Sec::Notes, "Avisos", "bell"), (Sec::Privacy, "Privacidad", "shield"),
    (Sec::Power, "Energía", "battery"), (Sec::Time, "Hora y teclado", "clock"), (Sec::Apps, "Apps", "apps"), (Sec::Updates, "Actualizaciones", "update"), (Sec::System, "Este equipo", "info"),
];

/// Zonas horarias que se muestran sin buscar
const TZ_COMMON: [&str; 12] = ["Europe/Madrid", "Atlantic/Canary", "America/Mexico_City", "America/Bogota", "America/Lima", "America/Santiago",
    "America/Argentina/Buenos_Aires", "America/Caracas", "America/New_York", "Europe/London", "Europe/Paris", "UTC"];

/// Índice del buscador: (texto, descripción, página)
const INDEX: [(&str, &str, Sec); 48] = [
    ("Bluetooth", "Bluetooth", Sec::Devices), ("Impresoras", "Bluetooth", Sec::Devices),
    ("Nombre del equipo", "Este equipo", Sec::System), ("Información", "Este equipo, especificaciones del dispositivo", Sec::About),
    ("Procesador y memoria", "Este equipo, Información", Sec::About), ("Fondo de escritorio", "Aspecto", Sec::Appearance),
    ("Tema claro u oscuro", "Aspecto", Sec::Appearance), ("Tamaño de la letra", "Aspecto", Sec::Appearance),
    ("Muelle", "Aspecto", Sec::Taskbar), ("Fijar apps en el muelle", "Aspecto", Sec::Taskbar),
    ("Usuarios", "Tu cuenta, otros usuarios", Sec::Accounts), ("Cuenta de Buzzster", "Tu cuenta, iniciar sesión, espacio y equipos", Sec::Accounts), ("Agregar una cuenta", "Tu cuenta", Sec::Accounts),
    ("Inicio de sesión automático", "Tu cuenta, opciones de inicio de sesión", Sec::Accounts), ("Zona horaria", "Hora y teclado", Sec::Time),
    ("Fecha y hora", "Hora y teclado", Sec::Time), ("Distribución del teclado", "Hora y teclado, Teclado", Sec::Keyboard),
    ("Wi-Fi", "Red", Sec::Network), ("Ethernet", "Red", Sec::Network),
    ("Dirección IP", "Red, DHCP o manual", Sec::Network), ("Servidores DNS", "Red", Sec::Network),
    ("Resolución de pantalla", "Pantalla", Sec::Display), ("Brillo", "Pantalla", Sec::Display),
    ("Luz nocturna", "Pantalla", Sec::Display), ("Volumen", "Sonido", Sec::Sound),
    ("Micrófono", "Sonido", Sec::Sound), ("Dispositivo de salida", "Sonido", Sec::Sound),
    ("Apagar la pantalla", "Energía", Sec::Power), ("Suspender", "Energía", Sec::Power),
    ("Modo de energía", "Energía", Sec::Power), ("Batería", "Energía", Sec::Power),
    ("Espacio en disco", "Este equipo, Almacenamiento", Sec::Storage), ("Archivos temporales", "Este equipo, Almacenamiento", Sec::Storage),
    ("Escritorio remoto (RDP)", "Este equipo, Escritorio remoto", Sec::Remote), ("Controlar este equipo a distancia", "Este equipo, Escritorio remoto", Sec::Remote),
    ("Desinstalar aplicaciones", "Apps", Sec::Apps), ("Actualizaciones", "Actualizaciones", Sec::Updates),
    ("Repositorios", "Actualizaciones, bpm", Sec::Updates), ("Volver a la versión anterior", "Actualizaciones, deshacer actualización", Sec::Updates),
    ("Cortafuegos", "Red, puertos permitidos", Sec::Network), ("Hora automática", "Hora y teclado, servidores de hora", Sec::Time),
    ("Copias de seguridad", "Este equipo, Almacenamiento", Sec::Storage),
    ("Fondo de pantalla", "Aspecto", Sec::Appearance), ("Esconder el muelle", "Aspecto", Sec::Appearance), ("Animaciones", "Aspecto", Sec::Appearance),
    ("No molestar", "Avisos", Sec::Notes), ("Qué programas se conectan", "Privacidad, cortafuegos", Sec::Privacy), ("Estadísticas", "Privacidad", Sec::Privacy),
];

const KEYMAPS: [(&str, &str); 8] = [("es", "Español"), ("la-latin1", "Latinoamericano"), ("us", "Inglés (EE. UU.)"), ("uk", "Inglés (Reino Unido)"),
    ("fr", "Francés"), ("de", "Alemán"), ("it", "Italiano"), ("pt-latin1", "Portugués")];

struct DesktopApp { id: String, name: String, icon: String }

struct Settings {
    sec: Sec,
    /// en una ventana estrecha: se ve la página (true) o el menú
    dentro: bool,
    raiz: gpui::FocusHandle,
    msg: Option<(bool, SharedString)>,
    open: HashSet<&'static str>,
    query: SearchField,
    wallpaper: String,
    wp_path: SearchField,
    apps: Vec<DesktopApp>,
    pinned: Vec<String>,
    keymap: String,
    tz_all: Vec<String>,
    timezone: String,
    tz: SearchField,
    host: SearchField,
    autologin: Option<String>,
    admin: bool,
    user: String,
    nu_name: SearchField,
    nu_pw1: SearchField,
    nu_pw2: SearchField,
    nu_admin: bool,
    x: pages::Extra,
    dv: devices::Devices,
    bz: account::Account,
}

/// (usuario, administrador)
fn users() -> Vec<(String, bool)> {
    let wheel: Vec<String> = fs::read_to_string("/etc/group").unwrap_or_default().lines()
        .find(|l| l.starts_with("wheel:")).and_then(|l| l.split(':').nth(3)).map(|m| m.split(',').map(String::from).collect()).unwrap_or_default();
    fs::read_to_string("/etc/passwd").unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<_> = l.split(':').collect();
        let uid: u32 = f.get(2)?.parse().ok()?;
        (uid >= 1000 && uid < 60000).then(|| (f[0].to_string(), wheel.contains(&f[0].to_string())))
    }).collect()
}

fn home() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/root".into())) }
fn user_cfg(name: &str) -> PathBuf { home().join(".config/buzz-shell").join(name) }
fn read_cfg(name: &str) -> Option<String> {
    fs::read_to_string(user_cfg(name)).ok().or_else(|| fs::read_to_string(format!("/etc/buzz-shell/{name}")).ok())
}

const WALLPAPERS: [(&str, &str); 5] = [("ondas", "Ondas"), ("colinas", "Colinas"), ("dunas", "Dunas"), ("panal", "Panal"), ("liso", "Liso")];
const LETRAS: [(u32, &str); 4] = [(90, "Pequeña"), (100, "Normal"), (115, "Grande"), (130, "Muy grande")];

/// Miniatura de un fondo integrado, de día o de noche (la dibuja buzz-shell; se guarda en caché)
fn wallpaper_thumb(style: &str) -> Option<PathBuf> { fondo_en(style, theme::oscuro()) }
fn fondo_en(style: &str, noche: bool) -> Option<PathBuf> {
    let dir = home().join(".cache/buzz-settings"); let tema = if noche { "oscuro" } else { "claro" };
    let p = dir.join(format!("fondo-{style}-{tema}.png"));
    if p.exists() { return Some(p); }
    fs::create_dir_all(&dir).ok()?;
    std::process::Command::new("buzz-shell").args(["--render-wallpaper", style, &p.to_string_lossy(), "384", "240", tema]).status().is_ok_and(|s| s.success()).then_some(p)
}

fn raya_de(noche: bool) -> u32 { if noche { 0xffffff } else { 0x1b2027 } }
fn desktop_apps() -> Vec<DesktopApp> {
    let mut v: Vec<DesktopApp> = fs::read_dir("/usr/share/applications").into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if p.extension()? != "desktop" { return None; }
        let txt = fs::read_to_string(&p).ok()?;
        let get = |k: &str| txt.lines().find_map(|l| l.strip_prefix(k)).map(|s| s.trim().to_string());
        if get("NoDisplay=").as_deref() == Some("true") { return None; }
        Some(DesktopApp { id: p.file_stem()?.to_string_lossy().into_owned(), name: get("Name=")?, icon: get("Icon=").unwrap_or_default() })
    }).collect();
    v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    v
}

fn current_keymap() -> String {
    fs::read_to_string("/etc/sysconfig/console").unwrap_or_default().lines()
        .find_map(|l| l.strip_prefix("KEYMAP=")).map(|s| s.trim_matches('"').to_string()).unwrap_or_else(|| "us".into())
}

fn current_timezone() -> String {
    fs::read_link("/etc/localtime").ok().and_then(|p| p.to_string_lossy().split("zoneinfo/").nth(1).map(String::from)).unwrap_or_else(|| "UTC".into())
}

fn timezones() -> Vec<String> {
    // directamente de /usr/share/zoneinfo (el instalador no está en el sistema instalado)
    let base = std::path::Path::new("/usr/share/zoneinfo");
    let mut v = vec!["UTC".to_string()];
    for region in ["Africa", "America", "Antarctica", "Asia", "Atlantic", "Australia", "Europe", "Indian", "Pacific"] {
        let mut todo = vec![base.join(region)];
        while let Some(d) = todo.pop() {
            for e in fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() { todo.push(p); } else if let Ok(rel) = p.strip_prefix(base) { v.push(rel.to_string_lossy().into_owned()); }
            }
        }
    }
    v.sort();
    if v.is_empty() { v = ["UTC", "Europe/Madrid", "America/Mexico_City", "America/Bogota", "America/Argentina/Buenos_Aires"].map(String::from).to_vec(); }
    v
}

fn current_autologin() -> Option<String> {
    // con buzz-dm
    if let Ok(c) = fs::read_to_string("/etc/buzz-dm.conf") {
        if fs::read_to_string("/etc/inittab").unwrap_or_default().contains("/usr/sbin/buzz-dm") {
            return c.lines().find_map(|l| l.strip_prefix("autologin=")).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        }
    }
    let it = fs::read_to_string("/etc/inittab").ok()?;
    let line = it.lines().find(|l| l.starts_with("1:2345:respawn:"))?;
    let mut w = line.split_whitespace();
    while let Some(t) = w.next() { if t == "--autologin" { return w.next().map(String::from); } }
    None
}

fn in_wheel(user: &str) -> bool {
    if sys::is_root() { return true; }
    fs::read_to_string("/etc/group").unwrap_or_default().lines()
        .any(|l| { let f: Vec<_> = l.split(':').collect(); f.first() == Some(&"wheel") && f.get(3).is_some_and(|m| m.split(',').any(|u| u == user)) })
}

fn hostname() -> String { fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_string() }

fn about() -> Vec<(&'static str, String)> {
    let osr = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let get = |k: &str| osr.lines().find_map(|l| l.strip_prefix(k)).map(|s| s.trim_matches('"').to_string()).unwrap_or_default();
    let cpu = fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines()
        .find_map(|l| l.strip_prefix("model name").map(|s| s.trim_start_matches([' ', '\t', ':']).to_string())).unwrap_or_default();
    let cores = fs::read_to_string("/proc/cpuinfo").unwrap_or_default().lines().filter(|l| l.starts_with("processor")).count();
    // como «uname -sr»
    let kernel = ["ostype", "osrelease"].map(|f| fs::read_to_string(format!("/proc/sys/kernel/{f}")).unwrap_or_default().trim().to_string()).join(" ");
    let m = sys::mem();
    let disk = sys::run("df", &["-h", "--output=used,size", "/"]).ok().and_then(|o| o.lines().nth(1).map(|l| {
        let f: Vec<_> = l.split_whitespace().collect(); format!("{} usados de {}", f.first().unwrap_or(&""), f.get(1).unwrap_or(&""))
    })).unwrap_or_default();
    vec![
        ("Nombre del dispositivo", hostname()),
        ("Procesador", format!("{cpu}, {cores} núcleos")),
        ("RAM instalada", buzz_apps::human(m.total)),
        ("Disco (/)", disk),
        ("Activo desde", sys::uptime()),
        ("Edición", format!("{} {}", get("NAME="), get("VERSION="))),
        ("Kernel", kernel),
        ("Paquetes", format!("{} instalados con bpm", sys::installed().len())),
        ("Escritorio", "Tinta y miel".into()),
    ]
}

impl Settings {
    fn new(cx: &mut Context<Self>) -> Self {
        let user = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_else(|_| if sys::is_root() { "root".into() } else { String::new() });
        let mut tz = SearchField::new("Buscar una ciudad o región", cx); tz.width = 320.;
        let mut query = SearchField::new("Buscar", cx); query.width = 216.;
        let mut host = SearchField::new("buzzos", cx); host.width = 260.; host.text = hostname();
        let mut nu_name = SearchField::new("nombre (minúsculas)", cx); nu_name.width = 260.;
        let mut nu_pw1 = SearchField::new("contraseña", cx); nu_pw1.width = 260.; nu_pw1.secret = true;
        let mut nu_pw2 = SearchField::new("repite la contraseña", cx); nu_pw2.width = 260.; nu_pw2.secret = true;
        let pinned = read_cfg("dock").map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect()).unwrap_or_default();
        Settings { dentro: false, raiz: cx.focus_handle(),
            sec: start_page(), msg: None, open: ["tz", "kb", "specs", "os"].into_iter().collect(), query,
            wallpaper: read_cfg("wallpaper").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).filter(|s| s.starts_with('/') || WALLPAPERS.iter().any(|w| w.0 == s)).unwrap_or_else(|| "ondas".into()),
            wp_path: { let mut f = SearchField::new("/home/…/imagen.jpg", cx); f.width = 300.; f }, apps: desktop_apps(), pinned,
            keymap: current_keymap(), tz_all: timezones(), timezone: current_timezone(), tz, host,
            autologin: current_autologin(), admin: in_wheel(&user), user,
            nu_name, nu_pw1, nu_pw2, nu_admin: false, x: pages::Extra::new(cx), dv: Default::default(), bz: account::Account::new(cx),
        }
    }

    fn save_user(&mut self, name: &str, data: String) {
        let p = user_cfg(name);
        let r = fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&p, data));
        self.msg = Some(match r { Ok(()) => (true, "Guardado. El escritorio ya lo está aplicando.".into()), Err(e) => (false, format!("No se pudo guardar: {e}").into()) });
    }

    fn admin(&mut self, action: &str, value: &str, ok: &str) -> bool {
        let r = if sys::is_root() || self.admin { sys::run("badmin", &[action, value]) } else { Err("solo los administradores (grupo wheel) pueden cambiar esto".into()) };
        match r {
            Ok(_) => { self.msg = Some((true, ok.to_string().into())); true }
            Err(e) => { self.msg = Some((false, e.trim().trim_start_matches("badmin: ").to_string().into())); false }
        }
    }

    fn fields(&mut self) -> Vec<&mut SearchField> {
        let mut v = vec![&mut self.query];
        if !v[0].text.is_empty() { return v; }
        match self.sec {
            Sec::Time if self.open.contains("tz") => v.push(&mut self.tz),
            Sec::System if self.open.contains("host") => v.push(&mut self.host),
            Sec::Appearance if self.open.contains("wallpaper") => v.push(&mut self.wp_path),
            Sec::Accounts => { v.extend(self.bz.fields(&self.open)); if self.open.contains("add") { v.push(&mut self.nu_name); v.push(&mut self.nu_pw1); v.push(&mut self.nu_pw2); } }
            sec => v.extend(self.x.fields(sec)),
        }
        v
    }

    /// Título de una página que cuelga de otra, con la vuelta
    pub fn subpagina(&self, a: Sec, madre: &'static str, t: &'static str, cx: &mut Context<Self>) -> gpui::Div {
        div().flex().flex_col().gap_1().child(div().flex().child(piezas::command("sube", "back", Some(madre)).ml(px(-8.)).on_click(cx.listener(move |s, _, _, cx| { s.go(a); cx.notify(); })))).child(piezas::page_title(&[t]).mb_0())
    }

    fn toggle(&mut self, k: &'static str) { if !self.open.remove(k) { self.open.insert(k); } }

    fn go(&mut self, sec: Sec) { self.sec = sec; self.dentro = true; self.msg = None; self.query.text.clear(); self.x.menu = None; self.refresh(true); }

    fn create_user(&mut self) {
        let name = self.nu_name.text.trim().to_string();
        if self.nu_pw1.text.is_empty() { self.msg = Some((false, "Escribe una contraseña".into())); return; }
        if self.nu_pw1.text != self.nu_pw2.text { self.msg = Some((false, "Las contraseñas no coinciden".into())); return; }
        if !(sys::is_root() || self.admin) { self.msg = Some((false, "Solo los administradores pueden crear usuarios".into())); return; }
        let r = (|| -> Result<(), String> {
            use std::io::Write;
            let mut ch = std::process::Command::new("badmin").args(["useradd", &name, if self.nu_admin { "1" } else { "0" }])
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped())
                .spawn().map_err(|e| e.to_string())?;
            ch.stdin.take().unwrap().write_all(self.nu_pw1.text.as_bytes()).map_err(|e| e.to_string())?;
            let o = ch.wait_with_output().map_err(|e| e.to_string())?;
            if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("badmin: ").to_string()) }
        })();
        match r {
            Ok(()) => {
                self.msg = Some((true, format!("Usuario «{name}» creado (con acceso al escritorio{})", if self.nu_admin { " y permisos de administrador" } else { "" }).into()));
                self.nu_name.text.clear(); self.nu_pw1.text.clear(); self.nu_pw2.text.clear(); self.nu_admin = false;
            }
            Err(e) => self.msg = Some((false, e.into())),
        }
    }


    fn page(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let admin = self.admin;
        let open = self.open.clone();
        let lock = move || div().when(!admin, |d| d.mb_3().child(piezas::info_bar(piezas::Severity::Info, "Algunas opciones de esta página necesitan una cuenta de administrador (grupo wheel).")));
        // búsqueda
        if !self.query.text.trim().is_empty() {
            let q = self.query.text.to_lowercase();
            let hits: Vec<_> = INDEX.iter().filter(|(t, d, _)| t.to_lowercase().contains(&q) || d.to_lowercase().contains(&q)).collect();
            return div().flex().flex_col().gap_1()
                .child(piezas::page_title(&["Resultados de la búsqueda"]))
                .when(hits.is_empty(), |d| d.child(div().text_sm().text_color(piezas::text2()).child("No hay resultados. Prueba con otras palabras.")))
                .children(hits.into_iter().enumerate().map(|(i, (t, d, sec))| {
                    let sec = *sec;
                    link(("hit", i), "search", t, Some(d.to_string()), cx.listener(move |s, _, _, cx| { s.go(sec); cx.notify(); }))
                }))
                .into_any_element();
        }
        match self.sec {
            Sec::About => { self.sec = Sec::System; return self.page(w, cx); }
            Sec::Devices => return self.devices_page(w, cx),
            Sec::Network => return self.network_page(w, cx),
            Sec::Display => return self.display_page(w, cx),
            Sec::Sound => return self.sound_page(w, cx),
            Sec::Power => return self.power_page(w, cx),
            Sec::Storage => return self.storage_page(w, cx),
            Sec::Remote => return self.remote_page(w, cx),
            Sec::Apps => return self.apps_page(w, cx),
            Sec::Updates => return self.updates_page(w, cx),
            _ => {}
        }
        match self.sec {
            Sec::System => {
                let host = hostname();
                let rows: Vec<_> = about().into_iter().filter(|(k, _)| *k != "Nombre del dispositivo").collect();
                div().flex().flex_col().gap(px(14.))
                    .child(piezas::page_title(&["Este equipo"]).mb_0())
                    .child(lock())
                    .child(piezas::card().p_5().gap_4()
                        .child(div().flex().items_center().gap_4().child(piezas::tile("computer", theme::Tono::Miel, 56.))
                            .child(div().flex().flex_col().flex_1().min_w_0().child(div().text_xl().font_weight(FontWeight::MEDIUM).truncate().child(if host.is_empty() { "buzzos".to_string() } else { host.clone() })).child(div().text_sm().text_color(piezas::text2()).child(os_pretty())))
                            .child(button("rn2", "Cambiar el nombre", Kind::Normal).on_click(cx.listener(|s, _, w, cx| { s.toggle("host"); if s.open.contains("host") { s.host.focus.focus(w, cx); } cx.notify(); }))))
                        .when(open.contains("host"), |d| d.child(div().flex().items_center().gap_2().child(self.host.render(w))
                            .child(button("save-host", "Guardar", Kind::Primary).on_click(cx.listener(|s, _, _, cx| { let h = s.host.text.trim().to_string(); if s.admin("hostname", &h, &format!("El equipo ahora se llama «{h}»")) { s.open.remove("host"); } cx.notify(); })))))
                        .child(piezas::hsep().my_0()).child(kv_table(rows)))
                    .child(self.system_links(cx))
                    .into_any_element()
            }
            Sec::Appearance => {
                let wp = self.wallpaper.clone(); let propia = wp.starts_with('/');
                let wp_name = WALLPAPERS.iter().find(|w| w.0 == wp).map(|w| w.1.to_string()).unwrap_or_else(|| "Imagen propia".into());
                let letra = read_cfg("letra").and_then(|t| t.trim().parse().ok()).unwrap_or(100u32); let letra = LETRAS.iter().find(|l| l.0 == letra).map_or("A tu medida", |l| l.1);
                let (esconde, anima) = (read_cfg("muelle").is_some_and(|t| t.trim() == "esconder"), read_cfg("animaciones").is_none_or(|t| t.trim() != "no"));
                let tema = theme::tema();
                let muestra = |t: theme::Tema, cx: &mut Context<Self>| {
                    // un escritorio en pequeño: el fondo, una ventana con su lateral y el muelle
                    let mitad = |noche: bool| { let c = if noche { theme::velo(0x1b2129, 0.82) } else { theme::velo(0xffffff, 0.78) }; let raya = if noche { theme::velo(0xffffff, 0.3) } else { theme::velo(0x1b2027, 0.24) }; let carpeta = || piezas::tile("carpeta", theme::Tono::Gris, 20.);
                        div().flex_1().h_full().relative().overflow_hidden().children(fondo_en("ondas", noche).map(|p| gpui::img(p).absolute().inset_0().size_full().object_fit(gpui::ObjectFit::Cover)))
                            .child(div().absolute().top(px(14.)).left(px(16.)).right(px(16.)).h(px(58.)).rounded(px(7.)).bg(c).flex().overflow_hidden()
                                .child(div().w(px(30.)).h_full().border_r_1().border_color(theme::velo(raya_de(noche), 0.12)).p(px(7.)).flex().flex_col().gap(px(5.)).children((0..4).map(|_| div().h(px(3.)).w_full().rounded_full().bg(raya))))
                                .child(div().flex_1().flex().items_center().justify_center().gap(px(7.)).child(carpeta()).child(carpeta())))
                            .child(div().absolute().bottom(px(8.)).left_0().right_0().flex().justify_center().child(div().h(px(14.)).px(px(6.)).rounded(px(5.)).bg(c).flex().items_center().gap(px(4.)).children([0x5a9bec, 0x8b5cf6, 0xf0a34a, 0x8a929b].map(|c| div().size(px(7.)).rounded(px(2.)).bg(rgb(c)))))) };
                    let (nombre, on) = (match t { theme::Tema::Claro => "Claro", theme::Tema::Oscuro => "Oscuro", theme::Tema::Solo => "Según la hora" }, t == tema);
                    div().id(nombre).flex_1().min_w_0().flex().flex_col().items_center().gap_2().cursor_pointer()
                        .on_click(cx.listener(move |s, _, w, cx| { s.save_user("theme", format!("{}\n", t.nombre())); theme::mira(); w.refresh(); cx.notify(); }))
                        .child(div().w_full().h(px(118.)).p(px(3.)).rounded(px(16.)).border_2().border_color(if on { theme::accent() } else { gpui::rgba(0x00000000) })
                            .child(div().size_full().rounded(px(10.)).overflow_hidden().flex().map(|d| match t { theme::Tema::Claro => d.child(mitad(false)), theme::Tema::Oscuro => d.child(mitad(true)), theme::Tema::Solo => d.child(mitad(false)).child(mitad(true)) })))
                        .child(div().text_sm().when(on, |d| d.font_weight(FontWeight::MEDIUM)).child(nombre))
                };
                let temas = [theme::Tema::Claro, theme::Tema::Oscuro, theme::Tema::Solo].map(|t| muestra(t, cx));
                let fondo_abierto = open.contains("wallpaper");
                div().flex().flex_col().gap(px(14.))
                    .child(piezas::page_title(&["Aspecto"]).mb_0())
                    .child(piezas::card().p_4().child(div().flex().gap_3().children(temas)))
                    .child(piezas::grupo(vec![
                        div().child(piezas::fila("picture", "Fondo de pantalla", Some(wp_name.clone()), piezas::dropdown("fondo", wp_name, 150.).on_click(cx.listener(|s, _, _, cx| { s.toggle("wallpaper"); cx.notify(); }))))
                            .when(fondo_abierto, |d| d.child(div().px_5().pb_4().flex().flex_col().gap_3()
                                .child(div().flex().flex_wrap().gap_3().children(WALLPAPERS.iter().enumerate().map(|(i, (id, name))| { let (id, on) = (id.to_string(), wp == *id);
                                    div().id(("wp", i)).w(px(138.)).flex().flex_col().items_center().gap_1().cursor_pointer().on_click(cx.listener(move |s, _, _, cx| { s.wallpaper = id.clone(); s.save_user("wallpaper", format!("{id}\n")); cx.notify(); }))
                                        .child(div().w_full().h(px(88.)).p(px(3.)).rounded(px(14.)).border_2().border_color(if on { theme::accent() } else { gpui::rgba(0x00000000) })
                                            .child(match wallpaper_thumb(WALLPAPERS[i].0) { Some(p) => gpui::img(p).size_full().rounded(px(9.)).object_fit(gpui::ObjectFit::Cover).into_any_element(), None => div().size_full().rounded(px(9.)).bg(theme::accent_dim()).into_any_element() }))
                                        .child(div().text_xs().child(*name)) })))
                                .child(div().text_xs().text_color(piezas::text2()).child("O una foto tuya, PNG o JPEG. También puedes elegirla desde Fotos"))
                                .child(div().flex().items_center().gap_2().child(self.wp_path.render(w)).child(button("wp-use", if propia { "Cambiar" } else { "Usar" }, Kind::Normal).on_click(cx.listener(|s, _, _, cx| {
                                    let p = s.wp_path.text.trim().to_string();
                                    if !p.starts_with('/') || ![".png", ".jpg", ".jpeg"].iter().any(|e| p.to_lowercase().ends_with(e)) || !std::path::Path::new(&p).is_file() { s.msg = Some((false, "Escribe la ruta completa de una imagen .png o .jpg que exista".into())); }
                                    else { s.wallpaper = p.clone(); s.save_user("wallpaper", format!("{p}\n")); }
                                    cx.notify(); })))))).into_any_element(),
                        piezas::fila("rename", "Tamaño de la letra", Some("Se aplica a todas las apps".into()), piezas::dropdown("letra", letra, 150.).on_click(cx.listener(|s, e: &ClickEvent, _, cx| { s.x.menu = Some((e.position(), "letra")); cx.notify(); }))).into_any_element(),
                        piezas::fila("taskbar", "Esconder el muelle", Some("Aparece al acercar el ratón abajo".into()), div().id("esconde").cursor_pointer().child(piezas::toggle(esconde)).on_click(cx.listener(move |s, _, _, cx| { s.save_user("muelle", if esconde { "siempre\n" } else { "esconder\n" }.into()); cx.notify(); }))).into_any_element(),
                        piezas::fila("performance", "Animaciones", Some("Al abrir ventanas y menús".into()), div().id("anima").cursor_pointer().child(piezas::toggle(anima)).on_click(cx.listener(move |s, _, _, cx| { s.save_user("animaciones", if anima { "no\n" } else { "si\n" }.into()); cx.notify(); }))).into_any_element(),
                        div().id("a-muelle").cursor_pointer().child(piezas::fila("pin", "Apps del muelle", Some("Cuáles están siempre a mano".into()), glyph("chevron-right", 16.).text_color(theme::muted()))).on_click(cx.listener(|s, _, _, cx| { s.go(Sec::Taskbar); cx.notify(); })).into_any_element(),
                    ]))
                    .into_any_element()
            }
            Sec::Taskbar => {
                let pinned = self.pinned.clone();
                div().flex().flex_col().gap(px(14.))
                    .child(self.subpagina(Sec::Appearance, "Aspecto", "Apps del muelle", cx))
                    .child(div().text_sm().text_color(piezas::text2()).child("Lo que tengas abierto sale siempre en el muelle. Aquí eliges lo que se queda aunque esté cerrado; para ordenarlo, arrástralo."))
                    .child(piezas::grupo(self.apps.iter().enumerate().map(|(i, a)| {
                        let on = pinned.contains(&a.id);
                        let id = a.id.clone();
                        div().flex().items_center().gap_4().px_4().min_h(px(58.))
                            .child(icons::icon(&[a.id.as_str(), a.icon.as_str(), "application-x-executable"], 36., "▣"))
                            .child(div().flex_1().min_w_0().truncate().text_sm().font_weight(FontWeight::MEDIUM).child(a.name.clone()))
                            .child(div().id(("pin", i)).cursor_pointer().child(piezas::toggle(on)).on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(p) = s.pinned.iter().position(|x| *x == id) { s.pinned.remove(p); } else { s.pinned.push(id.clone()); }
                                let data = s.pinned.join("\n") + "\n";
                                s.save_user("dock", data);
                                cx.notify();
                            }))).into_any_element()
                    }).collect()))
                    .into_any_element()
            }
            Sec::Notes => {
                let on = user_cfg("no-molestar").exists();
                div().flex().flex_col().gap(px(14.))
                    .child(piezas::page_title(&["Avisos"]).mb_0())
                    .child(piezas::grupo(vec![
                        piezas::fila("moon", "No molestar", Some("Los avisos se guardan en el panel sin salir en la pantalla. Las alarmas sí suenan".into()), div().id("dnd").cursor_pointer().child(piezas::toggle(on)).on_click(cx.listener(move |s, _, _, cx| {
                            buzz_apps::tell_shell(if on { "dnd off" } else { "dnd on" });
                            let p = user_cfg("no-molestar"); let _ = if on { fs::remove_file(p) } else { fs::write(p, "") }; s.msg = None; cx.notify(); }))).into_any_element(),
                        piezas::fila("bell", "Ver los avisos", Some("En la pastilla de arriba a la derecha, o con Win + N".into()), div()).into_any_element(),
                    ]))
                    .into_any_element()
            }
            Sec::Privacy => {
                let abre = |id: &'static str, ic: &'static str, t: &'static str, d: &'static str, cmd: &'static str| div().id(id).cursor_pointer().child(piezas::fila(ic, t, Some(d.into()), glyph("chevron-right", 16.).text_color(theme::muted()))).on_click(move |_, _, _| { let _ = std::process::Command::new(cmd).spawn(); }).into_any_element();
                div().flex().flex_col().gap(px(14.))
                    .child(piezas::page_title(&["Privacidad"]).mb_0())
                    .child(piezas::grupo(vec![
                        abre("cortafuegos", "shield", "Cortafuegos", "Qué programas se conectan, adónde, y cuáles pueden hacerlo", "buzz-firewall"),
                        abre("claves", "key", "Contraseñas", "Buzz Pass las guarda cifradas en este equipo", "buzz-pass"),
                        piezas::fila("lock", "Bloquear la pantalla", Some("Win + L, o el candado de Apps. También se bloquea al suspender".into()), div()).into_any_element(),
                        piezas::fila("paste", "Portapapeles", Some("Lo copiado se olvida al cerrar la sesión, y las contraseñas no se guardan. Se abre con Win + V".into()), div()).into_any_element(),
                    ]))
                    .child(self.stats_card(cx))
                    .into_any_element()
            }
            Sec::Accounts => {
                let nu_admin = self.nu_admin;
                let auto = self.autologin.clone();
                let me = if self.user.is_empty() { "?".to_string() } else { self.user.clone() };
                let all = users();
                let others: Vec<_> = all.iter().filter(|(u, _)| *u != me).cloned().collect();
                let all_names: Vec<String> = all.iter().map(|u| u.0.clone()).collect();
                let buzzster = div().flex().flex_col().child(self.account_card(w, cx));
                div().flex().flex_col().gap_1()
                    .child(piezas::page_title(&["Tu cuenta"]))
                    .child(div().flex().items_center().gap_4().mb_4()
                        .child(piezas::tile("person", theme::Tono::Rosa, 72.))
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child(me))
                            .child(div().text_sm().text_color(piezas::text2()).child("Cuenta local"))
                            .child(div().text_sm().text_color(piezas::text2()).child(if admin { "Administrador" } else { "Usuario estándar" }))))
                    .child(buzzster)
                    .child(lock())
                    .child(piezas::section("Otros usuarios"))
                    .when(others.is_empty(), |d| d.child(piezas::card().px_4().py_3().text_sm().text_color(piezas::text2()).child("No hay más usuarios en este equipo.")))
                    .children(others.into_iter().map(|(u, adm)| {
                        piezas::card().flex_row().items_center().gap_4().px_4().min_h(px(60.))
                            .child(piezas::avatar(32.))
                            .child(div().flex().flex_col().flex_1().child(div().text_sm().child(u)).child(div().text_xs().text_color(piezas::text2()).child("Cuenta local")))
                            .child(div().text_xs().text_color(piezas::text2()).child(if adm { "Administrador" } else { "Usuario estándar" }))
                    }))
                    .child(expander(("x", 6), "user-add", "Agregar otro usuario", Some("Cada usuario tiene su propia carpeta y su propio escritorio".into()), open.contains("add"),
                        cx.listener(|s, _, w, cx| { s.toggle("add"); if s.open.contains("add") { s.nu_name.focus.focus(w, cx); } cx.notify(); }),
                        div().flex().flex_col().gap_3()
                            .child(form_row("Nombre de usuario", self.nu_name.render(w)))
                            .child(form_row("Contraseña", self.nu_pw1.render(w)))
                            .child(form_row("Confirmar contraseña", self.nu_pw2.render(w)))
                            .child(div().id("nu-admin").flex().items_center().gap_3().cursor_pointer().text_sm()
                                .on_click(cx.listener(|s, _, _, cx| { s.nu_admin = !s.nu_admin; cx.notify(); }))
                                .child(piezas::checkbox(nu_admin)).child("Administrador (puede cambiar la configuración del sistema)"))
                            .child(div().flex().justify_end().child(button("nu-create", "Agregar cuenta", Kind::Primary)
                                .on_click(cx.listener(|s, _, _, cx| { s.create_user(); cx.notify(); }))))))
                    .child(piezas::section("Opciones de inicio de sesión"))
                    .child(expander(("x", 7), "lock", "Iniciar sesión automáticamente",
                        Some(match &auto { Some(u) => format!("Activado: al encender se entra como {u} sin contraseña"), None => "Desactivado: se pide usuario y contraseña al encender".into() }),
                        open.contains("auto"), cx.listener(|s, _, _, cx| { s.toggle("auto"); cx.notify(); }),
                        div().flex().flex_col().gap_1()
                            .child(option(("al", 0), "No, pedir siempre la contraseña", auto.is_none(), cx.listener(|s, _, _, cx| {
                                if s.admin("autologin", "off", "Inicio de sesión automático desactivado") { s.autologin = None; } cx.notify();
                            })))
                            .children(all_names.into_iter().enumerate().map(|(i, u)| {
                                let un = u.clone();
                                option(("al", i + 1), &format!("Sí, entrar como {u}"), auto.as_deref() == Some(u.as_str()), cx.listener(move |s, _, _, cx| {
                                    if s.admin("autologin", &un, &format!("Inicio de sesión automático con {un}")) { s.autologin = Some(un.clone()); } cx.notify();
                                }))
                            }))))
                    .into_any_element()
            }
            Sec::Time => {
                let q = self.tz.text.to_lowercase();
                let cur = self.timezone.clone();
                let time = sys::run("date", &["+%H:%M"]).unwrap_or_default();
                let date = sys::run("date", &["+%A, %-d de %B de %Y"]).unwrap_or_default();
                let list: Vec<String> = if q.is_empty() {
                    let mut v = vec![cur.clone()];
                    v.extend(TZ_COMMON.iter().map(|s| s.to_string()).filter(|t| *t != cur && self.tz_all.contains(t)));
                    v
                } else { self.tz_all.iter().filter(|t| t.to_lowercase().replace('_', " ").contains(&q)).take(40).cloned().collect() };
                div().flex().flex_col().gap_1()
                    .child(piezas::page_title(&["Hora y teclado"]))
                    .child(div().flex().items_end().gap_4().mb_4()
                        .child(div().text_size(px(44.)).font_weight(FontWeight::MEDIUM).child(time.trim().to_string()))
                        .child(div().pb_2().text_sm().text_color(piezas::text2()).child(date.trim().to_string())))
                    .child(lock())
                    .child(self.autotime_row(cx))
                    .child(expander(("x", 8), "globe", "Zona horaria", Some(cur.replace('_', " ")), open.contains("tz"),
                        cx.listener(|s, _, _, cx| { s.toggle("tz"); cx.notify(); }),
                        div().flex().flex_col().gap_1()
                            .child(div().mb_2().child(piezas::search_box(&self.tz, w)))
                            .when(q.is_empty(), |d| d.child(div().text_xs().text_color(piezas::text2()).mb_1().child("Zonas frecuentes, escribe para buscar entre todas")))
                            .children(list.into_iter().enumerate().map(|(i, t)| {
                                let active = t == cur;
                                let tz = t.clone();
                                option(("tz", i), &t.replace('_', " "), active, cx.listener(move |s, _, _, cx| {
                                    if s.admin("timezone", &tz, &format!("Zona horaria: {tz}")) { s.timezone = tz.clone(); }
                                    cx.notify();
                                }))
                            }))))
                    .child(link("kb", "keyboard", "Teclado", Some(format!("Distribución: {}", KEYMAPS.iter().find(|k| k.0 == self.keymap).map(|k| k.1).unwrap_or(&self.keymap))),
                        cx.listener(|s, _, _, cx| { s.go(Sec::Keyboard); cx.notify(); })))
                    .into_any_element()
            }
            Sec::Keyboard => {
                let cur = self.keymap.clone();
                div().flex().flex_col().gap_1()
                    .child(self.subpagina(Sec::Time, "Hora y teclado", "Teclado", cx))
                    .child(lock())
                    .child(expander(("x", 9), "keyboard", "Distribución del teclado", Some("En las consolas se aplica al momento; en el escritorio, al volver a iniciar sesión".into()), open.contains("kb"),
                        cx.listener(|s, _, _, cx| { s.toggle("kb"); cx.notify(); }),
                        div().flex().flex_col().gap_1().children(KEYMAPS.iter().enumerate().map(|(i, (code, name))| {
                            option(("km", i), &format!("{name}, {code}"), *code == cur, cx.listener(move |s, _, _, cx| {
                                let label = KEYMAPS.iter().find(|k| k.0 == *code).map(|k| k.1).unwrap_or(code);
                                if s.admin("keymap", code, &format!("Teclado: {label}. En el escritorio se aplica al volver a iniciar sesión.")) { s.keymap = code.to_string(); }
                                cx.notify();
                            }))
                        }))))
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }
}

fn os_pretty() -> String {
    let osr = fs::read_to_string("/etc/os-release").unwrap_or_default();
    osr.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|s| s.trim_matches('"').to_string()).unwrap_or_else(|| "BuzzOS".into())
}

/// Fila que lleva a otra página (con › a la derecha)
fn link(id: impl Into<gpui::ElementId>, icon: &str, title: &str, desc: Option<String>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> gpui::Stateful<gpui::Div> {
    div().id(id).cursor_pointer().on_click(f)
        .child(piezas::setting_row(icon, title.to_string(), desc, glyph("chevron-right", 16.)).hover(|s| s.bg(theme::panel_hi())))
}

/// Fila desplegable 
fn expander(id: (&'static str, usize), icon: &str, title: &str, desc: Option<String>, open: bool,
            f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, body: impl IntoElement) -> gpui::Div {
    piezas::card()
        .child(div().id(id).cursor_pointer().rounded(px(14.)).hover(|s| s.bg(theme::panel_hi())).on_click(f)
            .child(div().flex().items_center().gap_4().px_5().py_3().min_h(px(68.))
                .child(glyph(icon, 20.).text_color(theme::muted()))
                .child(div().flex().flex_col().flex_1().gap(px(2.)).child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title.to_string()))
                    .when_some(desc, |d, t| d.child(div().text_xs().text_color(piezas::text2()).child(t))))
                .child(glyph(if open { "chevron-down" } else { "chevron-right" }, 14.).when(open, |g| g.text_color(piezas::text2())))))
        .when(open, |d| d.child(div().border_t_1().border_color(theme::border()).px(px(24.)).py_4().child(body)))
}

fn kv_table(rows: Vec<(&'static str, String)>) -> gpui::Div {
    div().flex().flex_col().gap_2().children(rows.into_iter().map(|(k, v)| {
        div().flex().text_sm().child(div().w(px(200.)).text_color(piezas::text2()).child(k)).child(div().flex_1().child(v))
    }))
}

fn form_row(label: &str, field: impl IntoElement) -> gpui::Div {
    div().flex().items_center().child(div().w(px(200.)).text_sm().child(label.to_string())).child(field)
}

fn option(id: (&'static str, usize), label: &str, on: bool,
          f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> gpui::Stateful<gpui::Div> {
    div().id(id).flex().items_center().gap_3().px_2().py(px(6.)).rounded(px(8.)).cursor_pointer().text_sm()
        .hover(|s| s.bg(piezas::subtle()))
        .on_click(f).child(piezas::radio(on)).child(label.to_string())
}

impl Render for Settings {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.sec.top();
        let msg = self.msg.clone();
        let page = self.page(w, cx);
        let menu = self.page_menu(cx);
        // en una ventana estrecha (el móvil), el menú o la página, no las dos a la vez
        let estrecha = w.viewport_size().width < px(640.); let (ver_menu, ver_pag) = (!estrecha || !self.dentro, !estrecha || self.dentro);
        if estrecha && self.dentro && self.query.focus.is_focused(w) { self.raiz.focus(w, cx); }
        root().track_focus(&self.raiz)
            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, w, cx| {
                let key = ev.keystroke.key.clone();
                let focused = s.fields().iter().any(|f| f.focus.is_focused(w));
                let in_query = s.query.focus.is_focused(w);
                if key == "back" && s.dentro && w.viewport_size().width < px(640.) { s.dentro = false; s.x.menu = None; }
                else if focused && key == "tab" {
                    let fs = s.fields();
                    let n = fs.iter().position(|f| f.focus.is_focused(w)).map(|i| (i + 1) % fs.len()).unwrap_or(0);
                    let h = fs[n].focus.clone(); drop(fs); h.focus(w, cx);
                } else if in_query && key == "enter" {
                    let q = s.query.text.to_lowercase();
                    if let Some((_, _, sec)) = INDEX.iter().find(|(t, d, _)| t.to_lowercase().contains(&q) || d.to_lowercase().contains(&q)) { s.go(*sec); }
                } else if in_query && key == "escape" {
                    s.query.text.clear();
                } else if focused && key == "enter" && s.page_enter(w, cx) {
                } else if key == "escape" && s.x.menu.is_some() {
                    s.x.menu = None;
                } else if focused && key == "enter" && s.sec == Sec::Accounts {
                    if s.nu_name.focus.is_focused(w) || s.nu_pw1.focus.is_focused(w) || s.nu_pw2.focus.is_focused(w) { s.create_user(); } else { s.bz_enter(w, cx); }
                } else if focused && key == "enter" && s.sec == Sec::System {
                    let h = s.host.text.trim().to_string();
                    s.admin("hostname", &h, &format!("El equipo ahora se llama «{h}»"));
                } else if let Some(f) = s.fields().into_iter().find(|f| f.focus.is_focused(w)) {
                    f.key(ev);
                }
                cx.notify();
            }))
            .when(!buzz_apps::movil::si(), |d| d.child(piezas::barra().child(piezas::nombre("Ajustes")).child(piezas::hueco()).child(piezas::buscador(&self.query, w))))
            .child(div().flex().flex_1().min_h_0()
                .when(ver_menu, |d| d.child(piezas::lateral(216.).id("menu").overflow_y_scroll().when(estrecha, |d| d.w_full())
                    .when(buzz_apps::movil::si(), |d| d.child(div().mb_2().child(piezas::search_box(&self.query, w))))
                    .children(NAV.iter().enumerate().map(|(i, (s, name, ic))| { let s = *s;
                        piezas::nav_item(("sec", i), glyph(ic, 19.), name.to_string(), s == top && self.query.text.is_empty()).on_click(cx.listener(move |st, _, _, cx| { st.go(s); cx.notify(); })) }))))
                .when(ver_pag, |d| d.child(div().id("page").flex_1().min_w_0().flex().flex_col().overflow_y_scroll().px(px(26.)).pt(px(20.)).when(estrecha, |d| d.pl_4().pr_4()).pb_8()
                    .when(estrecha, |d| d.child(div().mb_2().child(piezas::command("volver", "back", Some("Ajustes")).on_click(cx.listener(|s, _, _, cx| { s.dentro = false; cx.notify(); })))))
                    .when_some(msg, |r, (ok, m)| r.child(div().mb_3().child(piezas::info_bar(if ok { piezas::Severity::Success } else { piezas::Severity::Error }, m))))
                    .child(page))))
            .children(menu)
    }
}

/// Página inicial: `buzz-settings --page about|appearance|taskbar|notifications|privacy|accounts|time|keyboard|network|display|sound|power|storage|remote|apps|updates`
/// (la usan los menús contextuales del escritorio y del muelle)
fn start_page() -> Sec {
    let args: Vec<String> = std::env::args().collect();
    let name = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1))
        .or_else(|| args.iter().find_map(|a| a.strip_prefix("--page=").map(|_| a)))
        .map(|a| a.trim_start_matches("--page=").to_string()).unwrap_or_default();
    match name.as_str() {
        "about" => Sec::About, "notifications" => Sec::Notes, "privacy" => Sec::Privacy, "system" => Sec::System, "appearance" | "personalization" => Sec::Appearance, "taskbar" => Sec::Taskbar,
        "accounts" => Sec::Accounts, "time" => Sec::Time, "keyboard" => Sec::Keyboard,
        "bluetooth" | "devices" => Sec::Devices, "network" | "wifi" => Sec::Network, "display" => Sec::Display, "sound" => Sec::Sound, "power" => Sec::Power,
        "storage" => Sec::Storage, "remote" => Sec::Remote, "apps" => Sec::Apps, "update" | "updates" => Sec::Updates, _ => Sec::Appearance,
    }
}

fn main() {
    run_app("Ajustes", 980., 680., |w, cx| {
        let mut s = Settings::new(cx);
        s.refresh(true);
        s.dentro = std::env::args().any(|a| a.starts_with("--page"));
        if !buzz_apps::movil::si() { s.query.focus.focus(w, cx); } else { s.raiz.focus(w, cx); }
        // refresco periódico (estado de la red, batería, cuenta atrás de la resolución…)
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
            if this.update(cx, |s, cx| { s.bt_tick(s.sec == Sec::Devices, cx); if matches!(s.sec, Sec::Network | Sec::Display | Sec::Power | Sec::Sound | Sec::Accounts) { if s.sec == Sec::Accounts { s.bz_tick(); } cx.notify(); } }).is_err() { break; }
        }).detach();
        s
    });
}
