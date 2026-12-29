//! Ventanas con las esquinas redondeadas, y su sombra. La ventana se recorta al dibujarla (la app no se entera) y la sombra es una cuenta, sin imágenes
use smithay::{
    backend::renderer::{
        element::{memory::MemoryRenderBufferRenderElement, surface::{WaylandSurfaceRenderElement, WaylandSurfaceTexture}, Element, Id, Kind, RenderElement, UnderlyingStorage},
        gles::{GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
        Texture,
    },
    utils::{Buffer, Physical, Rectangle, Scale, Size, Transform},
};

const TEX: &str = r#"#version 100
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
// de coordenadas de la imagen a píxeles de la ventana: pos = v * escala + origen
uniform vec4 lleva;
uniform vec2 ventana;
uniform float radio;
uniform vec4 linea;
void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    vec2 q = abs(v_coords * lleva.xy + lleva.zw - ventana * 0.5) - ventana * 0.5 + radio;
    float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radio;
    float borde = smoothstep(-1.6, -0.6, d) * linea.a;
    color = mix(color, vec4(linea.rgb, 1.0), borde);
    gl_FragColor = color * clamp(0.5 - d, 0.0, 1.0) * alpha;
}
"#;
const SOMBRA: &str = r#"
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform float alpha;
uniform vec2 size;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform float margen;
uniform float cae;
uniform float radio;
uniform float ancho;
uniform float fuerza;
float caja(vec2 p, vec2 m) { vec2 q = abs(p) - m + radio; return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radio; }
void main() {
    vec2 m = size * 0.5 - margen;
    vec2 p = v_coords * size - size * 0.5;
    float fuera = clamp(caja(p, m) + 0.5, 0.0, 1.0);
    float a = fuerza / (1.0 + exp((caja(p - vec2(0.0, cae), m) + ancho * 0.6) / ancho));
    vec2 b = min(v_coords * size, size - v_coords * size);
    a *= clamp(min(b.x, b.y) / (margen * 0.25), 0.0, 1.0) * fuera * alpha;
    gl_FragColor = vec4(vec3(0.114, 0.125, 0.137) * a, a);
}
"#;

#[derive(Clone)]
struct Programas { tex: GlesTexProgram, sombra: GlesPixelProgram }
/// Se compilan una vez por tarjeta. Si la gráfica no puede, las ventanas salen rectas y ya está
fn programas(r: &mut GlesRenderer) -> Option<Programas> {
    if let Some(p) = r.egl_context().user_data().get::<Option<Programas>>() { return p.clone(); }
    let u = |n: &'static str, t| UniformName::new(n, t);
    let p = (|| Ok::<_, GlesError>(Programas {
        tex: r.compile_custom_texture_shader(TEX, &[u("lleva", UniformType::_4f), u("ventana", UniformType::_2f), u("radio", UniformType::_1f), u("linea", UniformType::_4f)])?,
        sombra: r.compile_custom_pixel_shader(SOMBRA, &["margen", "cae", "radio", "ancho", "fuerza"].map(|n| u(n, UniformType::_1f)))?,
    }))().map_err(|e| tracing::warn!("sin esquinas redondeadas: {e}")).ok();
    r.egl_context().user_data().insert_if_missing(|| p.clone());
    p
}

/// Trozo de una ventana (su superficie o una de las que lleva dentro), recortado por el borde redondo de la ventana entera
#[derive(Debug)]
pub struct Redonda { dentro: WaylandSurfaceRenderElement<GlesRenderer>, prog: GlesTexProgram, ventana: Rectangle<i32, Physical>, radio: f32, linea: [f32; 4] }

impl Redonda {
    /// `ventana` y `radio`, en píxeles de la pantalla
    pub fn new(r: &mut GlesRenderer, dentro: WaylandSurfaceRenderElement<GlesRenderer>, ventana: Rectangle<i32, Physical>, radio: f32, linea: [f32; 4]) -> Result<Self, WaylandSurfaceRenderElement<GlesRenderer>> {
        match programas(r) { Some(p) if matches!(dentro.texture(), WaylandSurfaceTexture::Texture(_)) && dentro.transform() == Transform::Normal => Ok(Redonda { dentro, prog: p.tex, ventana, radio, linea }), _ => Err(dentro) }
    }
}
impl Element for Redonda {
    fn id(&self) -> &Id { self.dentro.id() }
    fn current_commit(&self) -> CommitCounter { self.dentro.current_commit() }
    fn geometry(&self, s: Scale<f64>) -> Rectangle<i32, Physical> { self.dentro.geometry(s) }
    fn transform(&self) -> Transform { self.dentro.transform() }
    fn src(&self) -> Rectangle<f64, Buffer> { self.dentro.src() }
    fn damage_since(&self, s: Scale<f64>, c: Option<CommitCounter>) -> DamageSet<i32, Physical> { self.dentro.damage_since(s, c) }
    /// Las esquinas dejan ver lo de detrás
    fn opaque_regions(&self, s: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.dentro.alpha() < 1.0 { return OpaqueRegions::default(); }
        let (o, v, r) = (self.geometry(s).loc, self.ventana, self.radio.ceil() as i32); let (x1, y1) = (v.loc.x + v.size.w - r, v.loc.y + v.size.h - r);
        let esquinas = [(v.loc.x, v.loc.y), (x1, v.loc.y), (v.loc.x, y1), (x1, y1)].map(|(x, y)| Rectangle::new((x - o.x, y - o.y).into(), (r, r).into()));
        let cabe = Rectangle::new(v.loc - o, v.size);
        Rectangle::subtract_rects_many(self.dentro.opaque_regions(s).iter().filter_map(|x| x.intersection(cabe)), esquinas).into_iter().collect()
    }
    fn alpha(&self) -> f32 { self.dentro.alpha() }
    fn kind(&self) -> Kind { self.dentro.kind() }
}
impl RenderElement<GlesRenderer> for Redonda {
    fn draw(&self, f: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>, damage: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>]) -> Result<(), GlesError> {
        let WaylandSurfaceTexture::Texture(t) = self.dentro.texture() else { return RenderElement::<GlesRenderer>::draw(&self.dentro, f, src, dst, damage, opaque) };
        let t = t.size().to_f64();
        let (ex, ey) = (dst.size.w as f64 / src.size.w.max(0.01), dst.size.h as f64 / src.size.h.max(0.01));
        let o = dst.loc - self.ventana.loc;
        f.override_default_tex_program(self.prog.clone(), vec![
            Uniform::new("lleva", [(t.w * ex) as f32, (t.h * ey) as f32, (o.x as f64 - src.loc.x * ex) as f32, (o.y as f64 - src.loc.y * ey) as f32]),
            Uniform::new("ventana", [self.ventana.size.w as f32, self.ventana.size.h as f32]), Uniform::new("radio", self.radio), Uniform::new("linea", self.linea)]);
        let r = RenderElement::<GlesRenderer>::draw(&self.dentro, f, src, dst, damage, opaque);
        f.clear_tex_program_override();
        r
    }
    // recortada no puede ir directa a un plano de la pantalla
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> { None }
}

/// Lo que se ve a través de una ventana de cristal: el fondo desenfocado, recortado por su borde redondo
#[derive(Debug)]
pub struct Cristal { dentro: MemoryRenderBufferRenderElement<GlesRenderer>, prog: Option<GlesTexProgram>, imagen: (f64, f64), ventana: Rectangle<i32, Physical>, radio: f32 }
impl Cristal { pub fn new(r: &mut GlesRenderer, dentro: MemoryRenderBufferRenderElement<GlesRenderer>, imagen: (f64, f64), ventana: Rectangle<i32, Physical>, radio: f32) -> Self { Cristal { dentro, prog: programas(r).map(|p| p.tex), imagen, ventana, radio } } }
impl Element for Cristal {
    fn id(&self) -> &Id { self.dentro.id() }
    fn current_commit(&self) -> CommitCounter { self.dentro.current_commit() }
    fn geometry(&self, s: Scale<f64>) -> Rectangle<i32, Physical> { self.dentro.geometry(s) }
    fn src(&self) -> Rectangle<f64, Buffer> { self.dentro.src() }
    fn damage_since(&self, s: Scale<f64>, c: Option<CommitCounter>) -> DamageSet<i32, Physical> { self.dentro.damage_since(s, c) }
    /// Tapa del todo lo de detrás, menos en las esquinas: así la gráfica no pinta dos veces el mismo sitio
    fn opaque_regions(&self, s: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.dentro.alpha() < 1.0 || self.prog.is_none() { return OpaqueRegions::default(); }
        let (o, v, r) = (self.geometry(s).loc, self.ventana, self.radio.ceil() as i32 + 1); let g = Rectangle::from_size(self.geometry(s).size); let (w, h) = (v.size.w, v.size.h);
        if w <= 2 * r || h <= 2 * r { return OpaqueRegions::default(); }
        [Rectangle::new((r, 0).into(), (w - 2 * r, h).into()), Rectangle::new((0, r).into(), (r, h - 2 * r).into()), Rectangle::new((w - r, r).into(), (r, h - 2 * r).into())]
            .into_iter().filter_map(|mut q: Rectangle<i32, Physical>| { q.loc += v.loc - o; q.intersection(g) }).collect()
    }
    fn alpha(&self) -> f32 { self.dentro.alpha() }
    fn kind(&self) -> Kind { Kind::Unspecified }
}
impl RenderElement<GlesRenderer> for Cristal {
    fn draw(&self, f: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>, damage: &[Rectangle<i32, Physical>], opaque: &[Rectangle<i32, Physical>]) -> Result<(), GlesError> {
        let (ex, ey) = (dst.size.w as f64 / src.size.w.max(0.01), dst.size.h as f64 / src.size.h.max(0.01)); let o = dst.loc - self.ventana.loc;
        if let Some(p) = &self.prog { f.override_default_tex_program(p.clone(), vec![
            Uniform::new("lleva", [(self.imagen.0 * ex) as f32, (self.imagen.1 * ey) as f32, (o.x as f64 - src.loc.x * ex) as f32, (o.y as f64 - src.loc.y * ey) as f32]),
            Uniform::new("ventana", [self.ventana.size.w as f32, self.ventana.size.h as f32]), Uniform::new("radio", self.radio), Uniform::new("linea", [0f32; 4])]); }
        let r = RenderElement::<GlesRenderer>::draw(&self.dentro, f, src, dst, damage, opaque);
        if self.prog.is_some() { f.clear_tex_program_override(); }
        r
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> { None }
}

/// Sombra de una ventana
#[derive(Debug)]
pub struct Sombra { prog: GlesPixelProgram, id: Id, commit: CommitCounter, area: Rectangle<i32, Physical>, margen: f32, escala: f32, radio: f32, fuerza: f32, alpha: f32 }
impl Sombra {
    /// `delante`: la ventana con el foco da más sombra
    pub fn new(r: &mut GlesRenderer, id: Id, ventana: Rectangle<i32, Physical>, radio: f32, escala: f32, delante: bool, oscuro: bool, alpha: f32) -> Option<Self> {
        let m = ((if delante { 60.0 } else { 34.0 }) * escala).round() as i32;
        let mut commit = CommitCounter::default(); if delante { commit.increment(); } if oscuro { commit.increment(); commit.increment(); }
        Some(Sombra { prog: programas(r)?.sombra, id, commit, area: Rectangle::new((ventana.loc.x - m, ventana.loc.y - m).into(), (ventana.size.w + 2 * m, ventana.size.h + 2 * m).into()), margen: m as f32, escala, radio, fuerza: match (oscuro, delante) { (false, true) => 0.26, (false, false) => 0.15, (true, true) => 0.70, _ => 0.45 }, alpha })
    }
}
impl Element for Sombra {
    fn id(&self) -> &Id { &self.id }
    fn current_commit(&self) -> CommitCounter { self.commit }
    fn src(&self) -> Rectangle<f64, Buffer> { Rectangle::from_size((self.area.size.w as f64, self.area.size.h as f64).into()) }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> { self.area }
    fn alpha(&self) -> f32 { self.alpha }
    fn kind(&self) -> Kind { Kind::Unspecified }
}
impl RenderElement<GlesRenderer> for Sombra {
    fn draw(&self, f: &mut GlesFrame<'_, '_>, src: Rectangle<f64, Buffer>, dst: Rectangle<i32, Physical>, damage: &[Rectangle<i32, Physical>], _: &[Rectangle<i32, Physical>]) -> Result<(), GlesError> {
        let k = self.margen / 60.0; let _ = self.escala;
        let size: Size<i32, Buffer> = (self.area.size.w, self.area.size.h).into();
        // debajo de la ventana no se ve: ni se calcula
        let (m, r) = (self.margen as i32, self.radio.ceil() as i32); let (w, h) = (self.area.size.w - 2 * m, self.area.size.h - 2 * m);
        let dentro = [Rectangle::new((m + r, m).into(), ((w - 2 * r).max(0), h).into()), Rectangle::new((m, m + r).into(), (w, (h - 2 * r).max(0)).into())];
        let damage = &Rectangle::subtract_rects_many(damage.iter().copied(), dentro)[..]; if damage.is_empty() { return Ok(()); }
        f.render_pixel_shader_to(&self.prog, src, dst, size, Some(damage), self.alpha, &[Uniform::new("margen", self.margen), Uniform::new("cae", 18.0 * k), Uniform::new("radio", self.radio), Uniform::new("ancho", 11.0 * k), Uniform::new("fuerza", self.fuerza)])
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> { None }
}
