//! Las letras que no trae la fuente de la interfaz (chino, árabe, tailandés…). Se buscan en /usr/share/fonts/noto la primera vez que
//! hacen falta: sin ellas no se abre ningún archivo. Aquí cada letra va suelta: lo que se enlaza (árabe, hindi) solo sale bien en las apps
use fontdue::{Metrics, OutlineBounds};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};
use ttf_parser::{Face, OutlineBuilder};

const SITIOS: [&str; 2] = ["/usr/share/fonts/noto", concat!(env!("CARGO_MANIFEST_DIR"), "/noto-prueba")];
#[derive(Default)] pub struct Letras { caras: Option<Vec<Face<'static>>> }

fn abre() -> Vec<Face<'static>> {
    let Some(d) = SITIOS.iter().find_map(|d| std::fs::read_dir(d).ok()) else { return vec![] };
    let mut v: Vec<_> = d.flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains("-Regular.")).collect();
    // la general primero, y la china (que también lleva algo de todas) al final
    v.sort_by_key(|p| { let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); (n.contains("CJK"), !n.starts_with("NotoSans-"), n) });
    v.iter().filter_map(|p| {
        // quedan abiertas mientras viva el programa. Si un paquete las cambia pone archivos nuevos: los de antes siguen enteros
        let m: &'static memmap2::Mmap = Box::leak(Box::new(unsafe { memmap2::Mmap::map(&std::fs::File::open(p).ok()?).ok()? }));
        // en la de chino, japonés y coreano, la tercera es la china simplificada
        Face::parse(m, if p.extension().is_some_and(|e| e == "ttc") { 2 } else { 0 }).ok()
    }).collect()
}

struct Trazo { b: PathBuilder, z: f32 }
impl OutlineBuilder for Trazo {
    fn move_to(&mut self, x: f32, y: f32) { self.b.move_to(x * self.z, -y * self.z); }
    fn line_to(&mut self, x: f32, y: f32) { self.b.line_to(x * self.z, -y * self.z); }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { let z = self.z; self.b.quad_to(a * z, -b * z, x * z, -y * z); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { let z = self.z; self.b.cubic_to(a * z, -b * z, c * z, -d * z, x * z, -y * z); }
    fn close(&mut self) { self.b.close(); }
}

impl Letras {
    /// Igual que `rasterize` de fontdue
    pub fn da(&mut self, c: char, px: f32) -> Option<(Metrics, Vec<u8>)> {
        let (f, g) = self.caras.get_or_insert_with(abre).iter().find_map(|f| f.glyph_index(c).filter(|g| g.0 != 0).map(|g| (f, g)))?;
        let z = px / f.units_per_em() as f32; let ancho = f.glyph_hor_advance(g).unwrap_or(0) as f32 * z;
        let mut m = Metrics { xmin: 0, ymin: 0, width: 0, height: 0, advance_width: ancho, advance_height: 0., bounds: OutlineBounds { xmin: 0., ymin: 0., width: 0., height: 0. } };
        let mut t = Trazo { b: PathBuilder::new(), z }; f.outline_glyph(g, &mut t); let Some(p) = t.b.finish() else { return Some((m, vec![])) };
        let r = p.bounds(); let (x0, y0, x1, y1) = (r.left().floor(), r.top().floor(), r.right().ceil(), r.bottom().ceil());
        let Some(mut pm) = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32) else { return Some((m, vec![])) };
        let mut q = Paint::default(); q.anti_alias = true; pm.fill_path(&p, &q, FillRule::Winding, Transform::from_translate(-x0, -y0), None);
        m.xmin = x0 as i32; m.ymin = -y1 as i32; m.width = pm.width() as usize; m.height = pm.height() as usize;
        Some((m, pm.pixels().iter().map(|p| p.alpha()).collect()))
    }
}

#[cfg(test)] #[test]
fn salen_todas() {
    let mut l = Letras::default(); if abre().is_empty() { panic!("falta la carpeta noto-prueba"); }
    for c in "жяβ中文語日本ひらカ한글اسحעבहिไทยবাংলাதமிழ్ქართულიሀខ្មែរမြန်မာ".chars() { let (m, b) = l.da(c, 30.).unwrap_or_else(|| panic!("{c}")); assert_eq!(b.len(), m.width * m.height, "{c}"); assert!(m.width < 90 && m.height < 60, "{c}"); }
    let (m, b) = l.da('中', 40.).unwrap(); assert!((38. ..42.).contains(&m.advance_width)); assert!(b.iter().filter(|a| **a > 200).count() > 150); assert!(l.da('\u{10ffff}', 30.).is_none());
}
