//! Dibujo 2D de la interfaz del escritorio: tiny-skia para las formas, fontdue para el texto y los dibujos de línea de BuzzOS
use crate::paleta;
use std::{cell::RefCell, collections::HashMap};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

static FINA: &[u8] = include_bytes!("../../buzzos-gui/assets/fonts/Figtree-Light.ttf");
static NORMAL: &[u8] = include_bytes!("../../buzzos-gui/assets/fonts/Figtree-Regular.ttf");
static MEDIA: &[u8] = include_bytes!("../../buzzos-gui/assets/fonts/Figtree-Medium.ttf");
static FUERTE: &[u8] = include_bytes!("../../buzzos-gui/assets/fonts/Figtree-SemiBold.ttf");
/// Respaldo para lo que Figtree no tiene
static FALLBACK: &[u8] = include_bytes!("../../buzzos-gui/assets/fonts/DejaVuSans.ttf");

pub fn rgb(hex: u32) -> Color { rgba(hex, 1.0) }
pub fn rgba(hex: u32, a: f32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, (a * 255.0) as u8)
}

pub use crate::paleta::mix;

/// Grosor de la letra
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Peso { Fina, Normal, Media, Fuerte }
impl From<bool> for Peso { fn from(b: bool) -> Self { if b { Peso::Fuerte } else { Peso::Normal } } }

pub struct Fonts { f: [fontdue::Font; 4], fallback: fontdue::Font, letras: crate::letras::Letras, emojis: Option<crate::emojis::Emojis>, cache: HashMap<(char, u32, Peso), (fontdue::Metrics, Vec<u8>)> }

impl Fonts {
    pub fn new() -> Self {
        let o = |b: &[u8], s: f32| fontdue::Font::from_bytes(b, fontdue::FontSettings { scale: s, ..Default::default() }).unwrap();
        Fonts { f: [o(FINA, 120.), o(NORMAL, 40.), o(MEDIA, 40.), o(FUERTE, 40.)], fallback: o(FALLBACK, 40.), letras: Default::default(), emojis: None, cache: HashMap::new() }
    }
    fn glyph(&mut self, c: char, px: f32, peso: Peso) -> &(fontdue::Metrics, Vec<u8>) {
        let key = (c, (px * 10.0) as u32, peso);
        if !self.cache.contains_key(&key) {
            // un emoji guarda solo su hueco: lo pinta `draw`, en color
            let vacio = self.f[1].metrics(' ', px); let hueco = |w: f32| (fontdue::Metrics { advance_width: w, width: 0, height: 0, ..vacio }, vec![]);
            let g = if crate::emojis::nada(c) { hueco(-Self::junto(px)) }
                else if crate::emojis::es(c) && self.emoji(c, px).is_some() { hueco(px * 1.25) }
                else if self.f[peso as usize].lookup_glyph_index(c) != 0 { self.f[peso as usize].rasterize(c, px) }
                else if let Some(g) = self.letras.da(c, px) { g }
                else { let f = if self.fallback.lookup_glyph_index(c) != 0 { &self.fallback } else { &self.f[peso as usize] }; f.rasterize(c, px) };
            self.cache.insert(key, g);
        }
        &self.cache[&key]
    }
    fn emoji(&mut self, c: char, px: f32) -> Option<&Pixmap> { self.emojis.get_or_insert_with(crate::emojis::Emojis::new).da(c, (px * 1.18).round() as u32) }
    /// Los títulos grandes van un poco más juntos
    fn junto(px: f32) -> f32 { if px >= 100. { -px * 0.045 } else if px >= 20. { -px * 0.018 } else { 0. } }
    pub fn width(&mut self, text: &str, px: f32, peso: impl Into<Peso>) -> f32 {
        let peso = peso.into();
        text.chars().map(|c| self.glyph(c, px, peso).0.advance_width + Self::junto(px)).sum()
    }
    /// Como `draw`, pero centrado en vertical en `cy`
    pub fn mid(&mut self, pm: &mut Pixmap, text: &str, x: f32, cy: f32, px: f32, peso: impl Into<Peso>, color: u32) -> f32 { self.draw(pm, text, x, cy + px * 0.35, px, peso, color) }
    pub fn mid_centered(&mut self, pm: &mut Pixmap, text: &str, cx: f32, cy: f32, px: f32, peso: impl Into<Peso>, color: u32) { self.draw_centered(pm, text, cx, cy + px * 0.35, px, peso, color); }
    /// Recorta el texto con «…» para que quepa en max_w
    pub fn ellipsize(&mut self, text: &str, px: f32, peso: impl Into<Peso>, max_w: f32) -> String {
        let bold = peso.into();
        if self.width(text, px, bold) <= max_w { return text.to_string(); }
        let mut s = String::new();
        let ell = self.width("…", px, bold);
        let mut w = 0.0;
        for c in text.chars() {
            let a = self.glyph(c, px, bold).0.advance_width + Self::junto(px);
            if w + a + ell > max_w { break; }
            w += a; s.push(c);
        }
        s + "…"
    }
    /// Dibuja texto con la línea base en y; devuelve el ancho
    pub fn draw(&mut self, pm: &mut Pixmap, text: &str, x: f32, y: f32, px: f32, peso: impl Into<Peso>, color: u32) -> f32 {
        let bold = peso.into();
        let (cr, cg, cb) = ((color >> 16) as u8 as f32, (color >> 8) as u8 as f32, color as u8 as f32);
        let (pw, ph) = (pm.width() as i32, pm.height() as i32);
        let mut pen = x;
        for c in text.chars() {
            let (m, bmp) = { let g = self.glyph(c, px, bold); (g.0, g.1.clone()) };
            if crate::emojis::es(c) && bmp.is_empty() {
                let (ex, ey) = ((pen + px * 0.035).round() as i32, (y - px * 0.95).round() as i32);
                if let Some(e) = self.emoji(c, px) { pm.draw_pixmap(ex, ey, e.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None); }
                pen += m.advance_width + Self::junto(px); continue;
            }
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
            let data = pm.data_mut();
            for row in 0..m.height as i32 {
                for col in 0..m.width as i32 {
                    let (px_, py_) = (gx + col, gy + row);
                    if px_ < 0 || py_ < 0 || px_ >= pw || py_ >= ph { continue; }
                    let a = bmp[(row * m.width as i32 + col) as usize] as f32 / 255.0;
                    if a <= 0.0 { continue; }
                    let i = ((py_ * pw + px_) * 4) as usize;
                    // mezcla "source over" sobre píxeles premultiplicados
                    let inv = 1.0 - a;
                    data[i] = (cr * a + data[i] as f32 * inv) as u8;
                    data[i + 1] = (cg * a + data[i + 1] as f32 * inv) as u8;
                    data[i + 2] = (cb * a + data[i + 2] as f32 * inv) as u8;
                    data[i + 3] = (255.0 * a + data[i + 3] as f32 * inv) as u8;
                }
            }
            pen += m.advance_width + Self::junto(px);
        }
        pen - x
    }
    pub fn draw_centered(&mut self, pm: &mut Pixmap, text: &str, cx: f32, y: f32, px: f32, peso: impl Into<Peso>, color: u32) {
        let bold = peso.into();
        let w = self.width(text, px, bold);
        self.draw(pm, text, cx - w / 2.0, y, px, bold, color);
    }
}

pub fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

pub fn round_rect(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    if let Some(path) = rr_path(x, y, w, h, r) { pm.fill_path(&path, &paint(c), FillRule::Winding, Transform::identity(), None); }
}

pub fn round_rect_stroke(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, width: f32) {
    if let Some(path) = rr_path(x, y, w, h, r) {
        let s = tiny_skia::Stroke { width, ..Default::default() };
        pm.stroke_path(&path, &paint(c), &s, Transform::identity(), None);
    }
}

pub fn rr_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.4477;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y); pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    pb.line_to(x + w, y + h - r); pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h); pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    pb.line_to(x, y + r); pb.cubic_to(x, y + k, x + k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn rect(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Color) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) { pm.fill_rect(r, &paint(c), Transform::identity(), None); }
}

pub fn circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Color) {
    if let Some(p) = PathBuilder::from_circle(cx, cy, r) { pm.fill_path(&p, &paint(c), FillRule::Winding, Transform::identity(), None); }
}

/// Copia `src` escalada a un cuadrado de lado `size` en (x, y)
pub fn blit_scaled(pm: &mut Pixmap, src: &Pixmap, x: f32, y: f32, size: f32) {
    // encoger con calidad es caro: se hace una vez por icono y tamaño, y luego solo se copia
    thread_local! { static C: RefCell<HashMap<(u64, u32, u32), Pixmap>> = RefCell::default(); }
    let suma = src.data().chunks_exact(8).fold(0xcbf29ce484222325u64, |a, b| (a.rotate_left(5) ^ u64::from_ne_bytes(b.try_into().unwrap())).wrapping_mul(0x517cc1b727220a95));
    C.with(|c| {
        let mut c = c.borrow_mut(); if c.len() > 600 { c.clear(); }
        let g = c.entry((suma, src.width(), (size * 8.0) as u32)).or_insert_with(|| {
            let n = size.ceil().max(1.0) as u32; let mut g = Pixmap::new(n, n).unwrap(); let s = size / src.width().max(src.height()) as f32;
            g.draw_pixmap(0, 0, src.as_ref(), &PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, Transform::from_scale(s, s), None); g
        });
        pm.draw_pixmap(x.round() as i32, y.round() as i32, g.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    })
}

/// Línea recta (para glifos de botones dibujados a mano)
pub fn line(pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, c: Color, w: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0); pb.line_to(x1, y1);
    if let Some(p) = pb.finish() {
        pm.stroke_path(&p, &paint(c), &tiny_skia::Stroke { width: w, line_cap: tiny_skia::LineCap::Round, ..Default::default() }, Transform::identity(), None);
    }
}

/// Fondo de pantalla. `style` es uno de los de BuzzOS o la ruta de una imagen PNG o JPEG
pub fn wallpaper(w: u32, h: u32, style: &str) -> Pixmap {
    let (w, h) = (w.max(1), h.max(1));
    if style.starts_with('/') {
        if let Some(img) = std::fs::read(style).ok().and_then(|d| Pixmap::decode_png(&d).ok().or_else(|| decode_jpeg(&d))) { return cover(&img, w, h); }
        tracing::warn!("no se pudo leer el fondo {style} (PNG o JPEG): uso el de BuzzOS");
    }
    match style { "ondas" | "" => ondas(w, h), "colinas" => colinas(w, h), "dunas" => dunas(w, h), "panal" => panal(w, h), "liso" => cielo(w, h), _ => ondas(w, h) }
}

/// Láminas de seda, azules y doradas (las dibuja disenos/cristal/ondas.py)
fn ondas(w: u32, h: u32) -> Pixmap {
    let d: &[u8] = if paleta::oscuro() { include_bytes!("../assets/ondas-oscuro.jpg") } else { include_bytes!("../assets/ondas-claro.jpg") };
    decode_jpeg(d).map(|i| cover(&i, w, h)).unwrap_or_else(|| cielo(w, h))
}
/// El fondo desenfocado, a un octavo de su tamaño: lo que se ve a través del cristal
pub const OCTAVO: u32 = 8;
pub fn borroso(wp: &Pixmap) -> Pixmap {
    let (w, h) = (wp.width().div_ceil(OCTAVO), wp.height().div_ceil(OCTAVO)); let (sw, sh) = (wp.width(), wp.height()); let d = wp.data();
    let mut a: Vec<[f32; 3]> = Vec::with_capacity((w * h) as usize);
    for y in 0..h { for x in 0..w {
        let mut s = [0f32; 3]; let mut n = 0f32;
        for yy in (y * OCTAVO..((y + 1) * OCTAVO).min(sh)).step_by(2) { for xx in (x * OCTAVO..((x + 1) * OCTAVO).min(sw)).step_by(2) { let i = ((yy * sw + xx) * 4) as usize; for k in 0..3 { s[k] += d[i + k] as f32; } n += 1.0; } }
        a.push(s.map(|v| v / n.max(1.0)));
    } }
    // tres pasadas de media equivalen a un desenfoque suave
    let (iw, ih, r) = (w as i32, h as i32, 4i32); let mut b = a.clone();
    for _ in 0..3 { for (dx, dy) in [(1, 0), (0, 1)] {
        for y in 0..ih { for x in 0..iw { let mut s = [0f32; 3]; for k in -r..=r { let (xx, yy) = ((x + k * dx).clamp(0, iw - 1), (y + k * dy).clamp(0, ih - 1)); let q = a[(yy * iw + xx) as usize]; for c in 0..3 { s[c] += q[c]; } } b[(y * iw + x) as usize] = s.map(|v| v / (2 * r + 1) as f32); } }
        std::mem::swap(&mut a, &mut b);
    } }
    let mut pm = Pixmap::new(w.max(1), h.max(1)).unwrap();
    // un poco más de color: el velo de encima lo apaga
    for (o, q) in pm.data_mut().chunks_exact_mut(4).zip(a) { let g = q[0] * 0.3 + q[1] * 0.59 + q[2] * 0.11; for k in 0..3 { o[k] = (g + (q[k] - g) * 1.3).clamp(0.0, 255.0) as u8; } o[3] = 255; }
    pm
}
/// Un trozo de cristal de `w`×`h` colocado en (x, y) de la pantalla: el fondo desenfocado, un velo encima y el canto iluminado
pub fn vidrio(bor: Option<&Pixmap>, x: f32, y: f32, w: f32, h: f32, r: f32, velo: Color) -> Pixmap {
    // el mismo trozo se pide con cada cambio de lo que lleva encima: se guardan los últimos
    let k = ([x, y, w, h, r, velo.red(), velo.green(), velo.blue(), velo.alpha()].map(f32::to_bits), paleta::oscuro());
    if let Some(p) = VIDRIOS.with(|v| v.borrow().iter().find(|e| e.0 == k).map(|e| e.1.clone())) { return p; }
    let p = vidrio_nuevo(bor, x, y, w, h, r, velo);
    VIDRIOS.with(|v| { let mut v = v.borrow_mut(); if v.len() >= 24 { v.remove(0); } v.push((k, p.clone())); });
    p
}
thread_local! { static VIDRIOS: RefCell<Vec<(([u32; 9], bool), Pixmap)>> = RefCell::default(); }
/// Al cambiar el fondo, los guardados ya no valen
pub fn olvida_vidrios() { VIDRIOS.with(|v| v.borrow_mut().clear()); }
fn vidrio_nuevo(bor: Option<&Pixmap>, x: f32, y: f32, w: f32, h: f32, r: f32, velo: Color) -> Pixmap {
    let mut pm = Pixmap::new(w.max(1.0).ceil() as u32, h.max(1.0).ceil() as u32).unwrap();
    let Some(q) = rr_path(0.0, 0.0, w, h, r) else { return pm };
    if let Some(b) = bor {
        let mut c = Paint::default(); c.anti_alias = true; let k = OCTAVO as f32;
        c.shader = tiny_skia::Pattern::new(b.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bicubic, 1.0, Transform::from_row(k, 0.0, 0.0, k, -x, -y));
        pm.fill_path(&q, &c, FillRule::Winding, Transform::identity(), None);
        pm.fill_path(&q, &Paint { blend_mode: tiny_skia::BlendMode::SourceAtop, ..paint(velo) }, FillRule::Winding, Transform::identity(), None);
    } else { round_rect(&mut pm, 0.0, 0.0, w, h, r, velo); }
    round_rect_stroke(&mut pm, 0.5, 0.5, w - 1.0, h - 1.0, r - 0.5, if paleta::oscuro() { rgba(0xffffff, 0.16) } else { rgba(0xffffff, 0.75) }, 1.0);
    pm
}
/// Rectángulo redondeado con degradado de arriba abajo
pub fn round_grad(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, a: u32, b: u32) { if let Some(q) = rr_path(x, y, w, h, r) { grad_fill(pm, &q, (x, y), (x + w * 0.35, y + h), &[(0.0, a, 1.0), (1.0, b, 1.0)]); } }

/// Dibujado a 1440×900 y estirado hasta cubrir la pantalla
fn lienzo(w: u32, h: u32) -> Transform { let s = (w as f32 / 1440.0).max(h as f32 / 900.0); Transform::from_row(s, 0.0, 0.0, s, (w as f32 - 1440.0 * s) / 2.0, (h as f32 - 900.0 * s) / 2.0) }
/// cielo arriba y abajo, colina de atrás, de en medio, de delante, y el sol
fn tonos() -> [u32; 6] { if paleta::oscuro() { [0x0f1518, 0x161d21, 0x1e2a2e, 0x4d3d18, 0x8a6a20, 0xd9b65a] } else { [0xd9e6ec, 0xeef3f3, 0xc9d8d9, 0xf7dfa2, 0xf2c75f, 0xfbf3df] } }
fn cielo(w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap(); let c = tonos();
    let full = PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, w as f32, h as f32).unwrap());
    grad_fill(&mut pm, &full, (0.0, 0.0), (0.0, h as f32), &[(0.0, c[0], 1.0), (1.0, c[1], 1.0)]);
    pm
}
/// Una loma: empieza en `y0`, pasa por dos curvas y baja hasta el suelo
fn loma(pm: &mut Pixmap, t: Transform, c: u32, y0: f32, a: [f32; 6], b: [f32; 4]) {
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, y0); pb.cubic_to(a[0], a[1], a[2], a[3], a[4], a[5]);
    // la segunda sigue a la primera con la misma pendiente
    pb.cubic_to(2.0 * a[4] - a[2], 2.0 * a[5] - a[3], b[0], b[1], b[2], b[3]);
    pb.line_to(1440.0, 900.0); pb.line_to(0.0, 900.0); pb.close();
    if let Some(p) = pb.finish() { pm.fill_path(&p, &paint(rgb(c)), FillRule::Winding, t, None); }
}
fn colinas(w: u32, h: u32) -> Pixmap {
    let mut pm = cielo(w, h); let (t, c) = (lienzo(w, h), tonos());
    if let Some(s) = PathBuilder::from_circle(1090.0, 330.0, 92.0) { pm.fill_path(&s, &paint(rgb(c[5])), FillRule::Winding, t, None); }
    loma(&mut pm, t, c[2], 560.0, [260.0, 430.0, 480.0, 470.0, 760.0, 560.0], [1230.0, 600.0, 1440.0, 470.0]);
    loma(&mut pm, t, c[3], 690.0, [300.0, 560.0, 560.0, 640.0, 820.0, 700.0], [1260.0, 680.0, 1440.0, 610.0]);
    loma(&mut pm, t, c[4], 810.0, [330.0, 700.0, 640.0, 770.0, 900.0, 810.0], [1300.0, 800.0, 1440.0, 750.0]);
    pm
}
fn dunas(w: u32, h: u32) -> Pixmap {
    let mut pm = cielo(w, h); let (t, c) = (lienzo(w, h), tonos());
    if let Some(s) = PathBuilder::from_circle(330.0, 300.0, 74.0) { pm.fill_path(&s, &paint(rgb(c[5])), FillRule::Winding, t, None); }
    let n = 5;
    for k in 0..n {
        let f = k as f32 / (n - 1) as f32; let y = 420.0 + 95.0 * k as f32; let d = if k % 2 == 0 { 1.0 } else { -1.0 };
        loma(&mut pm, t, mix(c[2], c[4], f), y, [280.0, y - 70.0 * d, 520.0, y + 60.0 * d, 780.0, y + 6.0], [1240.0, y + 70.0 * d, 1440.0, y - 40.0 * d]);
    }
    pm
}
fn panal(w: u32, h: u32) -> Pixmap {
    let mut pm = cielo(w, h); let (t, c) = (lienzo(w, h), tonos());
    let r = 86.0; let (dx, dy) = (r * 3f32.sqrt(), r * 1.5);
    for fila in 0..9 { for col in 0..12 {
        // más celdas llenas hacia abajo a la derecha
        let (x, y) = (col as f32 * dx + if fila % 2 == 1 { dx / 2.0 } else { 0.0 } - 40.0, fila as f32 * dy + 20.0);
        let lleno = (x / 1440.0) * 0.6 + (y / 900.0) * 0.9; let azar = ((fila * 7 + col * 13) % 10) as f32 / 10.0;
        if lleno < 0.62 + azar * 0.55 { continue; }
        let mut pb = PathBuilder::new();
        for i in 0..6 { let a = std::f32::consts::PI / 3.0 * i as f32 + std::f32::consts::PI / 6.0; let (px, py) = (x + (r - 5.0) * a.cos(), y + (r - 5.0) * a.sin()); if i == 0 { pb.move_to(px, py) } else { pb.line_to(px, py) } }
        pb.close();
        let k = [c[2], c[3], c[4]][((fila * 5 + col * 3) % 3) as usize];
        if let Some(p) = pb.finish() { pm.fill_path(&p, &paint(rgb(k)), FillRule::Winding, t, None); }
    } }
    pm
}

/// JPEG → Pixmap (fondos de pantalla propios)
fn decode_jpeg(data: &[u8]) -> Option<Pixmap> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), opts);
    dec.decode_headers().ok()?;
    if dec.output_colorspace()? != ColorSpace::RGBA { return None; }
    let px = dec.decode().ok()?;
    let info = dec.info()?;
    Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(info.width as u32, info.height as u32)?)
}

/// Escala una imagen para cubrir w×h (recortando lo que sobre)
fn cover(img: &Pixmap, w: u32, h: u32) -> Pixmap {
    let mut pm = Pixmap::new(w, h).unwrap();
    let s = (w as f32 / img.width() as f32).max(h as f32 / img.height() as f32);
    let (ox, oy) = ((w as f32 - img.width() as f32 * s) / 2.0, (h as f32 - img.height() as f32 * s) / 2.0);
    let mut pp = PixmapPaint::default(); pp.quality = tiny_skia::FilterQuality::Bicubic;
    pm.draw_pixmap(0, 0, img.as_ref(), &pp, Transform::from_row(s, 0.0, 0.0, s, ox, oy), None);
    pm
}

fn grad_fill(pm: &mut Pixmap, path: &tiny_skia::Path, p0: (f32, f32), p1: (f32, f32), stops: &[(f32, u32, f32)]) {
    let st = stops.iter().map(|&(t, c, a)| tiny_skia::GradientStop::new(t, rgba(c, a))).collect();
    if let Some(sh) = tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(p0.0, p0.1), tiny_skia::Point::from_xy(p1.0, p1.1), st, tiny_skia::SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default(); p.shader = sh; p.anti_alias = true;
        pm.fill_path(path, &p, FillRule::Winding, Transform::identity(), None);
    }
}


/// Dibujo de línea de BuzzOS, teñido
pub fn glyph(pm: &mut Pixmap, name: &str, x: f32, y: f32, size: f32, color: u32) {
    thread_local! { static C: RefCell<HashMap<(String, u32, u32), Option<Pixmap>>> = RefCell::default(); }
    C.with(|c| {
        let mut c = c.borrow_mut(); let n = size.ceil().max(1.0) as u32;
        let g = c.entry((name.to_string(), (size * 8.0) as u32, color)).or_insert_with(|| {
            let svg = crate::glifos::GLYPHS.iter().find(|g| g.0 == name)?.1;
            let tree = resvg::usvg::Tree::from_data(svg, &Default::default(), &Default::default()).ok()?;
            let mut g = Pixmap::new(n, n)?; let s = size / tree.size().width().max(tree.size().height());
            resvg::render(&tree, Transform::from_scale(s, s), &mut g.as_mut());
            let k = [(color >> 16) as u8 as u32, (color >> 8) as u8 as u32, color as u8 as u32];
            for p in g.data_mut().chunks_exact_mut(4) { let a = p[3] as u32; for i in 0..3 { p[i] = (k[i] * a / 255) as u8; } }
            Some(g)
        });
        if let Some(g) = g { pm.draw_pixmap(x.round() as i32, y.round() as i32, g.as_ref(), &PixmapPaint::default(), Transform::identity(), None); }
    })
}
/// Icono en color (ver iconos.rs)
pub fn tile(pm: &mut Pixmap, name: &str, tono: paleta::Tono, x: f32, y: f32, size: f32) { svg_a(pm, &format!("{name}/{tono:?}"), || crate::iconos::svg(name, tono, 64), x, y, size); }
/// Los tres hexágonos
pub fn marca(pm: &mut Pixmap, x: f32, y: f32, size: f32) { svg_a(pm, "marca", || crate::iconos::MARCA.into(), x, y, size); }
fn svg_a(pm: &mut Pixmap, clave: &str, da: impl FnOnce() -> String, x: f32, y: f32, size: f32) {
    thread_local! { static C: RefCell<HashMap<(String, u32), Option<Pixmap>>> = RefCell::default(); }
    C.with(|c| {
        let mut c = c.borrow_mut(); if c.len() > 400 { c.clear(); }
        let g = c.entry((clave.to_string(), (size * 8.0) as u32)).or_insert_with(|| {
            let tree = resvg::usvg::Tree::from_data(da().as_bytes(), &Default::default(), &Default::default()).ok()?; let n = size.ceil().max(1.0) as u32;
            let mut g = Pixmap::new(n, n)?; let s = size / tree.size().width().max(tree.size().height()); resvg::render(&tree, Transform::from_scale(s, s), &mut g.as_mut()); Some(g)
        });
        if let Some(g) = g { pm.draw_pixmap(x.round() as i32, y.round() as i32, g.as_ref(), &PixmapPaint::default(), Transform::identity(), None); }
    })
}

/// Margen que ocupa la sombra alrededor de lo que la da, y lo que cae hacia abajo
pub const SOMBRA: i32 = 56; pub const CAE: f32 = 16.0;
/// Sombra suave de un rectángulo de `w`×`h`. Por dentro queda hueca: lo de encima puede ser translúcido
pub fn sombra(w: u32, h: u32, r: f32) -> Pixmap {
    let m = SOMBRA as f32; let (pw, ph) = (w + 2 * SOMBRA as u32, h + 2 * SOMBRA as u32);
    let mut pm = Pixmap::new(pw, ph).unwrap();
    let sd = |x: f32, y: f32| { let (hx, hy) = (w as f32 / 2.0, h as f32 / 2.0); let (qx, qy) = ((x - hx).abs() - hx + r, (y - hy).abs() - hy + r); qx.max(qy).min(0.0) + (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - r };
    let fuerza = if paleta::oscuro() { 0.55 } else { 0.20 };
    let d = pm.data_mut();
    for y in 0..ph { for x in 0..pw {
        let (fx, fy) = (x as f32 + 0.5 - m, y as f32 + 0.5 - m);
        let fuera = (sd(fx, fy) + 0.5).clamp(0.0, 1.0); if fuera <= 0.0 { continue; }
        let a = fuerza * fuera * (1.0 / (1.0 + ((sd(fx, fy - CAE) + 6.0) / 9.0).exp())) ;
        let i = ((y * pw + x) * 4) as usize;
        // que llegue a cero antes del borde de la imagen
        let borde = (fx + m).min(fy + m).min(pw as f32 - fx - m).min(ph as f32 - fy - m); let a = a * (borde / 12.0).clamp(0.0, 1.0);
        for (k, c) in [0x1d as f32, 0x20 as f32, 0x23 as f32, 255.0].into_iter().enumerate() { d[i + k] = (c * a) as u8; }
    } }
    pm
}
/// ¿Es claro el fondo en esa zona? Para escribir encima
pub fn es_claro(pm: &Pixmap, x: u32, y: u32, w: u32, h: u32) -> bool {
    let (mut s, mut n) = (0u64, 0u64); let d = pm.data();
    for yy in (y..(y + h).min(pm.height())).step_by(8) { for xx in (x..(x + w).min(pm.width())).step_by(8) { let i = ((yy * pm.width() + xx) * 4) as usize; s += (d[i] as u64 * 3 + d[i + 1] as u64 * 6 + d[i + 2] as u64) / 10; n += 1; } }
    n == 0 || s / n > 128
}

#[cfg(test)] #[test]
fn muestra_letras() {
    let Ok(sale) = std::env::var("BUZZ_MUESTRA_LETRAS") else { return }; let mut f = Fonts::new(); let mut pm = Pixmap::new(900, 470).unwrap(); pm.fill(Color::WHITE);
    for (i, t) in ["Español, English — Figtree", "Русский, Українська, Ελληνικά", "中文 简体字 繁體字", "日本語 ひらがな カタカナ", "한국어 안녕하세요", "ไทย ქართული Հայերեն አማርኛ", "العربية עברית हिन्दी বাংলা (sueltas)", "Hola 😀🐝🎉🔥 qué tal ✓ ★ →"].iter().enumerate() {
        for (k, p) in [Peso::Normal, Peso::Fuerte].into_iter().enumerate() { f.draw(&mut pm, t, 20. + k as f32 * 440., 50. + i as f32 * 54., 24., p, 0x222222); } }
    pm.save_png(sale).unwrap();
}
