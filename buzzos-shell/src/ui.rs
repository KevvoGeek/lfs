//! Lo que se ve del escritorio, «cristal»: muelle abajo, una pastilla arriba a la derecha con el estado y la hora, el panel que abre
//! (ajustes rápidos, volumen y calendario, con los avisos debajo), buscador con todas las apps, menús, bloqueo y la barra de las ventanas ajenas
use super::*;
use crate::paleta::{self, p, Tono};
use tiny_skia::{PixmapPaint, Transform as T2};

const ALTO: f32 = 78.0;
const PASTILLA: f32 = 44.0;
/// Lo que se separa de los bordes de la pantalla
const BORDE: i32 = 14;
/// Botones de la barra de las ventanas ajenas
const BOTON: f32 = 30.0;
const PASO: f32 = 36.0;

/// Dónde cae cada cosa del muelle
pub struct Muelle { pub r: Rectangle<i32, Logical>, pub x0: i32, pub celda: i32, busca: f32 }

/// Un resultado del buscador
pub struct Res { pub act: Action, pub nombre: String, pub sub: String, pub ic: Ic }
pub enum Ic { App(usize), Dibujo(&'static str, Tono) }

const AJUSTES: [(&str, &str, &str, &str); 15] = [("Red", "network", "ethernet", "internet cable wifi dns"), ("Bluetooth", "bluetooth", "bluetooth", "mandos auriculares"), ("Pantalla", "display", "desktop", "monitor resolucion resolución escala"),
    ("Aspecto", "appearance", "palette", "tema oscuro claro fondo letra"), ("Muelle", "taskbar", "taskbar", "barra anclar fijar"), ("Sonido", "sound", "volume", "volumen altavoz microfono micrófono"), ("Usuarios", "accounts", "person", "cuenta contraseña"),
    ("Fecha y hora", "time", "clock", "reloj zona horaria"), ("Teclado", "keyboard", "keyboard", "idioma distribucion distribución"), ("Energía", "power", "battery", "suspender apagar pantalla"), ("Almacenamiento", "storage", "storage", "disco espacio"),
    ("Escritorio remoto", "remote", "link", "rdp"), ("Apps instaladas", "apps", "apps", "desinstalar"), ("Actualizaciones", "update", "update", "actualizar"), ("Este equipo", "about", "info", "version versión sistema memoria")];

/// Dibujo y tono de un archivo
pub fn tipo(path: &str, dir: bool) -> (&'static str, Tono) {
    if dir { return ("carpeta", Tono::Gris); }
    match path.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default().as_str() {
        "png" | "jpg" | "jpeg" | "svg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "ico" | "heic" | "avif" | "qoi" => ("hoja-picture", Tono::Rosa),
        "mp3" | "ogg" | "flac" | "wav" | "opus" | "m4a" | "aac" | "aiff" => ("hoja-music", Tono::Lila),
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "m4v" | "mpg" | "flv" => ("hoja-video", Tono::Rosa),
        "pdf" => ("hoja-document", Tono::Rosa),
        "xls" | "xlsx" | "ods" | "csv" => ("hoja-document", Tono::Salvia), "doc" | "docx" | "odt" | "rtf" => ("hoja-document", Tono::Cielo),
        "exe" | "msi" | "bat" | "lnk" => ("hoja-apps", Tono::Lila),
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "tgz" | "txz" | "bpk" | "iso" => ("hoja-package", Tono::Gris),
        "rs" | "sh" | "py" | "toml" | "json" | "c" | "h" | "js" | "html" | "htm" => ("hoja-terminal", Tono::Gris),
        _ => ("hoja-document", Tono::Miel),
    }
}
fn mayus(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }
/// El velo que se echa sobre el cristal: `a` es lo que tapa de día
fn velo(a: f32) -> tiny_skia::Color { if paleta::oscuro() { rgba(p().fondo, (a + 0.22).min(0.94)) } else { rgba(p().fondo, a) } }
/// Una capa clara encima del cristal (casillas, buscadores)
fn capa(a: f32) -> tiny_skia::Color { if paleta::oscuro() { rgba(0xffffff, a * 0.15) } else { rgba(0xffffff, a) } }
/// Línea fina de separación
fn raya() -> tiny_skia::Color { rgba(p().tinta, 0.13) }
fn bajo_raton(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, hov: bool, on: bool) {
    if on { round_rect(pm, x, y, w, h, r, rgba(p().miel, 0.42)); } else if hov { round_rect(pm, x, y, w, h, r, rgba(p().tinta, 0.075)); }
}
/// Lo encendido: oro, con un degradado suave
fn oro(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32) { if paleta::oscuro() { round_grad(pm, x, y, w, h, r, 0xf0c070, 0xd9993f); } else { round_grad(pm, x, y, w, h, r, 0xfbe0a8, 0xeebe6c); } }
/// Por cable, por Wi-Fi o sin red, y el dibujo
fn red(st: &Status) -> (&'static str, &'static str) {
    match &st.net { None => ("Sin conexión", "wifi-off"), Some(n) if n.starts_with("wl") => ("Wi-Fi", "wifi-4"), Some(_) => ("Por cable", "ethernet") }
}
fn bluetooth() -> Option<bool> {
    let mut hay = None;
    for e in std::fs::read_dir("/sys/class/rfkill").ok()?.flatten() {
        let l = |n: &str| std::fs::read_to_string(e.path().join(n)).unwrap_or_default();
        if l("type").trim() == "bluetooth" { hay = Some(hay.unwrap_or(false) || l("state").trim() == "1"); }
    }
    hay
}

impl Shell {
    /// Tapa: la capa y, detrás, su sombra (se guarda: cada tamaño se calcula una vez)
    fn push_sombra(&mut self, pm: &Pixmap, x: i32, y: i32, r: f32) {
        let anim = self.con_fundido;
        self.layers.push(Layer { buf: to_buffer(pm), x, y, anim });
        let k = (pm.width(), pm.height(), r as u32);
        if self.sombras.len() > 40 { self.sombras.clear(); }
        let buf = self.sombras.entry(k).or_insert_with(|| to_buffer(&sombra(k.0, k.1, r))).clone();
        self.layers.push(Layer { buf, x: x - SOMBRA, y: y - SOMBRA, anim });
    }
    /// Un panel flotante vacío
    pub(crate) fn panel(&mut self, r: Rectangle<i32, Logical>) -> Pixmap {
        let mut pm = Pixmap::new(r.size.w.max(1) as u32, r.size.h.max(1) as u32).unwrap();
        let g = self.cristal(r.loc.x, r.loc.y, r.size.w as f32, r.size.h as f32, 18.0, 0.80);
        pm.draw_pixmap(0, 0, g.as_ref(), &PixmapPaint::default(), T2::identity(), None);
        pm
    }
    /// Un trozo de cristal en su sitio de la pantalla
    fn cristal(&self, x: i32, y: i32, w: f32, h: f32, r: f32, a: f32) -> Pixmap { vidrio(self.borroso.as_ref().map(|b| &b.0), x as f32, y as f32, w, h, r, velo(a)) }
    pub(crate) fn push_panel(&mut self, pm: &Pixmap, x: i32, y: i32, r: f32) { self.push_sombra(pm, x, y, r); }

    /// Icono de una app: las de BuzzOS, su dibujo; las demás, el suyo dentro del mismo cuadro
    pub(crate) fn icon(&mut self, pm: &mut Pixmap, app: Option<usize>, name: &str, x: f32, y: f32, size: f32) {
        let id = app.map(|a| self.apps[a].id.clone()).unwrap_or_else(|| name.to_lowercase());
        if let Some((g, t)) = paleta::app(&id) { return tile(pm, g, t, x, y, size); }
        // sin icono instalado: el que la propia ventana haya dado
        let own = if app.is_none_or(|a| self.apps[a].icon.is_none()) { self.windows.iter().find(|w| w.title == name || w.app_id == name).and_then(|w| self.win_icons.get(&w.app_id)).cloned() } else { None };
        let ic = app.and_then(|a| self.apps[a].icon.clone()).or(own).or_else(|| if app.is_none() { self.icons.get(&[&name.to_lowercase()], 128) } else { None });
        if let Some(ic) = ic {
            let k = size * 0.92; blit_scaled(pm, &ic, x + (size - k) / 2.0, y + (size - k) / 2.0, k);
        } else {
            let (f, g) = Tono::de(name).da(); let m = size / 16.0;
            round_rect(pm, x + m, y + m, size - 2.0 * m, size - 2.0 * m, size * 0.22, rgb(f));
            let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
            self.fonts.mid_centered(pm, &l, x + size / 2.0, y + size / 2.0, size * 0.46, Peso::Fuerte, g);
        }
    }

    // ------------------------------------------------------------ muelle
    pub fn muelle(&self, n: usize) -> Muelle {
        let (sw, sh) = self.size;
        let busca = if sw < 1100 { 46.0 } else { 146.0 };
        // la marca, el buscador, las apps, la raya y la papelera
        let fijo = 18.0 + 48.0 + 14.0 + busca + 18.0 + 17.0 + 48.0 + 16.0;
        let celda = (((sw - 2 * BORDE) as f32 - fijo) / n.max(1) as f32).clamp(32.0, 68.0).floor();
        let w = fijo + n as f32 * celda;
        let x = ((sw as f32 - w) / 2.0).round();
        Muelle { r: Rectangle::new((x as i32, sh - BORDE - ALTO as i32).into(), (w as i32, ALTO as i32).into()), x0: x as i32 + (18.0 + 48.0 + 14.0 + busca + 18.0) as i32, celda: celda as i32, busca }
    }
    pub fn dock_rect(&self) -> Rectangle<i32, Logical> { self.muelle(self.task_items().len()).r }
    /// Papelera del muelle
    pub fn trash_rect(&self) -> Rectangle<i32, Logical> { let r = self.dock_rect(); Rectangle::new((r.loc.x + r.size.w - 16 - 50, r.loc.y + 8).into(), (54, 62).into()) }

    pub(super) fn draw_dock(&mut self) {
        let items = self.task_items();
        let m = self.muelle(items.len());
        let (w, h) = (m.r.size.w as f32, ALTO);
        let mut pm = self.cristal(m.r.loc.x, m.r.loc.y, w, h, 20.0, 0.52);
        let mut tip: Option<(String, f32)> = None;
        // la marca y el buscador abren lo mismo: todas las apps
        let hov = self.hov(&Action::Launcher) || self.launcher;
        marca(&mut pm, if hov { 16.0 } else { 18.0 }, if hov { 12.0 } else { 14.0 }, if hov { 52.0 } else { 48.0 });
        round_rect(&mut pm, 80.0, 16.0, m.busca, 46.0, 23.0, capa(if hov { 0.95 } else { 0.62 }));
        round_rect_stroke(&mut pm, 80.5, 16.5, m.busca - 1.0, 45.0, 22.5, capa(0.7), 1.0);
        glyph(&mut pm, "search", if m.busca > 100.0 { 96.0 } else { 93.5 }, 29.5, 19.0, p().tinta);
        if m.busca > 100.0 { self.fonts.mid(&mut pm, "Buscar", 127.0, 39.0, 16.0, Peso::Normal, p().gris); }
        self.hit_at(m.r.loc.x + 10, m.r.loc.y, 80 + m.busca as i32, ALTO as i32, Action::Launcher);
        let (celda, lado) = (m.celda as f32, (m.celda as f32 - 12.0).min(50.0)); let ay = 14.0 + (50.0 - lado) / 2.0;
        let mut x = (m.x0 - m.r.loc.x) as f32; let (first, count) = (x, items.len() as f32);
        let drag = self.task_drag.as_ref().filter(|d| d.moved).map(|d| (d.key.clone(), (d.x - m.r.loc.x) as f32));
        let mut held = None; let hueco = (celda - lado) / 2.0;
        for (act, name, app, running, focused, key) in items {
            if let Some((k, _)) = &drag { if *k == key { held = Some((name, app)); x += celda; continue; } }
            let hov = self.hov(&act);
            // bajo el ratón crece un poco hacia arriba
            let (ix, iy, il) = if hov { (x + hueco - 2.0, ay - 4.0, lado + 4.0) } else { (x + hueco, ay, lado) };
            self.icon(&mut pm, app, &name, ix, iy, il);
            if running { let l = if focused { 18.0 } else { 5.0 }; round_rect(&mut pm, x + (celda - l) / 2.0, 68.5, l, 4.0, 2.0, if focused { rgb(0xe2a23c) } else { rgba(p().tinta, 0.45) }); }
            if hov { tip = Some((name.clone(), x + celda / 2.0)); }
            self.hit_at(m.r.loc.x + x as i32, m.r.loc.y, m.celda, ALTO as i32, act);
            x += celda;
        }
        if let (Some((name, app)), Some((_, dx))) = (held, drag) {
            let dx = (dx - celda / 2.0).clamp(first, first + (count - 1.0) * celda);
            self.icon(&mut pm, app, &name, dx + hueco - 2.0, ay - 4.0, lado + 4.0);
            tip = None;
        }
        rect(&mut pm, x + 8.0, 19.0, 1.0, 40.0, raya());
        x += 17.0;
        let hov = self.hov(&Action::Trash);
        let t = if self.trash_full { Tono::Miel } else { Tono::Gris };
        if hov { tile(&mut pm, "delete", t, x - 2.0, 11.0, 52.0); tip = Some((if self.trash_full { "Papelera" } else { "Papelera, vacía" }.into(), x + 24.0)); } else { tile(&mut pm, "delete", t, x, 15.0, 48.0); }
        self.hit_at(m.r.loc.x + x as i32 - 6, m.r.loc.y, 62, ALTO as i32, Action::Trash);
        self.push_sombra(&pm, m.r.loc.x, m.r.loc.y, 20.0);
        if let Some((t, cx)) = tip { if !self.any_popup() { self.tip(&t, m.r.loc.x as f32 + cx, m.r.loc.y - 42); } }
    }
    /// Etiqueta con el nombre de lo que hay bajo el ratón
    fn tip(&mut self, t: &str, cx: f32, y: i32) {
        let t = self.fonts.ellipsize(t, 14.0, Peso::Media, 280.0);
        let w = self.fonts.width(&t, 14.0, Peso::Media).ceil() + 26.0;
        let mut pm = Pixmap::new(w as u32, 32).unwrap();
        round_rect(&mut pm, 0.0, 0.0, w, 32.0, 10.0, rgba(p().boton, 0.92));
        self.fonts.mid(&mut pm, &t, 13.0, 16.0, 14.0, Peso::Media, p().enboton);
        let x = ((cx - w / 2.0) as i32).clamp(6, (self.size.0 - w as i32 - 6).max(6));
        self.layers.insert(0, Layer { buf: to_buffer(&pm), x, y, anim: false });
    }

    // ------------------------------------------------------------ arriba
    /// Arriba a la derecha, una sola pastilla: red, sonido, batería, avisos y la hora. Delante, lo que solo sale a veces (grabando, expulsar)
    pub(super) fn draw_pills(&mut self) {
        let sw = self.size.0 as f32; let y0 = BORDE - 2;
        let reloj = format!("{} · {}", self.clock.1, self.clock.0); let rw = self.fonts.width(&reloj, 16.0, Peso::Normal).ceil();
        let st = status(); let vol = crate::volume::get();
        let mut ic: Vec<&str> = vec![red(&st).1];
        if let Some(v) = vol { ic.push(if !v.on || v.pct == 0 { "mute" } else { "volume" }); }
        let bat = st.battery.map(|b| format!("{b} %")); if bat.is_some() { ic.push("battery"); }
        let (n, dnd) = (crate::notify::unread(), crate::notify::dnd()); if n > 0 || dnd { ic.push("bell"); }
        let bw = bat.as_ref().map_or(0.0, |b| self.fonts.width(b, 14.0, Peso::Normal) + 6.0);
        let w = 20.0 + ic.len() as f32 * 38.0 + bw + rw + 22.0; let mut x = (sw - BORDE as f32 - w).round();
        let on = self.calendar; let hov = self.hov(&Action::Quick) || self.hov(&Action::Calendar);
        let mut pm = self.cristal(x as i32, y0, w, PASTILLA, 16.0, if on || hov { 0.80 } else { 0.56 }); let tinta = p().tinta;
        let mut ix = 20.0;
        for g in ic {
            glyph(&mut pm, g, ix, 12.0, 20.0, tinta);
            if g == "battery" { if let Some(b) = &bat { self.fonts.mid(&mut pm, b, ix + 26.0, 22.0, 14.0, Peso::Normal, tinta); ix += bw; } }
            if g == "bell" { if dnd { line(&mut pm, ix + 2.0, 30.0, ix + 18.0, 14.0, rgb(tinta), 1.6); } else { circle(&mut pm, ix + 15.5, 14.5, 4.5, rgb(0xe2952c)); } }
            ix += 38.0;
        }
        self.fonts.mid(&mut pm, &reloj, ix, 22.0, 16.0, Peso::Normal, tinta);
        // todo abre el mismo panel; dos zonas para que la rueda siga cambiando el volumen sobre los dibujos
        self.hit_at(x as i32, 0, ix as i32, y0 + PASTILLA as i32 + 4, Action::Quick); self.hit_at((x + ix) as i32, 0, (w - ix) as i32 + BORDE, y0 + PASTILLA as i32 + 4, Action::Calendar);
        self.push_sombra(&pm, x as i32, y0, 16.0);
        if let Some(t) = self.rec {
            let n = t.elapsed().as_secs(); let s = format!("{}:{:02}", n / 60, n % 60); let w = (self.fonts.width(&s, 16.0, Peso::Media) + 54.0).ceil(); x -= 8.0 + w;
            let hov = self.hov(&Action::RecStop); let mut pm = self.cristal(x as i32, y0, w, PASTILLA, 16.0, if hov { 0.8 } else { 0.56 });
            if hov { round_rect(&mut pm, 19.0, 17.0, 10.0, 10.0, 2.0, rgb(p().mal)); } else { circle(&mut pm, 24.0, 22.0, 5.5, rgb(p().mal)); }
            self.fonts.mid(&mut pm, &s, 38.0, 22.0, 16.0, Peso::Media, tinta);
            self.hit_at(x as i32, y0, w as i32, PASTILLA as i32, Action::RecStop); self.push_sombra(&pm, x as i32, y0, 16.0);
            if hov { self.tip("Parar la grabación", x + w / 2.0, BAR_H - 4); }
        }
        if !crate::tray::get().is_empty() {
            x -= 8.0 + PASTILLA; let hov = self.hov(&Action::Drives); let mut pm = self.cristal(x as i32, y0, PASTILLA, PASTILLA, 16.0, if hov { 0.8 } else { 0.56 });
            glyph(&mut pm, "eject", 12.0, 12.0, 20.0, tinta); self.drives_x = x as i32 + 20;
            self.hit_at(x as i32, y0, PASTILLA as i32, PASTILLA as i32, Action::Drives); self.push_sombra(&pm, x as i32, y0, 16.0);
            if hov && !self.any_popup() { self.tip("Expulsar un disco o el móvil", x + 20.0, BAR_H - 4); }
        }
        self.pills_x = x as i32;
    }

    // ------------------------------------------------------------ buscador y apps
    const COL: usize = 6;
    const FILA: i32 = 110;
    /// Con lo que hay encima y debajo de la cuadrícula: buscador, usado hace poco y el pie
    const RESTO: i32 = 252;
    pub fn start_filas(&self) -> i32 { ((self.size.1 - BAR_H - TB_H - 8 - Self::RESTO) / Self::FILA).clamp(1, 5).min((self.apps.len().div_ceil(Self::COL)).max(3) as i32) }
    pub fn start_rect(&self) -> Rectangle<i32, Logical> {
        let w = 760.min(self.size.0 - 32); let h = (Self::RESTO + self.start_filas() * Self::FILA).min(self.size.1 - 16);
        Rectangle::new(((self.size.0 - w) / 2, (self.size.1 - TB_H - 2 - h).max(8)).into(), (w, h).into())
    }
    /// Cuánto se puede bajar en la cuadrícula o en los resultados
    pub fn start_tope(&self) -> usize { if self.query.is_empty() { self.apps.len().div_ceil(Self::COL).saturating_sub(self.start_filas() as usize) } else { 0 } }
    /// Las que el usuario ha fijado, delante; el resto, por orden alfabético
    pub(super) fn orden(&self) -> Vec<usize> { let mut v = self.start_pins(); v.extend((0..self.apps.len()).filter(|i| !v.contains(i)).collect::<Vec<_>>()); v }

    pub fn resultados(&self) -> Vec<Res> {
        let q = self.query.trim().to_lowercase(); if q.is_empty() { return vec![]; }
        let mut v: Vec<Res> = self.filtered().into_iter().take(7).map(|i| Res { act: Action::Launch(i), nombre: self.apps[i].name.clone(), sub: if self.apps[i].comment.is_empty() { "App".into() } else { self.apps[i].comment.clone() }, ic: Ic::App(i) }).collect();
        v.extend(AJUSTES.iter().filter(|a| a.0.to_lowercase().contains(&q) || a.3.split(' ').any(|k| k.starts_with(&q))).take(3)
            .map(|a| Res { act: Action::Run(format!("buzz-settings --page {}", a.1)), nombre: a.0.into(), sub: "Ajustes".into(), ic: Ic::Dibujo(a.2, Tono::Gris) }));
        v.extend(self.recent.iter().filter(|f| f.name.to_lowercase().contains(&q)).take(5).map(|f| { let (g, t) = tipo(&f.path, f.dir); Res { act: Action::OpenFile(f.path.clone()), nombre: f.name.clone(), sub: format!("Archivo, {}", ago(f.when)), ic: Ic::Dibujo(g, t) } }));
        v
    }

    pub(super) fn draw_start(&mut self) {
        let r = self.start_rect(); let (w, h) = (r.size.w as f32, r.size.h as f32); let (ox, oy) = (r.loc.x, r.loc.y);
        let mut pm = self.cristal(ox, oy, w, h, 22.0, 0.72);
        // buscador, arriba: se escribe directamente
        let (sx, sy, sw) = (22.0, 20.0, w - 44.0);
        round_rect(&mut pm, sx, sy, sw, 50.0, 25.0, capa(0.72)); round_rect_stroke(&mut pm, sx + 0.5, sy + 0.5, sw - 1.0, 49.0, 24.5, capa(0.6), 1.0);
        glyph(&mut pm, "search", sx + 19.0, sy + 15.0, 20.0, p().tinta);
        if self.query.is_empty() { self.fonts.mid(&mut pm, "Buscar apps, archivos y ajustes", sx + 54.0, sy + 25.0, 17.0, Peso::Normal, p().gris); rect(&mut pm, sx + 50.0, sy + 14.0, 2.0, 22.0, rgb(0xe2a23c)); }
        else { let q = self.query.clone(); let tw = self.fonts.mid(&mut pm, &q, sx + 54.0, sy + 25.0, 17.0, Peso::Normal, p().tinta); rect(&mut pm, sx + 56.0 + tw, sy + 14.0, 2.0, 22.0, rgb(0xe2a23c)); }
        let filas = self.start_filas(); let gy = 86.0; let abajo = gy + (filas * Self::FILA) as f32;
        if self.query.trim().is_empty() {
            let cw = (w - 44.0) / Self::COL as f32;
            for (k, ai) in self.orden().into_iter().skip(self.scroll * Self::COL).take(filas as usize * Self::COL).enumerate() {
                let (x, y) = (22.0 + (k % Self::COL) as f32 * cw, gy + ((k / Self::COL) as i32 * Self::FILA) as f32);
                let act = Action::Launch(ai);
                bajo_raton(&mut pm, x + 4.0, y, cw - 8.0, 104.0, 14.0, self.hov(&act), false);
                let name = self.apps[ai].name.clone();
                self.icon(&mut pm, Some(ai), &name, x + (cw - 60.0) / 2.0, y + 9.0, 60.0);
                let t = self.fonts.ellipsize(&name, 14.0, Peso::Normal, cw - 16.0);
                self.fonts.mid_centered(&mut pm, &t, x + cw / 2.0, y + 86.0, 14.0, Peso::Normal, p().tinta);
                self.hit_at(ox + (x + 4.0) as i32, oy + y as i32, (cw - 8.0) as i32, 104, act);
            }
            let tope = self.start_tope();
            if tope > 0 { let (al, tot) = (abajo - gy - 12.0, (tope as i32 + filas) as f32); let th = (al * filas as f32 / tot).max(30.0); round_rect(&mut pm, w - 12.0, gy + (al - th) * self.scroll as f32 / tope as f32, 4.0, th, 2.0, rgba(p().tinta, 0.25)); }
            // usado hace poco: primero lo recién instalado
            rect(&mut pm, 0.0, abajo + 6.0, w, 1.0, raya());
            let mut v: Vec<Res> = self.news.iter().filter_map(|(id, t)| { let i = self.apps.iter().position(|a| &a.id == id)?; Some(Res { act: Action::Launch(i), nombre: self.apps[i].name.clone(), sub: format!("App nueva, {}", ago(*t)), ic: Ic::App(i) }) }).take(1).collect();
            v.extend(self.recent.iter().take(3 - v.len()).map(|f| { let (g, t) = tipo(&f.path, f.dir); Res { act: Action::OpenFile(f.path.clone()), nombre: f.name.clone(), sub: mayus(&ago(f.when)), ic: Ic::Dibujo(g, t) } }));
            if v.is_empty() { self.fonts.mid_centered(&mut pm, "Aquí saldrán los archivos que abras o crees", w / 2.0, abajo + 46.0, 14.0, Peso::Normal, p().gris); }
            let cw = (w - 44.0) / 3.0;
            for (k, res) in v.into_iter().enumerate() {
                let (x, y) = (22.0 + k as f32 * cw, abajo + 17.0);
                bajo_raton(&mut pm, x, y, cw - 4.0, 58.0, 14.0, self.hov(&res.act), false);
                match res.ic { Ic::App(a) => self.icon(&mut pm, Some(a), &res.nombre, x + 10.0, y + 9.0, 40.0), Ic::Dibujo(g, t) => tile(&mut pm, g, t, x + 10.0, y + 9.0, 40.0) }
                let n = self.fonts.ellipsize(&res.nombre, 14.5, Peso::Media, cw - 76.0); self.fonts.mid(&mut pm, &n, x + 61.0, y + 20.0, 14.5, Peso::Media, p().tinta);
                self.fonts.mid(&mut pm, &res.sub, x + 61.0, y + 39.0, 13.0, Peso::Normal, p().gris);
                self.hit_at(ox + x as i32, oy + y as i32, cw as i32 - 4, 58, res.act);
            }
        } else {
            let v = self.resultados();
            if v.is_empty() { let q = self.query.clone(); let t = self.fonts.ellipsize(&format!("Nada con «{q}»"), 16.0, Peso::Media, w - 80.0); self.fonts.mid_centered(&mut pm, &t, w / 2.0, gy + 90.0, 16.0, Peso::Media, p().gris); }
            let caben = ((h - 72.0 - gy) / 58.0) as usize; let desde = (self.elegido + 1).saturating_sub(caben);
            for (k, res) in v.into_iter().enumerate().skip(desde).take(caben) {
                let y = gy + (k - desde) as f32 * 58.0;
                bajo_raton(&mut pm, 22.0, y, w - 44.0, 56.0, 14.0, self.hov(&res.act), k == self.elegido);
                match res.ic { Ic::App(a) => self.icon(&mut pm, Some(a), &res.nombre, 34.0, y + 8.0, 40.0), Ic::Dibujo(g, t) => tile(&mut pm, g, t, 34.0, y + 8.0, 40.0) }
                let n = self.fonts.ellipsize(&res.nombre, 15.0, Peso::Media, w - 220.0); self.fonts.mid(&mut pm, &n, 88.0, y + 19.0, 15.0, Peso::Media, p().tinta);
                let s = self.fonts.ellipsize(&res.sub, 13.0, Peso::Normal, w - 220.0); self.fonts.mid(&mut pm, &s, 88.0, y + 38.0, 13.0, Peso::Normal, if k == self.elegido { p().tinta } else { p().gris });
                if k == self.elegido { let t = "Intro"; let tw = self.fonts.width(t, 13.0, Peso::Media); self.fonts.mid(&mut pm, t, w - 42.0 - tw, y + 28.0, 13.0, Peso::Media, p().tinta); }
                self.hit_at(ox + 22, oy + y as i32, (w - 44.0) as i32, 56, res.act);
            }
        }
        // el pie: quién eres, bloquear y apagar
        let py = h - 62.0; rect(&mut pm, 0.0, py, w, 1.0, raya());
        let quien = status().user; round_rect(&mut pm, 24.0, py + 13.0, 36.0, 36.0, 18.0, rgb(p().mielt)); glyph(&mut pm, "person", 33.0, py + 22.0, 18.0, p().tinta);
        self.fonts.mid(&mut pm, &quien, 72.0, py + 31.0, 15.0, Peso::Media, p().tinta);
        for (i, (a, g)) in [(Action::Lock, "lock"), (Action::Power, "power")].into_iter().enumerate() {
            let x = w - 22.0 - 84.0 + i as f32 * 44.0;
            bajo_raton(&mut pm, x, py + 11.0, 40.0, 40.0, 12.0, self.hov(&a), false);
            glyph(&mut pm, g, x + 10.0, py + 21.0, 20.0, p().tinta);
            if a == Action::Power { self.power_anchor = Some((ox + x as i32, oy + py as i32 - 4)); }
            self.hit_at(ox + x as i32, oy + py as i32 + 11, 40, 40, a);
        }
        self.push_panel(&pm, ox, oy, 22.0);
    }

    // ------------------------------------------------------------ panel: ajustes rápidos, avisos y calendario
    pub(super) fn draw_panel(&mut self) {
        use chrono::{Datelike, NaiveDate};
        let w = 348.0f32.min(self.size.0 as f32 - 16.0); let (pad, gap) = (18.0, 8.0); let ancho = w - 2.0 * pad;
        let (ox, oy) = (self.size.0 - w as i32 - BORDE, BAR_H); let tope = (self.size.1 - BAR_H - 12) as f32;
        let st = status(); let vol = crate::volume::get();
        // el calendario: solo las semanas que tiene el mes
        let today = chrono::Local::now().date_naive(); let m0 = today.year() * 12 + today.month0() as i32 + self.cal_offset;
        let (y, m) = (m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1); let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap();
        let dias = (first + chrono::Months::new(1) - first).num_days(); let lead = first.weekday().num_days_from_monday() as i64; let semanas = (lead + dias + 6) / 7;
        let prox = crate::shell::proximo(); let cita = if prox.is_empty() { 0.0 } else { 40.0 };
        let h = pad + 74.0 * 2.0 + gap + if vol.is_some() { 62.0 } else { 14.0 } + 1.0 + 46.0 + 30.0 + semanas as f32 * 34.0 + cita + 12.0;
        let mut pm = self.cristal(ox, oy, w, h, 18.0, 0.60);
        // cuadros
        let (oscuro, dnd, bt) = (paleta::oscuro(), crate::notify::dnd(), bluetooth()); let (rt, rg) = red(&st);
        let tema = match paleta::tema() { paleta::Tema::Claro => "Tema · Claro", paleta::Tema::Oscuro => "Tema · Oscuro", paleta::Tema::Solo => "Tema · Por hora" };
        let tiles = [(Action::Run("buzz-settings --page network".into()), rg, match rt { "Por cable" => "Red · Cable", "Wi-Fi" => "Red · Wi-Fi", _ => "Sin conexión" }, st.net.is_some()),
            (Action::Run("buzz-settings --page bluetooth".into()), "bluetooth", if bt.is_none() { "Sin Bluetooth" } else { "Bluetooth" }, bt == Some(true)),
            (Action::NoteDnd, "bell", "No molestar", dnd), (Action::Tema, if oscuro { "moon" } else { "sun" }, tema, false)];
        let tw = (ancho - gap) / 2.0;
        for (k, (a, g, t, on)) in tiles.into_iter().enumerate() {
            let (x, y) = (pad + (k % 2) as f32 * (tw + gap), pad + (k / 2) as f32 * (74.0 + gap)); let hov = self.hov(&a);
            if on { oro(&mut pm, x, y, tw, 74.0, 12.0); } else { round_rect(&mut pm, x, y, tw, 74.0, 12.0, capa(if hov { 0.85 } else { 0.55 })); }
            round_rect_stroke(&mut pm, x + 0.5, y + 0.5, tw - 1.0, 73.0, 11.5, if on { rgba(0xffffff, 0.45) } else { capa(0.6) }, 1.0);
            let c = if on { p().sobre } else { p().tinta }; let cx = x + tw / 2.0;
            glyph(&mut pm, g, cx - 12.0, y + 13.0, 24.0, c); if g == "bell" { line(&mut pm, cx - 10.0, y + 35.0, cx + 10.0, y + 15.0, rgb(c), 1.7); }
            self.fonts.mid_centered(&mut pm, t, cx, y + 54.0, 15.0, Peso::Normal, c);
            self.hit_at(ox + x as i32, oy + y as i32, tw as i32, 74, a);
        }
        let mut y = pad + 74.0 * 2.0 + gap;
        if let Some(v) = vol {
            let (cy, bx, bw) = (y + 32.0, pad + 38.0, ancho - 76.0);
            glyph(&mut pm, if v.on { "volume" } else { "mute" }, pad + 2.0, cy - 11.0, 22.0, p().tinta);
            let t = format!("{}", v.pct); let ptw = self.fonts.width(&t, 14.0, Peso::Normal); self.fonts.mid(&mut pm, &t, pad + ancho - 4.0 - ptw, cy, 14.0, Peso::Normal, p().gris);
            let f = (bw * v.pct as f32 / 100.0).clamp(0.0, bw);
            round_rect(&mut pm, bx, cy - 3.0, bw, 6.0, 3.0, rgba(p().tinta, 0.20)); if v.on { round_rect(&mut pm, bx, cy - 3.0, f.max(6.0), 6.0, 3.0, rgb(if oscuro { 0xe9edf2 } else { 0xffffff })); }
            let r = if self.hov(&Action::VolBar) || self.vol_drag { 12.0 } else { 11.0 }; circle(&mut pm, bx + f, cy + 1.0, r + 1.0, rgba(0x1b2027, 0.16)); circle(&mut pm, bx + f, cy, r, rgb(0xffffff));
            self.vol_bar = (ox as f32 + bx, bw);
            self.hit_at(ox + pad as i32 - 6, oy + y as i32 + 12, 38, 40, Action::VolMute); self.hit_at(ox + bx as i32 - 8, oy + y as i32 + 12, bw as i32 + 16, 40, Action::VolBar);
            y += 62.0;
        } else { y += 14.0; }
        rect(&mut pm, 0.0, y, w, 1.0, raya()); y += 1.0;
        // calendario
        let t = format!("{} {}", MESES[m as usize - 1], first.year());
        let a = Action::Run("buzz-calendar".into()); let tw = self.fonts.width(&t, 16.0, Peso::Media);
        bajo_raton(&mut pm, (w - tw) / 2.0 - 10.0, y + 9.0, tw + 20.0, 30.0, 9.0, self.hov(&a), false);
        self.fonts.mid_centered(&mut pm, &t, w / 2.0, y + 24.0, 16.0, Peso::Media, p().tinta); self.hit_at(ox + ((w - tw) / 2.0) as i32 - 10, oy + y as i32 + 9, tw as i32 + 20, 30, a);
        for (x, a, g) in [(pad, Action::CalMove(-1), "chevron-left"), (pad + ancho - 32.0, Action::CalMove(1), "chevron-right")] {
            bajo_raton(&mut pm, x, y + 8.0, 32.0, 32.0, 9.0, self.hov(&a), false); glyph(&mut pm, g, x + 8.0, y + 16.0, 16.0, p().tinta); self.hit_at(ox + x as i32, oy + y as i32 + 8, 32, 32, a);
        }
        let cw = ancho / 7.0; y += 46.0;
        for (i, d) in ["lu", "ma", "mi", "ju", "vi", "sá", "do"].iter().enumerate() { self.fonts.mid_centered(&mut pm, d, pad + cw * (i as f32 + 0.5), y + 12.0, 14.0, Peso::Normal, p().tinta); }
        y += 30.0;
        for d in 1..=dias {
            let k = lead + d - 1; let (cx, cy) = (pad + cw * ((k % 7) as f32 + 0.5), y + 17.0 + (k / 7) as f32 * 34.0); let hoy = first + chrono::Duration::days(d - 1) == today;
            if hoy { oro(&mut pm, cx - 18.0, cy - 16.0, 36.0, 32.0, 8.0); }
            self.fonts.mid_centered(&mut pm, &d.to_string(), cx, cy, 15.0, if hoy { Peso::Media } else { Peso::Normal }, if hoy { p().sobre } else { p().tinta });
        }
        y += semanas as f32 * 34.0;
        if cita > 0.0 { let t = self.fonts.ellipsize(&prox, 14.0, Peso::Normal, ancho - 26.0); circle(&mut pm, pad + 8.0, y + 24.0, 4.0, rgb(0xe2a23c)); self.fonts.mid(&mut pm, &t, pad + 22.0, y + 24.0, 14.0, Peso::Normal, p().gris); }
        self.push_panel(&pm, ox, oy, 18.0);
        self.panel_r = Rectangle::new((ox, oy).into(), (w as i32, h as i32).into());
        // los avisos, en su propio cristal: debajo si caben y, si no, al lado
        let notes = crate::notify::all(); if notes.is_empty() { return; }
        let debajo = tope - h - 10.0 >= 130.0; let (nx, ny, alto) = if debajo { (ox, oy + h as i32 + 10, tope - h - 10.0) } else { (ox - w as i32 - 10, oy, tope) };
        let cards: Vec<_> = notes.iter().rev().skip(self.note_scroll).take(8).map(|n| self.note_card(n, w - 20.0, 2, None)).collect();
        let (mut usado, mut n) = (0.0, 0);
        for c in &cards { let q = c.0.height() as f32 + if n > 0 { 6.0 } else { 0.0 }; if usado + q > alto - 78.0 && n > 0 { break; } usado += q; n += 1; }
        let mas = notes.len().saturating_sub(self.note_scroll + n); let h = 46.0 + usado + if mas > 0 { 28.0 } else { 10.0 };
        let mut pm = self.cristal(nx, ny, w, h, 18.0, 0.60);
        self.fonts.mid(&mut pm, "Avisos", 20.0, 24.0, 15.0, Peso::Media, p().tinta);
        { let a = Action::NotesClear; let t = "Borrar todo"; let tw = self.fonts.width(t, 14.0, Peso::Normal); let c = if self.hov(&a) { p().tinta } else { p().gris }; self.fonts.mid(&mut pm, t, w - 20.0 - tw, 24.0, 14.0, Peso::Normal, c); self.hit_at(nx + (w - 28.0 - tw) as i32, ny + 8, tw as i32 + 16, 32, a); }
        let mut y = 46.0;
        for (k, (c, hits)) in cards.into_iter().take(n).enumerate() {
            if k > 0 { y += 6.0; }
            pm.draw_pixmap(10, y as i32, c.as_ref(), &PixmapPaint::default(), T2::identity(), None);
            for (r, a) in hits { self.hit_at(nx + 10 + r.loc.x, ny + y as i32 + r.loc.y, r.size.w, r.size.h, a); }
            y += c.height() as f32;
        }
        if mas > 0 { self.fonts.mid_centered(&mut pm, &format!("{mas} más, con la rueda del ratón"), w / 2.0, y + 13.0, 13.0, Peso::Normal, p().gris); }
        self.push_panel(&pm, nx, ny, 18.0);
        self.panel_r = self.panel_r.merge(Rectangle::new((nx, ny).into(), (w as i32, h as i32).into()));
    }

    /// Dibuja un aviso en una tarjeta de ancho `w` y devuelve su imagen con las zonas de clic. `suelta`: dónde cae, si va sola sobre el fondo
    pub(super) fn note_card(&mut self, n: &crate::notify::Note, w: f32, lines: usize, suelta: Option<(i32, i32)>) -> (Pixmap, Vec<(Rectangle<i32, Logical>, Action)>) {
        let tw = w - 14.0 - 38.0 - 13.0 - 16.0;
        let when = n.when.format("%H:%M").to_string(); let ww = self.fonts.width(&when, 13.0, Peso::Normal);
        let title = self.wrap(&n.title, 15.0, true, tw - ww - 12.0, 2); let body = self.wrap(&n.body, 14.0, false, tw, lines);
        let acts: Vec<(String, String)> = n.actions.iter().filter(|a| a.0 != "default" && !a.1.is_empty()).take(3).cloned().collect();
        let text = title.len() as f32 * 20.0 + body.len() as f32 * 19.0; let h = (24.0 + text).max(62.0) + if acts.is_empty() { 0.0 } else { 46.0 };
        let main = Action::NoteAct(n.id, "default".into()); let sobre = self.hov(&main);
        let mut pm = match suelta { Some((x, y)) => self.cristal(x, y, w, h, 16.0, if sobre { 0.88 } else { 0.74 }), None => { let mut pm = Pixmap::new(w as u32, h as u32).unwrap(); round_rect(&mut pm, 0.0, 0.0, w, h, 12.0, capa(if sobre { 0.8 } else { 0.55 })); pm } };
        let app = self.app_named(&n.app); let name = app.map(|a| self.apps[a].name.clone()).unwrap_or_else(|| if n.app.is_empty() { "App".into() } else { n.app.clone() });
        let alto = h - if acts.is_empty() { 0.0 } else { 46.0 }; let iy = if text > 60.0 { 13.0 } else { (alto - 38.0) / 2.0 };
        if let Some(i) = &n.image {
            let s = 38.0 / i.width().min(i.height()).max(1) as f32; let mut mk = tiny_skia::Mask::new(pm.width(), pm.height()).unwrap(); if let Some(q) = rr_path(14.0, iy, 38.0, 38.0, 13.0) { mk.fill_path(&q, tiny_skia::FillRule::Winding, true, T2::identity()); }
            pm.draw_pixmap(0, 0, i.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() }, T2::from_row(s, 0.0, 0.0, s, 14.0 - (i.width() as f32 * s - 38.0) / 2.0, iy - (i.height() as f32 * s - 38.0) / 2.0), Some(&mk));
        } else if let Some((g, t)) = dibujo_aviso(&n.icon) { tile(&mut pm, g, t, 14.0, iy, 38.0); }
        else if let (None, Some(ic)) = (app, self.icons.get(&[&n.icon], 96)) { blit_scaled(&mut pm, &ic, 14.0, iy, 38.0); }
        else { self.icon(&mut pm, app, &name, 14.0, iy, 38.0); }
        let mut hits = vec![]; let x = Action::NoteClose(n.id); let encima = matches!(&self.hover, Some(Action::NoteAct(i, _) | Action::NoteClose(i)) if *i == n.id);
        if encima { let hov = self.hov(&x); round_rect(&mut pm, w - 38.0, 9.0, 26.0, 26.0, 8.0, rgba(p().tinta, if hov { 0.14 } else { 0.07 })); glyph(&mut pm, "close", w - 32.0, 15.0, 14.0, p().tinta); }
        else { self.fonts.mid(&mut pm, &when, w - 16.0 - ww, 22.0, 13.0, Peso::Normal, p().gris); }
        hits.push((Rectangle::new(((w - 42.0) as i32, 5).into(), (34, 34).into()), x));
        let mut y = (alto - text) / 2.0 + 10.0;
        for l in &title { self.fonts.mid(&mut pm, l, 65.0, y, 15.0, Peso::Fuerte, p().tinta); y += 20.0; }
        for l in &body { self.fonts.mid(&mut pm, l, 65.0, y, 14.0, Peso::Normal, p().gris); y += 19.0; }
        let bw = (w - 28.0 - 8.0 * acts.len().saturating_sub(1) as f32) / acts.len().max(1) as f32;
        for (i, (k, t)) in acts.into_iter().enumerate() {
            let (bx, by) = (14.0 + i as f32 * (bw + 8.0), h - 48.0); let a = Action::NoteAct(n.id, k); let hov = self.hov(&a);
            round_rect(&mut pm, bx, by, bw, 36.0, 10.0, rgba(p().tinta, if hov { 0.13 } else { 0.07 }));
            let t = self.fonts.ellipsize(&t, 14.0, Peso::Media, bw - 16.0); self.fonts.mid_centered(&mut pm, &t, bx + bw / 2.0, by + 18.0, 14.0, Peso::Media, p().tinta);
            hits.push((Rectangle::new((bx as i32, by as i32).into(), (bw as i32, 36).into()), a));
        }
        hits.push((Rectangle::new((0, 0).into(), (w as i32, h as i32).into()), main));
        (pm, hits)
    }
    /// Emergentes, arriba a la derecha, bajo las pastillas; el último, el primero
    pub(super) fn draw_pops(&mut self) {
        let sw = self.size.0; let mut y = if self.bar_hidden() { 14 } else { BAR_H + 4 };
        for n in self.pops.clone().iter().rev() {
            let x = sw - 380 - BORDE; let (pm, hits) = self.note_card(n, 380.0, 4, Some((x, y)));
            if y + pm.height() as i32 > self.size.1 - 8 { break; }
            for (r, a) in hits { self.hit_at(x + r.loc.x, y + r.loc.y, r.size.w, r.size.h, a); }
            self.push_panel(&pm, x, y, 16.0); y += pm.height() as i32 + 10;
        }
    }

    pub(super) fn draw_ctx(&mut self) {
        let r = self.ctx_rect(); let w = r.size.w as f32; let Some((_, _, items)) = self.ctx.clone() else { return };
        let mut pm = self.cristal(r.loc.x, r.loc.y, w, r.size.h as f32, 14.0, 0.82);
        let mut y = 6.0;
        for it in items {
            if it.sep { rect(&mut pm, 14.0, y + 4.0, w - 28.0, 1.0, raya()); y += Self::CTX_SEP as f32; }
            let mal = matches!(it.icon, "delete" | "power"); let c = if mal && it.icon == "delete" { p().mal } else { p().tinta };
            bajo_raton(&mut pm, 6.0, y, w - 12.0, Self::CTX_ROW as f32, 9.0, self.hov(&it.action), false);
            match &it.action { Action::Launch(a) if it.icon.is_empty() => { let a = *a; let n = self.apps[a].name.clone(); self.icon(&mut pm, Some(a), &n, 14.0, y + 7.0, 24.0); } _ => if !it.icon.is_empty() { glyph(&mut pm, it.icon, 18.0, y + 10.5, 17.0, if c == p().mal { c } else { p().gris }); } }
            let t = self.fonts.ellipsize(&it.label, 15.0, Peso::Normal, w - 64.0); self.fonts.mid(&mut pm, &t, 48.0, y + Self::CTX_ROW as f32 / 2.0, 15.0, Peso::Normal, c);
            self.hit_at(r.loc.x + 6, r.loc.y + y as i32, w as i32 - 12, Self::CTX_ROW, it.action.clone());
            y += Self::CTX_ROW as f32;
        }
        self.push_panel(&pm, r.loc.x, r.loc.y, 14.0);
    }

    // ------------------------------------------------------------ bloqueo y entrada
    pub(super) fn draw_greeter(&mut self) {
        use chrono::Datelike;
        let (sw, sh) = self.size; let (w, h) = (sw as f32, sh as f32); let g = self.greeter.take().unwrap(); let now = chrono::Local::now();
        let tinta = if paleta::oscuro() { 0xf4f6f9 } else { 0x1b2027 };
        // tarjeta con la contraseña, centrada
        let cw = 380.0f32.min(w - 24.0); let alto = if g.error.is_some() { 264.0 } else { 236.0 }; let (cx, cy) = (((w - cw) / 2.0) as i32, (h * 0.40).max(210.0).min(h - alto - 90.0) as i32);
        let mut pm = self.cristal(cx, cy, cw, alto, 24.0, 0.56);
        let name = g.users[g.sel].1.clone(); let m = cw / 2.0;
        oro(&mut pm, m - 38.0, 24.0, 76.0, 76.0, 38.0); let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect(); self.fonts.mid_centered(&mut pm, &l, m, 62.0, 34.0, Peso::Media, p().sobre);
        let t = self.fonts.ellipsize(&name, 21.0, Peso::Media, cw - 60.0); self.fonts.mid_centered(&mut pm, &t, m, 126.0, 21.0, Peso::Media, p().tinta);
        let (px, py, pw) = (28.0, 160.0, cw - 56.0); round_rect(&mut pm, px, py, pw, 48.0, 24.0, capa(0.72)); round_rect_stroke(&mut pm, px + 0.5, py + 0.5, pw - 1.0, 47.0, 23.5, capa(0.7), 1.0);
        let n = g.pw.chars().count().min(((pw - 90.0) / 14.0) as usize);
        for i in 0..n { circle(&mut pm, px + 26.0 + i as f32 * 14.0, py + 24.0, 4.2, rgb(p().tinta)); }
        if g.busy { let k = (std::time::UNIX_EPOCH.elapsed().map(|d| d.as_millis()).unwrap_or(0) / 120) as usize; for i in 0..3 { circle(&mut pm, px + 28.0 + i as f32 * 16.0, py + 24.0, if k % 3 == i { 5.5 } else { 3.5 }, rgb(if k % 3 == i { 0xe2a23c } else { p().gris })); } }
        else { if n == 0 { self.fonts.mid(&mut pm, "Contraseña", px + 28.0, py + 24.0, 16.0, Peso::Normal, p().gris); } rect(&mut pm, px + 20.0 + n as f32 * 14.0, py + 13.0, 2.0, 22.0, rgb(0xe2a23c)); }
        let hov = self.hov(&Action::GSubmit); let bx = px + pw - 43.0; if hov { circle(&mut pm, bx + 19.0, py + 24.0, 20.5, rgba(p().boton, 0.16)); } circle(&mut pm, bx + 19.0, py + 24.0, 19.0, rgb(p().boton)); glyph(&mut pm, "forward", bx + 9.5, py + 14.5, 19.0, p().enboton);
        self.hit_at(cx + bx as i32 - 4, cy + py as i32, 48, 48, Action::GSubmit);
        if let Some(e) = &g.error { let e = self.fonts.ellipsize(&format!("{e}. Vuelve a intentarlo."), 14.0, Peso::Media, cw - 40.0); self.fonts.mid_centered(&mut pm, &e, m, 232.0, 14.0, Peso::Media, p().mal); }
        self.push_sombra(&pm, cx, cy, 24.0);
        // otras personas del equipo, debajo de la tarjeta
        if g.users.len() > 1 {
            let us: Vec<(usize, String)> = g.users.iter().enumerate().filter(|u| u.0 != g.sel).take(5).map(|(i, u)| (i, u.1.clone())).collect();
            let ws: Vec<f32> = us.iter().map(|u| (self.fonts.width(&u.1, 15.0, Peso::Media) + 66.0).ceil().min(240.0)).collect(); let mut x = (w - ws.iter().sum::<f32>() - 8.0 * (ws.len() - 1) as f32) / 2.0; let uy = cy + alto as i32 + 16;
            for ((i, nm), uw) in us.into_iter().zip(ws) {
                let a = Action::GUser(i); let mut pm = self.cristal(x as i32, uy, uw, 48.0, 16.0, if self.hov(&a) { 0.82 } else { 0.56 });
                let (f, gc) = Tono::de(&nm).da(); circle(&mut pm, 26.0, 24.0, 16.0, rgb(f)); let l: String = nm.chars().next().unwrap_or('?').to_uppercase().collect(); self.fonts.mid_centered(&mut pm, &l, 26.0, 24.0, 15.0, Peso::Media, gc);
                let t = self.fonts.ellipsize(&nm, 15.0, Peso::Media, uw - 62.0); self.fonts.mid(&mut pm, &t, 50.0, 24.0, 15.0, Peso::Media, p().tinta);
                self.hit_at(x as i32, uy, uw as i32, 48, a); self.push(&pm, x as i32, uy); x += uw + 8.0;
            }
        }
        // reiniciar y apagar
        for (i, (a, gl, tip)) in [(Action::GReboot, "restart", "Reiniciar"), (Action::GPoweroff, "power", "Apagar")].into_iter().enumerate() {
            let x = sw - BORDE - 98 + i as i32 * 52; let y = sh - BORDE - 46; let hov = self.hov(&a);
            let mut pm = self.cristal(x, y, 46.0, 46.0, 15.0, if hov { 0.85 } else { 0.56 }); glyph(&mut pm, gl, 13.0, 13.0, 20.0, p().tinta);
            if hov { self.tip(tip, x as f32 + 23.0, y - 40); } self.hit_at(x, y, 46, 46, a); self.push(&pm, x, y);
        }
        // la hora, grande y centrada, y la fecha
        let big = (h * 0.145).clamp(76.0, 160.0); let mut pm = Pixmap::new((big * 5.0) as u32, (big * 1.5) as u32).unwrap(); let mx = big * 2.5;
        let d = format!("{}, {} de {}", DIAS[now.weekday().num_days_from_sunday() as usize], now.day(), MESES[now.month0() as usize]);
        self.fonts.draw_centered(&mut pm, &now.format("%H:%M").to_string(), mx, big * 0.80, big, Peso::Fina, tinta);
        self.fonts.draw_centered(&mut pm, &mayus(&d), mx, big * 1.14, (big * 0.165).max(17.0), Peso::Normal, tinta);
        self.push(&pm, ((w - big * 5.0) / 2.0) as i32, (h * 0.10) as i32);
        self.greeter = Some(g);
    }
}

/// Dibujos propios para los avisos del sistema, que llegan con nombres de icono corrientes
fn dibujo_aviso(n: &str) -> Option<(&'static str, Tono)> {
    if n.is_empty() || n.starts_with('/') { return None; }
    if let Some(a) = paleta::app(n) { return Some(a); }
    let h = |k: &[&str]| k.iter().any(|k| n.contains(k));
    Some(if h(&["update", "upgrade"]) { ("update", Tono::Gris) } else if h(&["software", "package"]) { ("package", Tono::Salvia) } else if h(&["download"]) { ("download", Tono::Cielo) } else if h(&["lock", "security", "firewall", "password"]) { ("lock", Tono::Rosa) }
        else if h(&["battery"]) { ("battery", Tono::Miel) } else if h(&["error", "warning"]) { ("info", Tono::Rosa) } else if h(&["information"]) { ("info", Tono::Cielo) } else if h(&["printer"]) { ("printer", Tono::Gris) } else if h(&["media-removable", "drive"]) { ("usb", Tono::Cielo) }
        else if h(&["network"]) { ("network", Tono::Salvia) } else if h(&["alarm", "clock"]) { ("bell", Tono::Miel) } else if h(&["calendar"]) { ("calendar", Tono::Miel) } else if h(&["phone"]) { ("phone", Tono::Salvia) } else if h(&["camera", "screenshot", "image"]) { ("picture", Tono::Rosa) } else { return None })
}

/// Barra fina de las ventanas que no traen la suya: nombre y los mismos tres botones
pub fn titlebar(fonts: &mut Fonts, icon: Option<&Pixmap>, title: &str, w: i32, focused: bool, hover: Option<u8>) -> MemoryRenderBuffer {
    let mut pm = Pixmap::new(w.max(1) as u32, TITLE_H as u32).unwrap(); let (wf, h) = (w as f32, TITLE_H as f32);
    // solo el velo: el cristal de detrás lo pone render.rs
    round_rect(&mut pm, 0.0, 0.0, wf, h + 40.0, RADIO_AJENA, velo(if focused { 0.66 } else { 0.5 }));
    let mut tx = 18.0;
    if let Some(ic) = icon { blit_scaled(&mut pm, ic, 14.0, (h - 20.0) / 2.0, 20.0); tx = 44.0; }
    let t = fonts.ellipsize(title, 15.0, Peso::Media, (wf - tx - 3.0 * PASO - 20.0).max(20.0));
    fonts.mid(&mut pm, &t, tx, h / 2.0, 15.0, Peso::Media, if focused { p().tinta } else { p().gris });
    for (i, g) in ["close", "win-max", "win-min"].into_iter().enumerate() {
        let bx = wf - 8.0 - BOTON - PASO * i as f32; let hov = hover == Some(i as u8);
        if hov { round_rect(&mut pm, bx, (h - BOTON) / 2.0, BOTON, BOTON, 8.0, if i == 0 { rgb(p().malt) } else { rgba(p().tinta, 0.10) }); }
        glyph(&mut pm, g, bx + 7.5, (h - 15.0) / 2.0, 15.0, if hov && i == 0 { p().mal } else { p().tinta });
    }
    to_buffer(&pm)
}
/// Qué parte de la barra hay bajo el puntero: 0 cerrar, 1 maximizar, 2 minimizar, 3 título
pub fn titlebar_hit(geo: Rectangle<i32, Logical>, p: Point<f64, Logical>) -> Option<u8> {
    let (x, y) = (p.x - geo.loc.x as f64, p.y - (geo.loc.y - TITLE_H) as f64);
    if x < 0.0 || y < 0.0 || x >= geo.size.w as f64 || y >= TITLE_H as f64 { return None; }
    let d = geo.size.w as f64 - x - 5.0;
    Some(if d < 0.0 { 0 } else { ((d / PASO as f64) as u8).min(3) })
}
