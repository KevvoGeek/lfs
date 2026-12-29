//! Biblioteca común de las apps gráficas de BuzzOS: tema, widgets y acceso al sistema
pub mod account_ui;
pub mod backup;
pub mod calc;
pub mod firewall;
pub mod movil; pub mod toque;
pub mod sys;
pub mod glifos; pub mod iconos; pub mod paleta; pub mod theme;
pub mod icons;
pub mod piezas; pub use piezas as fluent;
pub mod taskmgr;
pub mod archive;
pub mod drives;
pub mod edit;
pub mod encierra;
pub mod term;
pub mod trash;
pub mod audio;
pub mod video;
pub mod wine;
pub mod area;
pub mod pdf;
pub mod find;
pub mod lan;
pub mod bt;
pub mod pic;
pub mod phone;

use gpui::{
    div, prelude::*, px, size, App, Bounds, Context, Div, Render, SharedString,
    Stateful, Window, WindowBounds, WindowDecorations, WindowOptions, TitlebarOptions,
};

/// Abre la ventana principal de una app y termina el proceso al cerrarla
pub fn run_app<V: Render + 'static>(title: &'static str, w: f32, h: f32, build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static) {
    // el app_id es el nombre del ejecutable, igual que su .desktop (así el dock los relaciona)
    run_app_as(title, w, h, std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())), build)
}
/// Con otro app_id: ventanas sueltas que no deben heredar el tamaño de la principal
pub fn run_app_as<V: Render + 'static>(title: &'static str, w: f32, h: f32, app_id: Option<String>, build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static) {
    buzzster::crash::install(app_id.as_deref().unwrap_or("app"));
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).try_init();
    gpui_platform::application().with_assets(fluent::Glyphs).run(move |cx: &mut App| {
        load_fonts(cx);
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: (!movil::si()).then(|| size(px(w.min(420.)), px(h.min(260.)))),
            titlebar: Some(TitlebarOptions { title: Some(title.into()), appears_transparent: !movil::si(), ..Default::default() }),
            window_decorations: (!movil::si()).then_some(WindowDecorations::Client),
            app_id,
            window_background: if movil::si() { gpui::WindowBackgroundAppearance::Opaque } else { gpui::WindowBackgroundAppearance::Transparent },
            ..Default::default()
        };
        // para probar los informes de fallos
        if std::env::var_os("BUZZ_DEMO_PANIC").is_some() { panic!("fallo de prueba en {}", std::env::var("HOME").unwrap_or_default()); }
        if !movil::si() {
            cx.open_window(opts, |w, cx| Marco::pon(w, cx, build)).detach_and_log_err(cx);
            cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit() }).detach();
            cx.activate(true);
            return;
        }
        let r = cx.open_window(opts, |window, cx| cx.new(|cx| build(window, cx)));
        // en el móvil, quien la ha lanzado prueba entonces sin la GPU
        if movil::si() { cx.spawn(async move |_| if let Err(e) = r.await { eprintln!("no se puede abrir la ventana: {e:#}"); std::process::exit(3); }).detach(); } else { r.detach_and_log_err(cx); }
        cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit() }).detach();
        cx.activate(true);
    });
}

/// Lo que rodea a cada app del escritorio: sus botones de minimizar, maximizar y cerrar arriba a la derecha, arrastrar la
/// ventana por la cabecera y el cambio entre día y noche sin reiniciar
pub struct Marco { v: gpui::AnyView, desde: Option<gpui::Point<gpui::Pixels>> }
impl Marco {
    pub fn pon<V: Render + 'static>(w: &mut Window, cx: &mut App, build: impl FnOnce(&mut Window, &mut Context<V>) -> V) -> gpui::Entity<Marco> {
        w.set_rem_size(px(16. * theme::letra()));
        let v = cx.new(|cx| build(w, cx));
        cx.new(|cx| {
            cx.observe(&v, |_, _, cx| cx.notify()).detach();
            cx.spawn_in(w, async move |me, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
                if !theme::mira() { if me.upgrade().is_none() { break; } continue; }
                if me.update_in(cx, |_: &mut Marco, w, _| { w.set_rem_size(px(16. * theme::letra())); w.refresh(); }).is_err() { break; }
            }).detach();
            Marco { v: v.into(), desde: None }
        })
    }
}
impl Render for Marco {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        use gpui::{MouseButton, MouseDownEvent, MouseMoveEvent};
        let entera = w.is_fullscreen();
        div().size_full().relative().overflow_hidden().bg(theme::bg()).text_color(theme::text()).font_family(theme::FONT)
            .when(!entera, |d| d
                .on_mouse_down(MouseButton::Left, cx.listener(|m, e: &MouseDownEvent, w, _| {
                    m.desde = None;
                    if f32::from(e.position.y) > piezas::CABECERA { return; }
                    if e.click_count == 2 { w.zoom_window(); } else { m.desde = Some(e.position); }
                }))
                .on_mouse_move(cx.listener(|m, e: &MouseMoveEvent, w, _| {
                    let Some(d) = m.desde else { return };
                    if e.pressed_button != Some(MouseButton::Left) { m.desde = None; return; }
                    let (x, y) = (f32::from(e.position.x - d.x), f32::from(e.position.y - d.y));
                    if x * x + y * y > 25. { m.desde = None; w.start_window_move(); }
                })))
            .child(self.v.clone())
            .when(!entera, |d| d.child(piezas::botones(w.is_maximized())))
    }
}

/// Fuentes incrustadas: las apps no dependen de la configuración de fontconfig del sistema
pub fn load_fonts(cx: &App) {
    use std::borrow::Cow;
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Light.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/DejaVuSans.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/DejaVuSansMono.ttf")),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts) { log::error!("no se pudieron cargar las fuentes: {e}"); }
}

/// Contenedor raíz de cada ventana: fuente, fondo y color de texto de BuzzOS
pub fn root() -> Div {
    // en el escritorio el cristal ya lo pone `Marco`: dos capas lo taparían
    div().size_full().flex().flex_col().font_family(theme::FONT).when(movil::si(), |d| d.bg(theme::bg())).text_color(theme::text())
}

/// Botón: el principal, de tinta
pub fn button(id: impl Into<SharedString>, label: impl Into<SharedString>, kind: Kind) -> Stateful<Div> {
    use piezas::Suelto;
    let (bg, fg, hover) = match kind {
        Kind::Primary => (theme::button(), theme::on_button(), theme::button_hover()),
        Kind::Danger => (theme::danger_dim(), theme::danger(), gpui::rgb(theme::mix(theme::p().malt, theme::p().mal, 0.14))),
        Kind::Normal => (theme::panel_hi(), theme::text(), theme::border()),
    };
    div().id(id.into()).suelto().flex_none().px(px(18.)).py(px(8.)).rounded(px(if movil::si() { 14. } else { 10. })).bg(bg).text_color(fg).text_sm().font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer().hover(move |s| s.bg(hover)).when(!movil::si(), |d| d.flex().items_center().justify_center()).child(label.into())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Primary, Normal, Danger }

/// Barra de progreso horizontal (0.0 - 1.0)
pub fn meter(frac: f32, color: gpui::Rgba) -> Div {
    let f = frac.clamp(0.0, 1.0);
    div().h(px(8.)).w_full().rounded_full().bg(theme::panel_hi())
        .child(div().h_full().rounded_full().bg(color).w(gpui::relative(f)))
}

mod field;
pub use field::SearchField;

/// Barra con lo que hace bpm: porcentaje y texto; si aún no se sabe, «Preparando…»
pub fn progreso_vista(p: &sys::Progreso) -> Div {
    let (f, t) = p.lock().unwrap().clone();
    let txt = if f < 0.0 { "Preparando…".to_string() } else { format!("{} · {}%", if t.is_empty() { "Trabajando…" } else { t.as_str() }, (f * 100.0).round() as u32) };
    div().flex().flex_col().gap_1().w_full()
        .child(div().text_xs().text_color(theme::muted()).child(txt))
        .child(meter(f.max(0.02), theme::accent()))
}

/// Repinta cada 200 ms mientras `sigue` diga que hay trabajo (para que se vea el progreso)
pub fn repinta_mientras<T: 'static>(cx: &mut gpui::Context<T>, sigue: impl Fn(&T) -> bool + 'static) {
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
        let Ok(seguir) = this.update(cx, |s, cx| { cx.notify(); sigue(s) }) else { break };
        if !seguir { break; }
    }).detach();
}

pub fn human(n: u64) -> String {
    let u = ["B", "KiB", "MiB", "GiB", "TiB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < 4 { v /= 1024.0; i += 1; }
    if i == 0 { format!("{n} B") } else { format!("{v:.1} {}", u[i]) }
}

/// Carpeta personal XDG («DESKTOP», «DOWNLOAD», «DOCUMENTS», «PICTURES», «MUSIC», «VIDEOS») según
/// ~/.config/user-dirs.dirs (la crea buzz-shell al entrar); si no está, el nombre en español
pub fn user_dir(kind: &str) -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/root".into()));
    let def = match kind { "DESKTOP" => "Escritorio", "DOWNLOAD" => "Descargas", "DOCUMENTS" => "Documentos", "PICTURES" => "Imágenes",
        "MUSIC" => "Música", "VIDEOS" => "Vídeos", "TEMPLATES" => "Plantillas", "PUBLICSHARE" => "Público", _ => "" };
    let key = format!("XDG_{kind}_DIR=");
    std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok()
        .and_then(|c| c.lines().find_map(|l| l.trim().strip_prefix(&key).map(|v| v.trim().trim_matches('"').to_string())))
        .map(|v| match v.strip_prefix("$HOME") { Some(r) => home.join(r.trim_start_matches('/')), None => v.into() })
        .unwrap_or_else(|| home.join(def))
}

/// Copia recursiva (archivos, carpetas y enlaces)
pub fn copy_rec(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    let m = from.symlink_metadata()?;
    if m.file_type().is_symlink() { std::os::unix::fs::symlink(std::fs::read_link(from)?, to) }
    else if m.is_dir() {
        std::fs::create_dir(to)?;
        for e in std::fs::read_dir(from)? { let e = e?; copy_rec(&e.path(), &to.join(e.file_name()))?; }
        Ok(())
    } else {
        // create_new: nunca se escribe encima de otro archivo
        let mut o = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
        std::io::copy(&mut std::fs::File::open(from)?, &mut o)?;
        // los permisos y la fecha, si el disco de destino los admite (FAT y móviles, no)
        let _ = o.set_permissions(m.permissions());
        if let Ok(t) = m.modified() { let _ = o.set_modified(t); }
        Ok(())
    }
}

/// Nombre libre en `dir` («archivo (2).txt»)
pub fn free_name(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    let taken = |p: &std::path::Path| p.symlink_metadata().is_ok();
    if !taken(&p) { return p; }
    let (stem, ext) = match name.rsplit_once('.') { Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")), _ => (name.to_string(), String::new()) };
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !taken(p)).unwrap()
}


/// Una orden al escritorio, sin esperar respuesta
pub fn tell_shell(line: impl Into<String>) {
    let l = line.into();
    std::thread::spawn(move || if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
        use std::io::{Read, Write};
        if let Ok(mut s) = std::os::unix::net::UnixStream::connect(std::path::PathBuf::from(d).join("buzz-shell.sock")) { let _ = writeln!(s, "{l}"); let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2))); let _ = s.read(&mut [0; 64]); }
    });
}
