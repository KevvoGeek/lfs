//! El escritorio: qué apps y ventanas hay, sus menús y lo que hace cada cosa. Se dibuja en ui.rs, cada capa en memoria con tiny-skia
use crate::draw::*;
use smithay::{
    backend::{allocator::Fourcc, renderer::element::memory::MemoryRenderBuffer},
    desktop::Window,
    utils::{Logical, Point, Rectangle, Transform},
};
use crate::icons::Icons;
use std::{collections::HashMap, process::Command, time::{Instant, SystemTime}};
use tiny_skia::Pixmap;

#[path = "desk.rs"]
pub mod desk;
#[path = "ui.rs"]
pub mod ui;
pub use ui::{titlebar, titlebar_hit};

/// Lo que ocupan arriba las pastillas y abajo el muelle: una ventana maximizada queda entre los dos
pub const BAR_H: i32 = 68;
pub const TB_H: i32 = 104;
/// Aire a los lados de una ventana maximizada
pub const LADO: i32 = 8;
/// La barra fina de las ventanas que no traen la suya
pub const TITLE_H: i32 = 40;
/// Radio de las ventanas de BuzzOS y de las ajenas
pub const RADIO: f32 = 16.0;
pub const RADIO_AJENA: f32 = 14.0;
/// Zona por fuera de la ventana donde se puede tirar del borde
pub const EDGE: i32 = 8;

pub struct App { pub name: String, pub exec: String, pub id: String, pub icon: Option<Pixmap>, pub comment: String,
    /// tareas propias de la app («Nueva ventana de incógnito»…): nombre y orden
    pub acts: Vec<(String, String)>,
    /// su .desktop
    pub file: String }

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Launcher, Quick, Calendar, CalMove(i32), Power, Tema,
    Launch(usize), Window(usize), Run(String), OpenFile(String),
    /// Win+P: cómo se usan las pantallas
    Project(String),
    Drives, Eject(String), Lock, Tablet, Night, Terminal, VolMute, VolBar, ShowDesktop, Logout, Reboot, Poweroff,
    // menús contextuales (clic derecho)
    Pin(String), Unpin(String), StartPin(String), StartUnpin(String), Refresh,
    /// mover una app de las del principio: -1, 1 o 0 (al principio)
    StartMove(String, i32),
    /// cerrar todas las ventanas de una app
    CloseAll(usize),
    WinMin(usize), WinMax(usize), WinClose(usize),
    // recortes
    SnipMode(u8), SnipCancel, RecStop, OpenCapture(String),
    Clip(u32), ClipDel(u32), ClipPin(u32), ClipClear,
    NoteAct(u32, String), NoteClose(u32), NotesClear, NoteDnd,
    // pantalla de bienvenida (buzz-dm)
    GUser(usize), GSubmit, GPoweroff, GReboot,
    /// «No» al permiso de administrador
    AskNo,
    /// Papelera del escritorio
    Trash,
    DeskSort,
}

/// Elemento de un menú contextual (clic derecho); `sep` dibuja una línea antes
#[derive(Clone, Debug, PartialEq)]
pub struct CtxItem { pub label: String, pub icon: &'static str, pub action: Action, pub sep: bool }
fn item(label: impl Into<String>, icon: &'static str, action: Action) -> CtxItem { CtxItem { label: label.into(), icon, action, sep: false } }
fn sep(mut i: CtxItem) -> CtxItem { i.sep = true; i }

/// Estado de la pantalla de bienvenida (`buzz-shell --greeter`, la lanza buzz-dm)
pub struct Greeter {
    /// (usuario, nombre para mostrar)
    pub users: Vec<(String, String)>,
    pub sel: usize,
    pub pw: String,
    /// false: pantalla de bloqueo (reloj); true: pedir contraseña
    pub unlocked: bool,
    pub error: Option<String>,
    pub busy: bool,
    pub power: bool,
    /// sesión bloqueada (Win+L): un solo usuario y la contraseña la comprueba buzz-unlock
    pub lock: bool,
    /// en vez de bloquear, se pide permiso para abrir un programa como administrador (admin.rs)
    pub ask: Option<crate::admin::Ask>,
    sent: String,
    done: bool,
    tx: std::sync::mpsc::Sender<String>,
    rx: std::sync::mpsc::Receiver<String>,
}

impl Greeter {
    pub fn new() -> Self {
        let mut users: Vec<(String, String)> = std::fs::read_to_string("/etc/passwd").unwrap_or_default().lines().filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            let uid: u32 = f.get(2)?.parse().ok()?;
            let sh = f.get(6).copied().unwrap_or("");
            if !(1000..60000).contains(&uid) || sh.ends_with("nologin") || sh.ends_with("false") { return None; }
            let gecos = f.get(4).and_then(|g| g.split(',').next()).filter(|g| !g.trim().is_empty()).unwrap_or(f[0]);
            Some((f[0].to_string(), gecos.to_string()))
        }).collect();
        // sin usuarios normales (sistema live): root
        if users.is_empty() { users.push(("root".into(), "root".into())); }
        let last = std::fs::read_to_string(Self::last_path()).unwrap_or_default();
        let sel = users.iter().position(|(u, _)| *u == last.trim()).unwrap_or(0);
        // las respuestas de buzz-dm llegan por la entrada estándar
        let (tx, rx) = std::sync::mpsc::channel();
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let tx = tx2;
            use std::io::BufRead;
            for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; if tx.send(l).is_err() { break; } }
        });
        Greeter { users, sel, pw: String::new(), unlocked: true, error: None, busy: false, power: false, lock: false, ask: None, sent: String::new(), done: false, tx, rx }
    }
    /// Bloqueo de la sesión actual; None si el usuario no tiene contraseña con la que volver a entrar
    pub fn locked() -> Option<Self> {
        if !Command::new("/usr/bin/buzz-unlock").arg("--can").status().is_ok_and(|s| s.success()) { return None; }
        let user = status().user;
        let shown = std::fs::read_to_string("/etc/passwd").unwrap_or_default().lines().find_map(|l| { let f: Vec<&str> = l.split(':').collect();
            (f[0] == user).then(|| f.get(4).and_then(|g| g.split(',').next()).filter(|g| !g.trim().is_empty()).unwrap_or(f[0]).to_string()) }).unwrap_or_else(|| user.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        Some(Greeter { users: vec![(user, shown)], sel: 0, pw: String::new(), unlocked: true, error: None, busy: false, power: false, lock: true, ask: None, sent: String::new(), done: false, tx, rx })
    }
    fn last_path() -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join("last-user")
    }
    /// Envía la contraseña a buzz-dm
    pub fn submit(&mut self) {
        if self.busy { return; }
        if self.lock {
            if self.ask.is_some() { if self.pw.is_empty() { return; } self.sent = self.pw.clone(); }
            let (pw, tx) = (std::mem::take(&mut self.pw), self.tx.clone());
            self.busy = true; self.error = None;
            std::thread::spawn(move || {
                use std::{io::Write, process::Stdio};
                let r = Command::new("/usr/bin/buzz-unlock").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().and_then(|mut c| { c.stdin.take().unwrap().write_all(pw.as_bytes())?; c.wait_with_output() });
                let _ = tx.send(match r {
                    Ok(o) if o.status.success() => "OK".into(),
                    Ok(o) => format!("FAIL {}", String::from_utf8_lossy(&o.stdout).trim()),
                    Err(e) => format!("FAIL {e}"),
                });
            });
            return;
        }
        let user = self.users[self.sel].0.clone();
        let _ = std::fs::write(Self::last_path(), &user);
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "AUTH {user}\t{}", self.pw);
        let _ = o.flush();
        self.busy = true; self.error = None;
    }
    pub fn request(&self, what: &str) {
        if self.lock { spawn(if what == "REBOOT" { "bpower reboot" } else { "bpower poweroff" }); return; }
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{what}");
        let _ = o.flush();
    }
    /// Respuesta de buzz-dm: true si cambió algo
    fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(l) = self.rx.try_recv() {
            changed = true;
            if l == "OK" { if self.lock { self.done = true; continue; } std::process::exit(0); }
            if let Some(m) = l.strip_prefix("FAIL ") { self.error = Some(m.to_string()); self.pw.clear(); self.sent.clear(); self.busy = false; }
        }
        changed
    }
    pub fn select(&mut self, i: usize) { if i != self.sel { self.sel = i; self.pw.clear(); self.error = None; } self.unlocked = true; self.power = false; }
}

#[derive(Clone)]
pub struct WinInfo { pub window: Window, pub title: String, pub app_id: String, pub focused: bool, pub minimized: bool }

/// `anim`: es de un menú o un panel, y entra con un fundido
/// Lo que dibujó una parte de la interfaz la última vez, con lo que había que tener igual para no repetirlo
pub struct Pieza { clave: String, raton: Option<Action>, capas: Vec<Layer>, zonas: Vec<(Rectangle<i32, Logical>, Action)> }
#[derive(Clone)]
pub struct Layer { pub buf: MemoryRenderBuffer, pub x: i32, pub y: i32, pub anim: bool }

/// Archivo reciente para «Recomendado»
#[derive(Clone)]
pub struct Recent { pub path: String, pub name: String, pub when: SystemTime, pub dir: bool }

pub fn to_buffer(pm: &Pixmap) -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(pm.data(), Fourcc::Abgr8888, (pm.width() as i32, pm.height() as i32), 1, Transform::Normal, None)
}

/// El puntero lo pone la propia gráfica encima de todo, sin recomponer nada debajo; solo admite este orden de colores
fn para_cursor(pm: &Pixmap) -> MemoryRenderBuffer {
    let mut d = pm.data().to_vec(); for p in d.chunks_exact_mut(4) { p.swap(0, 2); }
    MemoryRenderBuffer::from_slice(&d, Fourcc::Argb8888, (pm.width() as i32, pm.height() as i32), 1, Transform::Normal, None)
}

pub fn spawn(cmd: &str) {
    tracing::info!("lanzando: {cmd}");
    let mut c = Command::new("/bin/sh");
    c.arg("-c").arg(format!("exec {cmd}")).env_remove("RUST_LOG").stdin(std::process::Stdio::null());
    // sin la consola desde la que arrancó la sesión: queda detrás del escritorio y, si algo pregunta ahí, nadie lo ve
    unsafe { std::os::unix::process::CommandExt::pre_exec(&mut c, || { libc::setsid(); Ok(()) }); }
    match c.spawn() {
        Ok(mut c) => { std::thread::spawn(move || { let _ = c.wait(); }); }
        Err(e) => tracing::warn!("no se pudo lanzar {cmd}: {e}"),
    }
}

/// Lee las aplicaciones de los archivos .desktop
pub fn load_apps(icons: &mut crate::icons::Icons) -> Vec<App> {
    let mut dirs = vec!["/usr/share/applications".to_string(), "/usr/local/share/applications".to_string()];
    if let Ok(h) = std::env::var("HOME") { dirs.push(format!("{h}/.local/share/applications")); }
    if let Ok(x) = std::env::var("BUZZ_SHELL_APPS") { dirs = vec![x]; }
    let mut apps: Vec<App> = vec![];
    let mut lists: Vec<(bool, Vec<std::path::PathBuf>)> = dirs.iter().map(|d| (false, std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")).collect())).collect();
    lists.push((true, crate::winapps::files()));
    for (win, mut files) in lists {
        files.sort();
        for f in files {
            let Ok(txt) = std::fs::read_to_string(&f) else { continue };
            if win && !crate::winapps::is_wine(&txt) { continue; }
            let clean = |v: &str| if win { crate::winapps::command(&txt) } else { v.split_whitespace().filter(|a| !a.starts_with('%')).collect::<Vec<_>>().join(" ") };
            let (mut acts, mut in_act): (Vec<(String, String)>, bool) = (vec![], false);
            let (mut name, mut name_es, mut exec, mut icon, mut comment, mut hidden, mut in_entry) = (String::new(), String::new(), String::new(), String::new(), String::new(), false, false);
            for l in txt.lines() {
                let l = l.trim();
                if l.starts_with('[') {
                    in_entry = l == "[Desktop Entry]";
                    in_act = l.starts_with("[Desktop Action ");
                    if in_act { acts.push((String::new(), String::new())); }
                    continue;
                }
                let Some((k, v)) = l.split_once('=') else { continue };
                if let (true, Some(a)) = (in_act, acts.last_mut()) {
                    match k.trim() {
                        "Name" if a.0.is_empty() => a.0 = v.trim().into(), "Name[es]" => a.0 = v.trim().into(),
                        "Exec" => a.1 = clean(v), _ => {}
                    }
                }
                if !in_entry { continue; }
                match k.trim() {
                    "Name" => name = v.trim().into(),
                    "Name[es]" => name_es = v.trim().into(),
                    "Exec" => exec = clean(v),
                    "Icon" => icon = v.trim().into(),
                    "Comment" | "Comment[es]" => comment = v.trim().into(),
                    "NoDisplay" | "Hidden" => hidden |= v.trim() == "true",
                    "Type" => hidden |= v.trim() != "Application",
                    _ => {}
                }
            }
            if hidden || exec.is_empty() { continue; }
            let id = f.file_stem().unwrap().to_string_lossy().to_lowercase();
            // «Uninstall» lo usan muchos: el menú del programa forma parte del nombre
            let id = if win { format!("win:{}", f.to_string_lossy().rsplit_once("/applications/wine/").map_or(id.clone(), |x| x.1.trim_end_matches(".desktop").trim_start_matches("Programs/").to_lowercase())) } else { id };
            if win && apps.iter().any(|a| a.id.starts_with("win:") && a.name == name && a.exec == exec) { continue; }
            if apps.iter().any(|a| a.id == id) { continue; }
            apps.push(App { name: if name_es.is_empty() { name } else { name_es }, exec, icon: icons.get(&[&icon, &id, "application-x-executable"], 128), id, comment,
                acts: acts.into_iter().filter(|a| !a.0.is_empty() && !a.1.is_empty()).take(6).collect(), file: f.to_string_lossy().into_owned() });
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Icono de la muelle pulsado (y quizá arrastrándose)
pub struct TaskDrag { pub key: String, pub act: Action, pub start: i32, pub x: i32, pub moved: bool }

pub struct Shell {
    /// las pantallas; la primera es la principal
    pub rects: Vec<Rectangle<i32, Logical>>,
    /// dónde estaba cada una antes de un cambio
    pub placed: Vec<(String, Rectangle<i32, Logical>)>,
    /// iconos que dan las propias ventanas, por app_id
    pub win_icons: HashMap<String, Pixmap>,
    /// orden de los iconos de la barra en esta sesión, anclados y abiertos
    task_order: Vec<String>,
    pub task_drag: Option<TaskDrag>,
    /// puntero de cambio de tamaño, encima de un borde o tirando de él
    pub edge_cursor: Option<&'static str>,
    /// se está arrastrando el volumen
    pub vol_drag: bool,
    /// centro del icono de expulsar
    pub drives_x: i32,
    /// recién desbloqueado: hay que devolver el teclado a la ventana de delante
    pub just_unlocked: bool,
    vol_bar: (f32, f32),
    pub fonts: Fonts,
    pub icons: Icons,
    pub apps: Vec<App>,
    pub pinned: Vec<String>,
    /// buscador abierto
    pub launcher: bool,
    pub query: String,
    /// panel abierto (ajustes rápidos, avisos y calendario)
    pub calendar: bool,
    pub cal_offset: i32,
    /// dónde está el botón de apagado visible (para anclar su menú)
    pub power_anchor: Option<(i32, i32)>,
    /// menú contextual abierto: punto del clic y elementos
    pub ctx: Option<(i32, i32, Vec<CtxItem>)>,
    pub scroll: usize,
    /// resultado elegido con las flechas
    pub elegido: usize,
    /// el muelle se esconde bajo las ventanas; a la vista porque el ratón está abajo; hay una ventana encima de su sitio
    pub esconde: bool, pub asomado: bool, pub tapado: bool,
    pub anima: bool,
    /// cuándo se abrió lo que hay abierto
    pub desde: Option<Instant>,
    pub sombras: HashMap<(u32, u32, u32), MemoryRenderBuffer>,
    pub panel_r: Rectangle<i32, Logical>,
    /// las partes ya dibujadas, y si lo que se dibuja ahora entra con un fundido
    piezas: HashMap<&'static str, Pieza>, pub(crate) con_fundido: bool,
    pub pills_x: i32,
    /// el fondo es claro donde se escriben los nombres de los iconos
    claro: bool,
    /// el fondo desenfocado, para lo que se dibuja aquí y para las ventanas
    pub borroso: Option<(Pixmap, MemoryRenderBuffer)>,
    pub night: bool,
    /// historial del portapapeles (Win+V)
    pub clips: crate::clip::Clips,
    /// capa de recorte abierta (Impr Pant / Win+Mayús+S)
    pub snip: Option<crate::snip::Snip>,
    /// aviso en la esquina
    /// notificaciones emergentes a la vista
    pub pops: Vec<crate::notify::Note>,
    pub note_scroll: usize,
    /// hay una ventana en pantalla completa delante
    pub full: bool,
    /// alguien controla el equipo por escritorio remoto
    pub remote: bool,
    /// grabando la pantalla desde entonces
    pub rec: Option<std::time::Instant>,
    pub tablet_forced: Option<bool>,
    pub hover: Option<Action>,
    pub dirty: bool,
    pub minimized: Vec<Window>,
    pub size: (i32, i32),
    pub layers: Vec<Layer>,           // de arriba a abajo
    pub wallpaper: Option<Layer>,
    /// luz nocturna: velo cálido sobre todo
    pub night_layer: Option<Layer>,
    pub hits: Vec<(Rectangle<i32, Logical>, Action)>,
    /// lo que tenía el ratón debajo al dibujar
    pintado: Option<Action>,
    pub windows: Vec<WinInfo>,        // las de la barra, en el orden de Action::Window
    recent: Vec<Recent>,
    tray: String,
    clock: (String, String),
    apps_sig: String,
    apps_seen: bool,
    /// hay algo en la Papelera
    trash_full: bool,
    /// iconos del escritorio (detrás de las ventanas)
    desk: desk::Desk,
    /// programas recién instalados
    news: Vec<(String, SystemTime)>,
    cfg_sig: String,
    cfg_checked: Instant,
    /// Energía: apagar la pantalla / suspender tras tantos segundos sin usar el equipo (0 = nunca)
    pub screen_off: u64,
    pub sleep_after: u64,
    /// pantalla «apagada» por inactividad
    pub blank: bool,
    sig: String,
    pub cursors: HashMap<&'static str, (MemoryRenderBuffer, (i32, i32))>,
    /// modo pantalla de bienvenida
    pub greeter: Option<Greeter>,
}

/// Archivo de configuración: primero el del usuario (~/.config/buzz-shell, lo escribe Ajustes), luego /etc/buzz-shell
pub fn config_path(name: &str) -> Option<std::path::PathBuf> {
    let user = std::env::var("HOME").ok().map(|h| std::path::PathBuf::from(h).join(".config/buzz-shell").join(name));
    user.filter(|p| p.exists()).or_else(|| Some(std::path::Path::new("/etc/buzz-shell").join(name)).filter(|p| p.exists()))
}
/// Guarda (o quita, con None) un ajuste del usuario
pub fn set_config(name: &str, v: Option<&str>) {
    let Some(h) = std::env::var_os("HOME") else { return };
    let p = std::path::PathBuf::from(h).join(".config/buzz-shell").join(name);
    let _ = match v { Some(v) => std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, v)), None => std::fs::remove_file(&p) };
}
pub fn config(name: &str) -> Option<String> { config_path(name).and_then(|p| std::fs::read_to_string(p).ok()) }

/// Firma de los archivos de configuración (ruta + fecha) para recargar en caliente
/// ~/.config/buzz-shell/power: «screen_off=MIN» y «sleep=MIN» (0 = nunca). Por defecto: pantalla a los 10 min, sin suspender
pub fn power_cfg() -> (u64, u64) {
    let c = config("power").unwrap_or_default();
    let get = |k: &str, d: u64| c.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(d);
    (get("screen_off=", 10) * 60, get("sleep=", 0) * 60)
}

fn config_sig() -> String {
    ["icon-theme", "dock", "theme", "wallpaper", "start", "power", "muelle", "animaciones"].iter().map(|n| match config_path(n) {
        Some(p) => format!("{}:{:?};", p.display(), std::fs::metadata(&p).and_then(|m| m.modified()).ok()),
        None => ";".into(),
    }).collect()
}

/// Cambia al instalar o quitar programas. La carpeta de bpm se toca al final, cuando los iconos ya están en su sitio
fn apps_sig() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    ["/usr/share/applications", "/usr/local/share/applications", "/var/lib/bpm/local", &format!("{home}/.local/share/applications")].iter()
        .map(|d| format!("{:?};", std::fs::metadata(d).and_then(|m| m.modified()).ok())).collect::<String>() + &crate::winapps::stamp()
}

/// ¿Hay algo en la Papelera de la carpeta personal?
fn trash_full() -> bool {
    let d = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    std::fs::read_dir(d.join("Trash/files")).is_ok_and(|mut d| d.next().is_some())
}

fn wallpaper_style() -> String { config("wallpaper").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "ondas".into()) }
/// Ajustes → Aspecto: «muelle» = esconder, «animaciones» = no
fn esconde() -> bool { config("muelle").is_some_and(|t| t.trim() == "esconder") }
fn anima() -> bool { config("animaciones").is_none_or(|t| t.trim() != "no") }

/// Lo siguiente del calendario («Comida en casa, a las 14:00»). Lo dice buzz-calendar, que se pregunta cada minuto sin esperar
pub fn proximo() -> String {
    use std::sync::Mutex;
    static P: Mutex<(String, Option<Instant>)> = Mutex::new((String::new(), None));
    let mut p = P.lock().unwrap();
    if p.1.is_none_or(|t| t.elapsed().as_secs() >= 60) && std::path::Path::new("/usr/bin/buzz-calendar").exists() {
        p.1 = Some(Instant::now());
        std::thread::spawn(|| { let o = Command::new("/usr/bin/buzz-calendar").arg("--proximo").stdin(std::process::Stdio::null()).output(); if let Ok(o) = o { let s = String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string(); P.lock().unwrap().0 = s; } });
    }
    p.0.clone()
}

/// Terminal: $BUZZ_TERMINAL, si no buzz-terminal, foot o weston-terminal
pub fn terminal() -> String {
    std::env::var("BUZZ_TERMINAL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| {
        let has = |b: &str| std::env::var("PATH").unwrap_or_default().split(':').any(|d| std::path::Path::new(d).join(b).exists());
        if has("buzz-terminal") { "buzz-terminal".into() } else if has("foot") { "foot".into() } else { "weston-terminal".into() }
    })
}

/// Guarda una lista en ~/.config/buzz-shell/NOMBRE (una entrada por línea)
pub fn save_lines(name: &str, v: &[String]) {
    let Ok(h) = std::env::var("HOME") else { return };
    let d = std::path::Path::new(&h).join(".config/buzz-shell");
    let _ = std::fs::create_dir_all(&d);
    if let Err(e) = std::fs::write(d.join(name), v.join("\n") + "\n") { tracing::warn!("no se pudo guardar {name}: {e}"); }
}

fn lines_of(name: &str) -> Option<Vec<String>> {
    config(name).map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect())
}
/// Una sola vez: quien tenía anclada la terminal de antes (foot) pasa a tener la de BuzzOS en el mismo sitio
fn migrate_terminal() {
    let Some(d) = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/buzz-shell")) else { return };
    let mark = d.join(".terminal");
    let Ok(t) = std::fs::read_to_string(d.join("dock")) else { return };
    if mark.exists() { return; }
    let has = t.lines().any(|l| l.trim() == "buzz-terminal");
    let v: Vec<String> = t.lines().filter_map(|l| if l.trim() != "foot" { Some(l.to_string()) } else if has { None } else { Some("buzz-terminal".into()) }).collect();
    if std::fs::write(&mark, "").is_ok() { save_lines("dock", &v); }
}

fn load_pinned() -> Vec<String> {
    lines_of("dock").unwrap_or_else(|| ["buzz-files", "brave-browser", "buzz-terminal", "buzz-store", "buzz-settings"].map(String::from).to_vec())
}

/// «Cerrar sesión»: deja una marca para que la sesión de consola termine y se pida usuario y contraseña
/// (aunque esté activo el inicio automático); la lee /etc/profile.d/buzz-session.sh
pub fn mark_logout() {
    if let Ok(d) = std::env::var("XDG_RUNTIME_DIR") { let _ = std::fs::write(std::path::Path::new(&d).join("buzz-logout"), b""); }
}

/// Comillas simples para /bin/sh
fn sh_quote(s: &str) -> String { format!("'{}'", s.replace('\'', "'\\''")) }

/// Archivos modificados hace poco en la carpeta personal (sin ocultos, 3 niveles)
/// Programas instalados después de la primera vez que se miró: (id, cuándo). La lista de los ya vistos va en «vistas»
fn new_apps(apps: &[App]) -> Vec<(String, SystemTime)> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let old: Option<HashMap<String, u64>> = lines_of("vistas").map(|v| v.iter().filter_map(|l| l.rsplit_once(' ').and_then(|(a, t)| Some((a.to_string(), t.parse().ok()?)))).collect());
    // la primera vez nada es nuevo
    let seen: Vec<(String, u64)> = apps.iter().map(|a| (a.id.clone(), match &old { None => 0, Some(m) => m.get(&a.id).copied().unwrap_or(now) })).collect();
    if old.as_ref().is_none_or(|m| m.len() != seen.len() || seen.iter().any(|s| !m.contains_key(&s.0))) {
        save_lines("vistas", &seen.iter().map(|(a, t)| format!("{a} {t}")).collect::<Vec<_>>());
    }
    let mut v: Vec<_> = seen.into_iter().filter(|s| now.saturating_sub(s.1) < 7 * 86400).collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.1));
    v.into_iter().map(|(a, t)| (a, SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(t))).collect()
}

fn recent_files() -> Vec<Recent> {
    let Ok(home) = std::env::var("HOME") else { return vec![] };
    let mut out = vec![];
    let mut todo = vec![(std::path::PathBuf::from(&home), 0)];
    let mut seen = 0;
    while let Some((d, depth)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            seen += 1; if seen > 4000 { break; }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') { continue; }
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() { if depth < 3 { todo.push((e.path(), depth + 1)); } continue; }
            if let Ok(t) = m.modified() { out.push(Recent { path: e.path().to_string_lossy().into_owned(), name, when: t, dir: false }); }
        }
    }
    out.sort_by(|a, b| b.when.cmp(&a.when));
    out.truncate(600);
    out
}

fn ago(t: SystemTime) -> String {
    let s = SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match s { 0..=59 => "ahora mismo".into(), 60..=3599 => format!("hace {} min", s / 60), 3600..=86399 => format!("hace {} h", s / 3600),
        86400..=172799 => "ayer".into(), _ => format!("hace {} días", s / 86400) }
}

/// Abre un archivo: carpetas e imágenes en Archivos, el resto en el editor
const BROWSER: &str = "/usr/bin/brave-browser";
const BROWSER_EXTS: [&str; 10] = ["html", "htm", "xhtml", "pdf", "png", "jpg", "jpeg", "svg", "gif", "webp"];

pub fn open_file(path: &str) {
    let p = std::path::Path::new(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // acceso directo a un programa de Windows en el escritorio
    if let Some(c) = crate::winapps::shortcut(p) { return spawn(&c); }
    if ["exe", "msi", "bat", "lnk"].contains(&ext.as_str()) && std::path::Path::new("/usr/bin/buzz-wine").exists() { return spawn(&format!("buzz-wine {}", sh_quote(path))); }
    if p.is_dir() { spawn(&format!("buzz-files {}", sh_quote(path))); }
    else if ["zip", "7z", "rar", "tar", "tgz", "txz", "gz", "xz", "bz2", "zst", "bpk", "iso"].contains(&ext.as_str()) && std::path::Path::new("/usr/bin/buzz-archive").exists() { spawn(&format!("buzz-archive {}", sh_quote(path))); }
    else if let Some(app) = [("docx doc docm odt rtf", "wordcraft"), ("xlsx xls xlsm ods csv tsv", "gridcraft"), ("pptx ppt pptm ppsx odp", "deckcraft")].iter()
        .find(|x| x.0.split(' ').any(|k| k == ext) && std::path::Path::new("/usr/bin").join(x.1).exists()).map(|x| x.1) { spawn(&format!("{app} {}", sh_quote(path))); }
    else if let Some(app) = [("png apng jpg jpeg jfif gif webp bmp tif tiff ico svg tga qoi hdr", "buzz-photos"), ("mp3 flac ogg oga opus m4a m4b aac wav aif aiff mka weba", "buzz-music"), ("mp4 m4v mkv webm avi mov mpg mpeg wmv flv ogv 3gp ts m2ts mts vob divx", "buzz-video"), ("mp4 m4v mkv webm avi mov mpg mpeg wmv flv ogv 3gp", "mpv")].iter()
        .find(|x| x.0.split(' ').any(|k| k == ext) && std::path::Path::new("/usr/bin").join(x.1).exists()).map(|x| x.1) { spawn(&format!("{app} {}", sh_quote(path))); }
    // el navegador, si está instalado, abre páginas y PDF
    else if BROWSER_EXTS.contains(&ext.as_str()) && std::path::Path::new(BROWSER).exists() { spawn(&format!("{BROWSER} {}", sh_quote(path))); }
    else if ["png", "jpg", "jpeg", "svg", "gif", "webp", "pdf", "mp3", "ogg", "mp4", "mkv"].contains(&ext.as_str()) {
        spawn(&format!("buzz-files {}", sh_quote(&p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())));
    } else if std::path::Path::new("/usr/bin/buzz-edit").exists() { spawn(&format!("buzz-edit {}", sh_quote(path))); }
    else { spawn(&format!("{} -e bedit {}", terminal(), sh_quote(path))); }
}

const DIAS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

impl Shell {
    /// Si Ajustes cambió algo (tema de iconos, barra, color, fondo), recargar (como mucho cada 2 s)
    fn check_config(&mut self) {
        if self.cfg_checked.elapsed() < std::time::Duration::from_secs(2) { return; }
        self.cfg_checked = Instant::now();
        // la red y la batería cambian sin que cambie nada más: se miran aquí, cada 2 s
        if !self.apps_seen && self.greeter.is_none() { self.apps_seen = true; self.news = new_apps(&self.apps); }
        let st = status();
        let tray = format!("{:?}{:?}", st.net, st.battery);
        if tray != self.tray { self.tray = tray; self.dirty = true; }
        self.trash_full = trash_full();
        if crate::paleta::mira() { self.cambia_tema(); }
        if self.greeter.is_none() { self.desk_scan(); }
        let a = apps_sig();
        if a != self.apps_sig {
            tracing::info!("programas instalados o quitados: recargo la lista");
            self.apps_sig = a;
            self.icons = Icons::new();
            self.apps = load_apps(&mut self.icons);
            self.apps_seen = false;
            // un menú abierto apunta a las apps por su posición en la lista anterior
            self.ctx = None;
            self.dirty = true;
        }
        let sig = config_sig();
        if sig == self.cfg_sig { return; }
        tracing::info!("configuración cambiada: recargo iconos, barra, color y fondo");
        self.cfg_sig = sig;
        self.esconde = esconde(); self.anima = anima();
        self.icons = Icons::new();
        self.apps = load_apps(&mut self.icons);
        let pinned = load_pinned();
        if pinned != self.pinned { self.pinned = pinned; self.task_order.clear(); }
        (self.screen_off, self.sleep_after) = power_cfg();
        self.wallpaper = None;
        self.dirty = true;
    }

    /// De día a noche o al revés: se vuelve a dibujar todo
    pub fn cambia_tema(&mut self) { self.wallpaper = None; self.sombras.clear(); self.dirty = true; }
    pub fn pon_tema(&mut self) {
        let t = if crate::paleta::oscuro() { crate::paleta::Tema::Claro } else { crate::paleta::Tema::Oscuro };
        set_config("theme", Some(t.nombre())); crate::paleta::mira(); self.cambia_tema();
    }

    pub fn new() -> Self {
        migrate_terminal();
        let pinned = load_pinned();
        let tablet_forced = std::env::var("BUZZ_SHELL_TABLET").ok().or_else(|| config("tableta")).map(|v| v.trim() == "1");
        let mut icons = Icons::new();
        let apps = load_apps(&mut icons);
        let mut s = Shell { clips: crate::clip::Clips::load(), task_order: vec![], task_drag: None, edge_cursor: None, just_unlocked: true, drives_x: 0, vol_drag: false, vol_bar: (0.0, 1.0), fonts: Fonts::new(), icons, apps, pinned, launcher: false, query: String::new(), calendar: false, cal_offset: 0,
            power_anchor: None, ctx: None, scroll: 0, elegido: 0, esconde: esconde(), asomado: false, tapado: false, anima: anima(), desde: None, sombras: HashMap::new(), piezas: HashMap::new(), con_fundido: false, panel_r: Default::default(), pills_x: 0, claro: true, borroso: None, night: config("luz-nocturna").is_some(), snip: None, rec: None, pops: vec![], note_scroll: 0, full: false, remote: false, tablet_forced,
            hover: None, dirty: true, minimized: vec![], size: (0, 0), layers: vec![], pintado: None, wallpaper: None, night_layer: None, hits: vec![], windows: vec![],
            rects: vec![], placed: vec![], win_icons: HashMap::new(), recent: vec![], tray: String::new(), clock: Default::default(), sig: String::new(), cursors: HashMap::new(), apps_sig: apps_sig(), apps_seen: false, trash_full: false, desk: Default::default(), news: vec![], cfg_sig: config_sig(), cfg_checked: Instant::now(), greeter: None,
            screen_off: power_cfg().0, sleep_after: power_cfg().1, blank: false };
        s.make_cursors();
        s
    }

    /// Luz nocturna: se recuerda al reiniciar
    pub fn set_night(&mut self, on: bool) { if on != self.night { self.night = on; self.dirty = true; set_config("luz-nocturna", on.then_some("1")); } }
    pub fn set_tablet(&mut self, on: bool) { self.tablet_forced = Some(on); set_config("tableta", Some(if on { "1" } else { "0" })); }
    /// Modo tableta: ventanas a pantalla completa y sin decoración
    pub fn tablet(&self) -> bool { self.tablet_forced.unwrap_or(self.size.0 > 0 && self.size.0 < 1000) }

    /// Zona útil para ventanas: entre las pastillas y el muelle
    pub fn work_area(&self) -> Rectangle<i32, Logical> {
        if self.tablet() { return Rectangle::new((0, BAR_H).into(), (self.size.0, (self.size.1 - BAR_H - TB_H).max(100)).into()); }
        let abajo = if self.esconde { LADO } else { TB_H };
        Rectangle::new((LADO, BAR_H).into(), ((self.size.0 - 2 * LADO).max(100), (self.size.1 - BAR_H - abajo).max(100)).into())
    }
    /// ¿Está escondido el muelle? Solo si se ha pedido, hay una ventana en su sitio y el ratón no está abajo
    pub fn dock_hidden(&self) -> bool { self.esconde && self.tapado && !self.asomado && !self.any_popup() && self.task_drag.is_none() }
    /// El ratón se acerca al borde de abajo: asoma
    pub fn asoma(&mut self, p: Point<i32, Logical>) {
        if !self.esconde { return; }
        let v = if self.asomado { p.y > self.size.1 - TB_H - 10 } else { p.y >= self.size.1 - 2 && (0..self.size.0).contains(&p.x) };
        if v != self.asomado { self.asomado = v; self.dirty = true; }
    }
    /// ¿Es el muelle? (solo lo hay en la pantalla principal)
    pub fn on_bar(&self, p: Point<i32, Logical>) -> bool { !self.dock_hidden() && self.dock_rect().contains(p) }
    pub fn size_hint(&mut self, s: (i32, i32)) { if s != self.size { self.size = s; self.wallpaper = None; } }
    pub fn any_popup(&self) -> bool { self.launcher || self.calendar || self.ctx.is_some() || self.clips.open }
    pub fn close_popups(&mut self) {
        self.launcher = false; self.calendar = false; self.ctx = None; self.clips.open = false;
        self.scroll = 0; self.elegido = 0; self.query.clear(); self.dirty = true;
    }
    /// Abre o cierra el buscador
    pub fn toggle_start(&mut self) {
        let open = !self.launcher;
        self.close_popups();
        if open { self.launcher = true; self.recent = recent_files(); if self.greeter.is_none() { self.news = new_apps(&self.apps); } }
    }

    pub fn hit(&self, p: Point<f64, Logical>) -> Option<Action> {
        if self.bar_hidden() && self.pops.is_empty() { return None; }
        let p = p.to_i32_round::<i32>();
        self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, a)| a.clone())
    }
    /// Con una ventana en pantalla completa el muelle no se ve, salvo que se abra un menú (tecla Windows)
    pub fn bar_hidden(&self) -> bool { self.full && !self.any_popup() }
    /// ¿El punto está sobre la interfaz del shell (y no sobre una ventana)?
    pub fn covers(&self, p: Point<f64, Logical>) -> bool {
        if self.greeter.is_some() { return true; }
        if self.bar_hidden() { return self.hit(p).is_some(); }
        let pi = p.to_i32_round::<i32>();
        self.on_bar(pi) || self.hit(p).is_some()
            || (self.launcher && self.start_rect().contains(pi))
            || (self.calendar && self.panel_r.contains(pi))
            || (self.clips.open && self.clip_rect().contains(pi))
            || self.ctx.is_some() && self.ctx_rect().contains(pi)
    }
    // ------------------------------------------------------------ menús contextuales
    const CTX_ROW: i32 = 38;
    const CTX_SEP: i32 = 9;
    pub fn ctx_rect(&self) -> Rectangle<i32, Logical> {
        let Some((x, y, items)) = &self.ctx else { return Rectangle::default() };
        let w = 250.max(items.iter().map(|i| i.label.chars().count() as i32 * 8 + 76).max().unwrap_or(0)).min(420);
        let h = 12 + items.iter().map(|i| Self::CTX_ROW + if i.sep { Self::CTX_SEP } else { 0 }).sum::<i32>();
        // dentro de la pantalla donde se abrió
        let s = self.rects.iter().find(|r| r.contains((*x, *y))).copied().unwrap_or(Rectangle::from_size(self.size.into()));
        let nx = if x + w > s.loc.x + s.size.w - 4 { (x - w).max(s.loc.x + 4) } else { *x };
        let ny = if y + h > s.loc.y + s.size.h - 4 { (y - h).max(s.loc.y + 4) } else { *y };
        Rectangle::new((nx, ny).into(), (w, h).into())
    }
    /// Win+P
    pub fn project_menu(&self) -> Vec<CtxItem> {
        let p = |s: &str| Action::Project(s.into());
        vec![item("Solo pantalla principal", "computer", p("first")), item("Duplicado", "copy", p("mirror")),
            item("Ampliar", "desktop", p("extend")), item("Solo segunda pantalla", "desktop", p("second")),
            sep(item("Ajustes de pantalla", "desktop", Action::Run("buzz-settings --page display".into())))]
    }
    /// Abre un menú contextual en (x, y)
    pub fn open_ctx(&mut self, x: i32, y: i32, items: Vec<CtxItem>) {
        // el buscador sigue abierto detrás si el clic fue dentro de él
        let keep_start = self.launcher && self.start_rect().contains((x, y));
        self.close_popups();
        if keep_start { self.launcher = true; }
        if !items.is_empty() { self.ctx = Some((x, y, items)); }
        self.dirty = true;
    }
    /// Clic derecho en el escritorio
    pub fn trash_menu(&self) -> Vec<CtxItem> {
        let mut v = vec![item("Abrir", "run", Action::Trash)];
        if self.trash_full { v.push(sep(item("Vaciar la Papelera", "delete", Action::Run("buzz-files --empty-trash".into())))); }
        v
    }
    pub fn desktop_menu(&self) -> Vec<CtxItem> {
        vec![
            item("Volver a cargar", "refresh", Action::Refresh),
            (item("Abrir una terminal", "terminal", Action::Terminal)),
            item("Abrir Archivos", "folder", Action::Run("buzz-files".into())),
            item("Ordenar iconos", "sort", Action::DeskSort),
            sep(item(if self.night { "Apagar la luz nocturna" } else { "Encender la luz nocturna" }, "eye", Action::Night)),
            item(if self.tablet() { "Salir del modo tableta" } else { "Modo tableta" }, "touch", Action::Tablet),
            sep(item("Ajustes de pantalla", "desktop", Action::Run("buzz-settings --page system".into()))),
            item("Cambiar el fondo y el tema", "palette", Action::Run("buzz-settings --page appearance".into())),
        ]
    }
    /// Clic derecho en una zona vacía de la muelle
    /// Icono de expulsar: un renglón por cada disco o móvil abierto
    pub fn drives_menu(&self) -> Vec<CtxItem> {
        let v = crate::tray::get();
        let mut m: Vec<CtxItem> = v.iter().map(|d| item(format!("Expulsar {}", d.name), "eject", Action::Eject(d.id.clone()))).collect();
        if let Some(l) = m.pop() { m.push(sep(l)); }
        m.extend(v.iter().filter_map(|d| Some(item(format!("Abrir {}", d.name), "folder", Action::OpenFile(d.at.as_ref()?.display().to_string())))));
        m
    }
    pub fn taskbar_menu(&self) -> Vec<CtxItem> {
        vec![
            item("Monitor del sistema", "gauge", Action::Run("buzz-monitor".into())),
            sep(item("Ajustes del muelle", "settings", Action::Run("buzz-settings --page taskbar".into()))),
        ]
    }
    fn pin_items(&self, a: usize) -> [CtxItem; 2] {
        let id = self.apps[a].id.clone();
        [if self.start_pins().contains(&a) { item("Quitar del principio", "pin", Action::StartUnpin(id.clone())) }
            else { item("Poner al principio", "pin", Action::StartPin(id.clone())) },
         if self.pinned.contains(&id) { item("Quitar del muelle", "pin", Action::Unpin(id)) }
            else { item("Fijar en el muelle", "pin", Action::Pin(id)) }]
    }
    /// Tareas que ofrece la propia app
    fn act_items(&self, a: usize) -> Vec<CtxItem> { self.apps[a].acts.iter().map(|(n, e)| item(n.clone(), "plus", Action::Run(e.clone()))).collect() }
    /// Las apps de BuzzOS vienen con el sistema: no se ofrecen para desinstalar
    fn uninstall(&self, a: usize) -> Option<CtxItem> {
        let x = &self.apps[a];
        (!x.id.starts_with("buzz") && x.file.starts_with("/usr/share/")).then(|| sep(item("Desinstalar…", "delete", Action::Run(format!("buzz-store --owner {}", sh_quote(&x.file))))))
    }
    /// Clic derecho en un botón de la muelle
    pub fn task_menu(&self, app: Option<usize>, win: Option<usize>) -> Vec<CtxItem> {
        let mut v = vec![];
        if let Some(a) = app {
            v.extend(self.act_items(a));
            let open = item(if win.is_some() { format!("Abrir otra ventana de {}", self.apps[a].name) } else { self.apps[a].name.clone() }, "plus", Action::Launch(a));
            v.push(if v.is_empty() { open } else { sep(open) });
            let [s, b] = self.pin_items(a);
            v.push(sep(b)); v.push(s);
        }
        if let Some(w) = win.and_then(|i| self.windows.get(i)) {
            let i = win.unwrap();
            let max = crate::state::Buzz::is_maximized(&w.window);
            v.push(sep(if w.minimized { item("Mostrar", "win-restore", Action::Window(i)) } else { item("Guardar en el muelle", "win-min", Action::WinMin(i)) }));
            v.push(item(if max { "Restaurar" } else { "Ampliar" }, "win-restore", Action::WinMax(i)));
            v.push(sep(item("Cerrar ventana", "close", Action::WinClose(i))));
            let n = app.map_or(0, |a| self.windows.iter().filter(|w| self.app_for(w) == Some(a)).count());
            if let (Some(a), 2..) = (app, n) { v.push(item(format!("Cerrar las {n} ventanas"), "close", Action::CloseAll(a))); }
        }
        v
    }
    /// Clic derecho en una app del buscador
    pub fn start_menu_for(&self, a: usize) -> Vec<CtxItem> {
        let mut v = vec![item("Abrir", "run", Action::Launch(a))];
        v.extend(self.act_items(a));
        let [s, b] = self.pin_items(a);
        v.push(sep(s)); v.push(b);
        // ordenar las que van al principio
        let pins = self.start_pins();
        if let (Some(k), true) = (pins.iter().position(|p| *p == a), self.query.is_empty()) {
            let id = self.apps[a].id.clone();
            let mut m = vec![];
            if k > 0 { m.push(item("Mover al principio", "up", Action::StartMove(id.clone(), 0))); m.push(item("Mover a la izquierda", "back", Action::StartMove(id.clone(), -1))); }
            if k + 1 < pins.len() { m.push(item("Mover a la derecha", "forward", Action::StartMove(id, 1))); }
            if !m.is_empty() { m[0].sep = true; }
            v.extend(m);
        }
        v.extend(self.uninstall(a));
        v
    }
    /// Clic derecho en un archivo de «Recomendado»
    pub fn recent_menu(&self, p: &str) -> Vec<CtxItem> {
        let dir = std::path::Path::new(p).parent().map(|d| d.display().to_string()).unwrap_or_default();
        vec![item("Abrir", "run", Action::OpenFile(p.into())), item("Abrir la carpeta que lo contiene", "folder", Action::OpenFile(dir))]
    }
    /// Botón de apagar del buscador
    pub fn power_menu(&self) -> Vec<CtxItem> {
        vec![item("Bloquear", "lock", Action::Lock), item("Suspender", "moon", Action::Run("bpower suspend".into())), item("Cerrar la sesión", "forward", Action::Logout),
            sep(item("Reiniciar", "restart", Action::Reboot)), item("Apagar", "power", Action::Poweroff)]
    }
    pub fn start_move(&mut self, id: &str, d: i32) {
        let mut ids: Vec<String> = self.start_pins().iter().map(|&i| self.apps[i].id.clone()).collect();
        let Some(k) = ids.iter().position(|x| x == id) else { return };
        let x = ids.remove(k);
        ids.insert(if d == 0 { 0 } else { (k as i32 + d).clamp(0, ids.len() as i32) as usize }, x);
        save_lines("start", &ids);
    }
    /// Clic derecho en la barra de título de una ventana
    pub fn window_menu(&self, i: usize, maximized: bool) -> Vec<CtxItem> {
        vec![
            item(if maximized { "Restaurar" } else { "Ampliar" }, "win-restore", Action::WinMax(i)),
            item("Guardar en el muelle", "win-min", Action::WinMin(i)),
            sep(item("Cerrar", "close", Action::WinClose(i))),
        ]
    }
    /// Fijar en el muelle o quitar (se guarda en ~/.config/buzz-shell/dock, como hace Ajustes)
    pub fn set_pinned(&mut self, id: &str, on: bool) {
        self.pinned.retain(|p| p != id);
        if on { self.pinned.push(id.to_string()); }
        save_lines("dock", &self.pinned);
    }
    pub fn set_start_pinned(&mut self, id: &str, on: bool) {
        let mut ids: Vec<String> = self.start_pins().iter().map(|&i| self.apps[i].id.clone()).collect();
        ids.retain(|p| p != id);
        if on { ids.push(id.to_string()); }
        save_lines("start", &ids);
    }
    pub fn filtered(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let mut v: Vec<usize> = (0..self.apps.len()).filter(|&i| q.is_empty() || self.apps[i].name.to_lowercase().contains(&q)
            || self.apps[i].id.contains(&q) || self.apps[i].comment.to_lowercase().contains(&q)).collect();
        // primero las que empiezan por la búsqueda
        v.sort_by_key(|&i| !self.apps[i].name.to_lowercase().starts_with(&q));
        v
    }

    /// Apps que el usuario ha puesto al principio (archivo «start»)
    fn start_pins(&self) -> Vec<usize> { lines_of("start").unwrap_or_default().iter().filter_map(|id| self.apps.iter().position(|a| &a.id == id)).collect() }

    pub fn app_for_ids(&self, app_id: &str, title: &str) -> Option<usize> {
        // la ventana de una sesión remota es de «Conexión a Escritorio remoto»
        let app_id = if app_id == "buzz-rdp-session" { "buzz-rdp" } else { app_id };
        // el programa de verdad de GParted se llama de otra forma que su .desktop
        let app_id = if app_id.eq_ignore_ascii_case("gpartedbin") { "gparted" } else { app_id };
        let id = app_id.to_lowercase();
        let t = title.to_lowercase();
        let exe = |a: &App| a.exec.split_whitespace().next().unwrap_or("").rsplit('/').next().unwrap_or("").to_lowercase();
        // primero el .desktop con ese id exacto (foot → foot.desktop, no bedit.desktop que también ejecuta foot)
        let by_id = |a: &App| a.id.to_lowercase() == id || id.ends_with(&format!(".{}", a.id.to_lowercase()));
        if id.is_empty() { return self.apps.iter().position(|a| !t.is_empty() && t == a.name.to_lowercase()); }
        self.apps.iter().position(by_id)
            .or_else(|| self.apps.iter().position(|a| exe(a) == id))
            // Wine se presenta con el nombre del .exe; un «Desinstalar» que use el mismo no cuenta
            .or_else(|| id.ends_with(".exe").then(|| self.apps.iter().position(|a| a.id.starts_with("win:") && crate::winapps::exe_of(&a.exec) == id)).flatten())
            .or_else(|| self.apps.iter().position(|a| !t.is_empty() && t == a.name.to_lowercase()))
    }
    pub fn app_for(&self, w: &WinInfo) -> Option<usize> { self.app_for_ids(&w.app_id, &w.title) }
    /// Icono pequeño para la barra de título
    pub fn title_icon(&self, app_id: &str, title: &str) -> Option<Pixmap> {
        self.app_for_ids(app_id, title).and_then(|i| self.apps[i].icon.clone()).or_else(|| self.win_icons.get(app_id).cloned())
    }

    /// Vuelve a dibujar las capas si cambió algo (ventanas, hora, estado)
    pub fn update(&mut self, wins: Vec<WinInfo>, size: (i32, i32)) {
        self.check_config();
        let abierto = self.any_popup();
        if !abierto { self.desde = None; } else if self.desde.is_none() { self.desde = Some(Instant::now()); }
        if self.greeter.is_none() { self.draw_desk(); }
        let now = chrono::Local::now();
        let clock = (now.format("%H:%M").to_string(), { use chrono::Datelike; format!("{} {}", &DIAS[now.weekday().num_days_from_sunday() as usize].chars().take(3).collect::<String>(), now.day()) });
        if let Some(g) = self.greeter.as_mut() { if g.poll() { self.dirty = true; } }
        if let Some(g) = self.greeter.take_if(|g| g.done) { if let Some(a) = g.ask { a.launch(g.sent); } self.just_unlocked = true; self.dirty = true; }
        let hold = match &self.hover { Some(Action::NoteAct(id, _) | Action::NoteClose(id)) => Some(*id), _ => None };
        crate::notify::tick(hold);
        // a pantalla completa (vídeos, juegos) solo saltan los urgentes; con el centro abierto, ninguno
        let (quiet, open) = (self.bar_hidden(), self.calendar);
        self.pops = crate::notify::all().into_iter().filter(|n| n.until.is_some() && !open && (!quiet || n.urgent)).collect();
        if self.pops.len() > 3 { self.pops.drain(..self.pops.len() - 3); }
        let gsig = self.greeter.as_ref().map(|g| format!("{}|{}|{}|{:?}|{}|{}|{}", g.sel, g.pw.len(), g.unlocked, g.error, g.busy, g.power,
            if g.busy { (std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis()).unwrap_or(0) / 120) as u64 } else { 0 })).unwrap_or_default();
        let sig = gsig + &format!("{:?}|{:?}|{}|{}|{}|{:?}|{}|{}|{}|{:?}|{:?}|{}|{}", size, clock, self.launcher, self.calendar, self.cal_offset,
            (self.dock_hidden(), self.ctx.as_ref().map(|c| (c.0, c.1, c.2.len()))), self.elegido, self.scroll, self.night, (), self.tablet_forced, self.query, self.recent.len())
            + &format!("{}{:?}{:?}", self.blank, crate::tray::get(), self.rec.map(|t| t.elapsed().as_secs())) + &self.snip_sig() + &self.clips.sig() + &format!("{}/{}/{}/{}", crate::notify::generation(), crate::notify::unread(), self.note_scroll, self.full)
            + &wins.iter().map(|w| format!("{}/{}/{}/{}", w.title, w.app_id, w.focused, w.minimized)).collect::<String>();
        if !self.dirty && sig == self.sig && self.hover == self.pintado && self.wallpaper.is_some() { return; }
        // sin monitor (o mientras se cambia) no hay dónde dibujar
        if size.0 < 320 || size.1 < 200 { return; }
        if size != self.size || self.wallpaper.is_none() {
            self.size = size;
            let wp = wallpaper(size.0 as u32, size.1 as u32, &wallpaper_style());
            // donde van los iconos del escritorio
            self.claro = es_claro(&wp, 30, 20, 420, 160);
            crate::draw::olvida_vidrios(); let b = borroso(&wp); self.borroso = Some({ let t = to_buffer(&b); (b, t) });
            self.wallpaper = Some(Layer { buf: MemoryRenderBuffer::from_slice(wp.data(), Fourcc::Abgr8888, (wp.width() as i32, wp.height() as i32), 1, Transform::Normal, Some(vec![Rectangle::from_size((wp.width() as i32, wp.height() as i32).into())])), x: 0, y: 0, anim: false });
            let mut n = Pixmap::new(size.0.max(1) as u32, size.1.max(1) as u32).unwrap();
            n.fill(rgba(0xff8a2a, 0.17));
            self.night_layer = Some(Layer { buf: to_buffer(&n), x: 0, y: 0, anim: false });
        }
        tracing::trace!("reconstruyo capas");
        let t0 = Instant::now();
        // algo ha cambiado sin decir qué: se dibuja todo otra vez. Si solo se ha movido el ratón, lo que tenga debajo
        if self.dirty { self.piezas.clear(); }
        self.sig = sig; self.clock = clock; self.dirty = false; self.pintado = self.hover.clone();
        self.windows = wins;
        self.layers.clear(); self.hits.clear();
        if self.blank {
            let mut b = Pixmap::new(size.0.max(1) as u32, size.1.max(1) as u32).unwrap();
            b.fill(tiny_skia::Color::BLACK);
            self.push(&b, 0, 0);
            return;
        }
        if self.greeter.as_ref().is_some_and(|g| g.ask.is_some()) { self.draw_admin(); return; }
        if self.greeter.is_some() { self.draw_greeter(); return; }
        if self.snip.is_some() { self.draw_snip(); return; }
        // de delante hacia atrás (las zonas de clic también)
        let todo = self.sig.clone();
        if !self.pops.is_empty() { self.pieza("avisos", &todo, true, Self::draw_pops); }
        if self.bar_hidden() { return; }
        if self.ctx.is_some() { self.pieza("menu", &todo, true, Self::draw_ctx); }
        if self.clips.open { self.pieza("portapapeles", &todo, true, Self::draw_clips); }
        if self.launcher { self.pieza("buscador", &todo, true, Self::draw_start); }
        if self.calendar { self.pieza("panel", &todo, true, Self::draw_panel); }
        let k = format!("{:?}{:?}{}{}{:?}{:?}{}{}", size, self.clock, self.calendar, self.any_popup(), crate::tray::get(), self.rec.map(|t| t.elapsed().as_secs()), crate::notify::unread(), crate::notify::dnd());
        self.pieza("pastilla", &k, false, Self::draw_pills);
        if !self.dock_hidden() {
            let k = format!("{:?}{}{}{}", size, self.launcher, self.any_popup(), self.windows.iter().map(|w| format!("{}/{}/{}/{}\n", w.title, w.app_id, w.focused, w.minimized)).collect::<String>());
            self.pieza("muelle", &k, false, Self::draw_dock);
        }
        tracing::debug!("interfaz: {:.1} ms", t0.elapsed().as_secs_f32() * 1e3);
    }

    /// Una parte de la interfaz. Si nada de lo suyo ha cambiado (`clave`, y lo que el ratón tenga debajo si es de ella), sirve la de antes
    fn pieza(&mut self, nombre: &'static str, clave: &str, fundido: bool, dibuja: fn(&mut Self)) {
        let suyo = |z: &[(Rectangle<i32, Logical>, Action)], h: &Option<Action>| h.clone().filter(|h| z.iter().any(|(_, a)| a == h));
        if let Some(p) = self.piezas.get(nombre) {
            if p.clave == clave && p.raton == suyo(&p.zonas, &self.hover) { self.layers.extend(p.capas.iter().cloned()); self.hits.extend(p.zonas.iter().cloned()); return; }
        }
        let (capas, zonas) = (std::mem::take(&mut self.layers), std::mem::take(&mut self.hits)); self.con_fundido = fundido;
        dibuja(self);
        self.con_fundido = false; let (c, z) = (std::mem::replace(&mut self.layers, capas), std::mem::replace(&mut self.hits, zonas));
        self.layers.extend(c.iter().cloned()); self.hits.extend(z.iter().cloned());
        let raton = suyo(&z, &self.hover); self.piezas.insert(nombre, Pieza { clave: clave.into(), raton, capas: c, zonas: z });
    }

    pub(crate) fn push(&mut self, pm: &Pixmap, x: i32, y: i32) { self.layers.push(Layer { buf: to_buffer(pm), x, y, anim: false }); }
    pub(crate) fn hit_at(&mut self, x: i32, y: i32, w: i32, h: i32, a: Action) { self.hits.push((Rectangle::new((x, y).into(), (w, h).into()), a)); }
    pub(crate) fn hov(&self, a: &Action) -> bool { self.hover.as_ref() == Some(a) }

    /// Elementos de la barra: (acción, nombre, índice de app, hay ventanas, alguna enfocada, clave para ordenarlos)
    fn task_items(&self) -> Vec<(Action, String, Option<usize>, bool, bool, String)> {
        let mut items = vec![];
        let mut used = vec![false; self.windows.len()];
        for p in &self.pinned {
            let Some(ai) = self.apps.iter().position(|a| &a.id == p) else { continue };
            let ws: Vec<usize> = (0..self.windows.len()).filter(|&i| self.app_for(&self.windows[i]) == Some(ai)).collect();
            for &i in &ws { used[i] = true; }
            let act = ws.first().map(|&i| Action::Window(i)).unwrap_or(Action::Launch(ai));
            items.push((act, self.apps[ai].name.clone(), Some(ai), !ws.is_empty(), ws.iter().any(|&i| self.windows[i].focused), p.clone()));
        }
        for (i, w) in self.windows.iter().enumerate() {
            if used[i] { continue; }
            let ai = self.app_for(w);
            if let Some(a) = ai { if items.iter().any(|it| it.2 == Some(a)) { continue; } }
            items.push((Action::Window(i), if w.title.is_empty() { w.app_id.clone() } else { w.title.clone() }, ai, true, w.focused, ai.map(|a| self.apps[a].id.clone()).unwrap_or_else(|| w.app_id.clone())));
        }
        // el orden elegido arrastrando; lo que no estaba va detrás
        items.sort_by_key(|it| self.task_order.iter().position(|k| *k == it.5).unwrap_or(usize::MAX));
        items
    }

    /// Pulsar un icono de la barra: la acción espera a soltar, por si se arrastra. Devuelve si era un icono de app
    pub fn task_press(&mut self, a: &Action, x: i32) -> bool {
        if !matches!(a, Action::Launch(_) | Action::Window(_)) { return false; }
        let Some(key) = self.task_items().into_iter().find(|it| it.0 == *a).map(|it| it.5) else { return false };
        self.task_drag = Some(TaskDrag { key, act: a.clone(), start: x, x, moved: false });
        true
    }

    pub fn task_motion(&mut self, x: i32) {
        let items = self.task_items(); let m = self.muelle(items.len());
        let Some(d) = self.task_drag.as_mut() else { return };
        d.x = x;
        if !d.moved && (x - d.start).abs() < 8 { return; }
        d.moved = true;
        self.dirty = true;
        let to = ((x - m.x0).max(0) / m.celda).min(items.len() as i32 - 1) as usize;
        let mut order: Vec<String> = items.into_iter().map(|it| it.5).collect();
        if let Some(from) = order.iter().position(|k| *k == d.key) { let k = order.remove(from); order.insert(to, k); }
        self.task_order = order;
    }

    /// Soltar: guarda el orden nuevo, o devuelve la acción si solo era un clic
    pub fn task_release(&mut self) -> Option<Action> {
        let d = self.task_drag.take()?;
        self.dirty = true;
        if !d.moved { return Some(d.act); }
        let mut p: Vec<String> = self.task_order.iter().filter(|k| self.pinned.contains(k)).cloned().collect();
        // las ancladas que ya no están instaladas no se ven, pero no se pierden
        p.extend(self.pinned.iter().filter(|k| !self.task_order.contains(k)).cloned());
        if p != self.pinned { self.pinned = p; save_lines("dock", &self.pinned); }
        None
    }

    /// Win+1…9: lo mismo que pulsar ese icono
    pub fn task_action(&self, n: usize) -> Option<Action> { self.task_items().into_iter().nth(n).map(|it| it.0) }

    pub fn vol_to(&self, x: f64) {
        let (x0, w) = self.vol_bar;
        crate::volume::send(crate::volume::Cmd::Set((((x as f32 - x0) / w).clamp(0.0, 1.0) * 100.0).round() as u8));
    }

    /// Aplicación instalada que corresponde al nombre con que se presenta en un aviso
    pub fn app_named(&self, n: &str) -> Option<usize> {
        let l = n.trim_end_matches(".desktop").to_lowercase();
        self.apps.iter().position(|a| a.id.to_lowercase() == l).or_else(|| self.apps.iter().position(|a| a.name.to_lowercase() == l))
            .or_else(|| self.apps.iter().position(|a| l.len() > 3 && a.id.to_lowercase().starts_with(&l)))
    }

    fn wrap(&mut self, t: &str, px: f32, bold: bool, w: f32, max: usize) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for par in t.lines().filter(|l| !l.trim().is_empty()) {
            let mut cur = String::new();
            for word in par.split_whitespace() {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if !cur.is_empty() && self.fonts.width(&cand, px, bold) > w { out.push(std::mem::replace(&mut cur, word.to_string())); if out.len() > max { break; } } else { cur = cand; }
            }
            if !cur.is_empty() { out.push(cur); }
            if out.len() > max { break; }
        }
        if out.len() > max { out.truncate(max); if let Some(l) = out.last_mut() { l.push('…'); } }
        out.iter().map(|l| self.fonts.ellipsize(l, px, bold, w)).collect()
    }

    fn make_cursors(&mut self) {
        // flecha blanca con borde negro
        let mut pm = Pixmap::new(24, 24).unwrap();
        let mut pb = tiny_skia::PathBuilder::new();
        for (i, (x, y)) in [(1.5, 1.5), (1.5, 18.5), (5.8, 14.6), (8.7, 21.0), (11.6, 19.7), (8.9, 13.4), (14.6, 13.4)].iter().enumerate() {
            if i == 0 { pb.move_to(*x, *y) } else { pb.line_to(*x, *y) }
        }
        pb.close();
        let p = pb.finish().unwrap();
        pm.fill_path(&p, &paint(rgb(0xffffff)), tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
        pm.stroke_path(&p, &paint(rgb(0x000000)), &tiny_skia::Stroke { width: 1.2, line_join: tiny_skia::LineJoin::Round, ..Default::default() }, tiny_skia::Transform::identity(), None);
        self.cursors.insert("default", (para_cursor(&pm), (2, 2)));
        // barra de texto
        let mut pm = Pixmap::new(12, 22).unwrap();
        for (x, y, w, h) in [(2.0, 1.0, 8.0, 3.0), (4.5, 1.0, 3.0, 20.0), (2.0, 18.0, 8.0, 3.0)] { rect(&mut pm, x, y, w, h, rgb(0x000000)); }
        for (x, y, w, h) in [(3.0, 2.0, 6.0, 1.0), (5.5, 2.0, 1.0, 18.0), (3.0, 19.0, 6.0, 1.0)] { rect(&mut pm, x, y, w, h, rgb(0xffffff)); }
        self.cursors.insert("text", (para_cursor(&pm), (6, 11)));
        // flechas dobles para cambiar el tamaño: una forma girada en cuatro direcciones
        for (name, deg) in [("ew", 0.0), ("ns", 90.0), ("nwse", 45.0), ("nesw", 135.0)] {
            let mut pm = Pixmap::new(26, 26).unwrap();
            let mut pb = tiny_skia::PathBuilder::new();
            for (i, (x, y)) in [(-10.0, 0.0), (-5.0, -5.0), (-5.0, -1.2), (5.0, -1.2), (5.0, -5.0), (10.0, 0.0), (5.0, 5.0), (5.0, 1.2), (-5.0, 1.2), (-5.0, 5.0)].iter().enumerate() {
                if i == 0 { pb.move_to(*x, *y) } else { pb.line_to(*x, *y) }
            }
            pb.close();
            let t = tiny_skia::Transform::from_rotate(deg).post_translate(13.0, 13.0);
            let p = pb.finish().unwrap();
            pm.stroke_path(&p, &paint(rgb(0x000000)), &tiny_skia::Stroke { width: 2.2, line_join: tiny_skia::LineJoin::Round, ..Default::default() }, t, None);
            pm.fill_path(&p, &paint(rgb(0xffffff)), tiny_skia::FillRule::Winding, t, None);
            self.cursors.insert(name, (para_cursor(&pm), (13, 13)));
        }
        // mano para enlaces y botones: índice, tres dedos doblados, pulgar y palma (contorno negro, relleno blanco)
        let mut pm = Pixmap::new(22, 26).unwrap();
        let parts = [(7.0, 2.0, 4.0, 15.0, 2.0), (10.2, 8.5, 3.8, 9.0, 1.9), (13.2, 9.5, 3.6, 9.0, 1.8), (16.0, 11.0, 3.4, 9.0, 1.7), (7.0, 13.0, 12.4, 10.0, 4.0)];
        let mut tb = tiny_skia::PathBuilder::new();
        for (i, (x, y)) in [(2.6, 12.4), (5.0, 11.6), (9.0, 15.5), (11.0, 22.0), (8.6, 21.6)].iter().enumerate() { if i == 0 { tb.move_to(*x, *y) } else { tb.line_to(*x, *y) } }
        tb.close();
        let thumb = tb.finish().unwrap();
        for (grow, c) in [(1.2, 0x000000), (0.0, 0xffffff)] {
            for (x, y, w, h, r) in parts { round_rect(&mut pm, x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow, r + grow, rgb(c)); }
            pm.fill_path(&thumb, &paint(rgb(c)), tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
            pm.stroke_path(&thumb, &paint(rgb(c)), &tiny_skia::Stroke { width: 1.0 + 2.0 * grow, line_join: tiny_skia::LineJoin::Round, ..Default::default() }, tiny_skia::Transform::identity(), None);
        }
        for x in [11.4, 14.0, 16.5] { line(&mut pm, x, 11.5, x, 16.0, rgb(0x000000), 0.8); }
        self.cursors.insert("pointer", (para_cursor(&pm), (9, 2)));
    }
}

pub struct Status { pub user: String, pub host: String, pub uptime: String, pub mem: String, pub mem_frac: f32, pub net: Option<String>, pub battery: Option<u32>, pub os: String }

pub fn status() -> Status {
    let user = std::env::var("USER").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() { "usuario".into() } else { std::ffi::CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned() }
    });
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string();
    let up = std::fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    let uptime = if up >= 3600 { format!("hace {} h {} min", up / 3600, up % 3600 / 60) } else { format!("hace {} min", up / 60) };
    let mi = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let get = |k: &str| mi.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0);
    let (tot, avail) = (get("MemTotal:"), get("MemAvailable:"));
    let mem = format!("{:.1} / {:.1} GiB", (tot - avail) as f64 / 1048576.0, tot as f64 / 1048576.0);
    let battery = std::fs::read_dir("/sys/class/power_supply").ok().and_then(|rd| rd.flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("BAT"))
        .and_then(|e| std::fs::read_to_string(e.path().join("capacity")).ok()?.trim().parse().ok()));
    let os = std::fs::read_to_string("/etc/os-release").ok().and_then(|s| s.lines().find(|l| l.starts_with("PRETTY_NAME="))
        .map(|l| l[12..].trim_matches('"').to_string())).unwrap_or_else(|| "BuzzOS".into());
    let mem_frac = if tot > 0 { (tot - avail) as f32 / tot as f32 } else { 0.0 };
    Status { user, host, uptime, mem, mem_frac, net: net_info(), battery, os }
}

/// Primera interfaz con IPv4 que no sea loopback
fn net_info() -> Option<String> {
    unsafe {
        let mut ifa: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifa) != 0 { return None; }
        let mut cur = ifa;
        let mut res = None;
        while !cur.is_null() {
            let a = &*cur;
            if !a.ifa_addr.is_null() && (*a.ifa_addr).sa_family as i32 == libc::AF_INET && a.ifa_flags & libc::IFF_LOOPBACK as u32 == 0 {
                let sin = &*(a.ifa_addr as *const libc::sockaddr_in);
                let ip = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                let name = std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy();
                res = Some(format!("{name} · {ip}"));
                break;
            }
            cur = a.ifa_next;
        }
        libc::freeifaddrs(ifa);
        res
    }
}

