//! Emojis de color en la interfaz, con la misma fuente que usan las apps (Noto, con imágenes: scripts/haz-emojis.py)
use std::collections::HashMap;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};
use ttf_parser::Face;
pub struct Emojis { datos: &'static [u8], face: Option<Face<'static>>, hechos: HashMap<(char, u32), Option<Pixmap>> }
/// Los que solo existen como emoji. Los demás (❤, ⭐…) pueden ser texto: se pintan de color cuando se pide
pub fn es(c: char) -> bool { matches!(c as u32, 0x1f000..=0x1faff) }
/// No ocupan: variantes y uniones
pub fn nada(c: char) -> bool { matches!(c as u32, 0xfe0f | 0x200d) }
impl Emojis {
    pub fn new() -> Self { let mut e = Emojis { datos: &[], face: None, hechos: HashMap::new() };
        for f in ["/usr/share/fonts/noto-emoji/NotoColorEmoji.ttf", concat!(env!("CARGO_MANIFEST_DIR"), "/noto-prueba/NotoColorEmoji.ttf")] { if let Ok(b) = std::fs::read(f) { e.datos = Box::leak(b.into_boxed_slice()); e.face = Face::parse(e.datos, 0).ok(); break; } } e }
    /// Un cuadro de `px` de lado
    pub fn da(&mut self, c: char, px: u32) -> Option<&Pixmap> {
        let f = self.face.as_ref()?; self.hechos.entry((c, px)).or_insert_with(|| { let mut o = Pixmap::decode_png(f.glyph_raster_image(f.glyph_index(c)?, u16::MAX)?.data).ok()?; let mut pm = Pixmap::new(px.max(1), px.max(1))?;
            // a mitades hasta quedar cerca: de un salto se perderían puntos
            while o.width().max(o.height()) >= px * 2 && o.width() > 3 && o.height() > 3 { o = mitad(&o)?; }
            let z = px as f32 / o.width().max(o.height()) as f32; pm.draw_pixmap(0, 0, o.as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() }, Transform::from_row(z, 0.0, 0.0, z, (px as f32 - o.width() as f32 * z) / 2.0, (px as f32 - o.height() as f32 * z) / 2.0), None); Some(pm) }).as_ref()
    }
}
fn mitad(o: &Pixmap) -> Option<Pixmap> { let (w, h) = (o.width() / 2, o.height() / 2); let mut m = Pixmap::new(w, h)?; let q = o.pixels(); let a = o.width() as usize; for (i, p) in m.pixels_mut().iter_mut().enumerate() { let k = i / w as usize * 2 * a + i % w as usize * 2; let v = [q[k], q[k + 1], q[k + a], q[k + a + 1]]; let me = |f: fn(&PremultipliedColorU8) -> u8| (v.iter().map(|x| f(x) as u32).sum::<u32>() / 4) as u8; let al = me(|x| x.alpha()); *p = PremultipliedColorU8::from_rgba(me(|x| x.red()).min(al), me(|x| x.green()).min(al), me(|x| x.blue()).min(al), al)?; } Some(m) }
#[cfg(test)] #[test]
fn se_dibujan() { let mut e = Emojis::new(); for c in "😀🐝❤⭐🔥".chars() { let p = e.da(c, 44).expect("sin dibujo"); assert_eq!((p.width(), p.height()), (44, 44)); assert!(p.pixels().iter().filter(|x| x.alpha() > 200).count() > 300, "{c}"); } assert!(e.da('ñ', 44).is_none()); }
