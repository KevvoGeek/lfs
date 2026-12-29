//! Los colores de las apps de BuzzOS, de día y de noche: «cristal» en el escritorio y «tinta y miel» en el móvil.
//! La miel es solo para lo encendido, lo elegido y lo propio; el botón principal es de tinta.
//! El tema se elige en Ajustes → Aspecto y se comparte con el escritorio (~/.config/buzz-shell/theme)
use gpui::{rgb, rgba, Rgba};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
pub use crate::paleta::*;

pub const FONT: &str = "Figtree";
pub const MONO: &str = "DejaVu Sans Mono";

/// Fondo de la ventana, cartas encima de él y lo suave encima de las cartas
/// En el escritorio son translúcidos: detrás, buzz-shell pone el fondo de pantalla desenfocado (ver render.rs)
pub fn bg() -> Rgba { if siempre_noche() { velo(PIZARRA, 0.94) } else if movil() { rgb(p().fondo) } else { velo(p().fondo, if oscuro() { 0.74 } else { 0.56 }) } }
pub fn panel() -> Rgba { if movil() { rgb(p().carta) } else if oscuro() { velo(0xffffff, 0.075) } else { velo(0xffffff, 0.52) } }
pub fn panel_hi() -> Rgba { if movil() { rgb(p().suave) } else if oscuro() { velo(0xffffff, 0.10) } else { velo(p().tinta, 0.065) } }
pub fn border() -> Rgba { if movil() { rgb(p().linea) } else { velo(p().tinta, if oscuro() { 0.14 } else { 0.11 }) } }
/// Lo que flota por encima del contenido (menús, preguntas): casi opaco, para que se lea
pub fn flota() -> Rgba { if movil() { rgb(p().carta) } else { velo(p().carta, 0.975) } }
/// El fondo de la Terminal
pub const PIZARRA: u32 = 0x262d36;
/// Un color con transparencia (0–1)
pub fn velo(c: u32, a: f32) -> Rgba { Rgba { a, ..rgb(c) } }

/// En el móvil estos cuatro y la miel los pone él: texto, texto secundario, lo seleccionado y la barra de Copiar y Pegar
static COLORS: [AtomicU32; 4] = [const { AtomicU32::new(0) }, const { AtomicU32::new(0) }, const { AtomicU32::new(0) }, const { AtomicU32::new(0) }];
static ACCENT: AtomicU32 = AtomicU32::new(0);
static MOVIL: AtomicBool = AtomicBool::new(false);
pub fn set_colors(c: [u32; 4]) { for (a, b) in COLORS.iter().zip(c) { a.store(b, Relaxed); } MOVIL.store(true, Relaxed); }
pub fn set_accent(c: u32) { ACCENT.store(c, Relaxed); }
fn puesto() -> bool { MOVIL.load(Relaxed) }
fn color(i: usize, o: u32) -> Rgba { rgb(if puesto() { COLORS[i].load(Relaxed) } else { o }) }
pub fn text() -> Rgba { color(0, p().tinta) }
pub fn muted() -> Rgba { color(1, p().gris) }
/// Lo seleccionado en los textos
pub fn selection() -> Rgba { if movil() { color(2, if oscuro() { 0x5c4a1c } else { 0xffe08f }) } else { velo(p().miel, if oscuro() { 0.38 } else { 0.5 }) } }
pub fn bar() -> Rgba { color(3, p().carta) }
/// En los textos largos: la pista y lo seleccionado
pub fn hint() -> Rgba { if puesto() { muted() } else { rgb(p().tenue) } }
pub fn area_selection() -> Rgba { selection() }

pub fn accent_hex() -> u32 { match ACCENT.load(Relaxed) { 0 => p().miel, c => c } }
/// Miel: para rellenos. Para letras y dibujos sobre el fondo, `accent_text`
pub fn accent() -> Rgba { rgb(accent_hex()) }
pub fn accent_hover() -> Rgba { rgb(mix(accent_hex(), if oscuro() { 0xffffff } else { 0x000000 }, 0.07)) }
pub fn accent_dim() -> Rgba { if movil() { rgb(p().mielt) } else { velo(p().miel, if oscuro() { 0.26 } else { 0.42 }) } }
pub fn accent_text() -> Rgba { rgb(p().ojo) }
/// Texto sobre la miel
pub fn on_accent() -> Rgba { rgb(p().sobre) }
/// El botón principal, de tinta
pub fn button() -> Rgba { rgb(p().boton) }
pub fn button_hover() -> Rgba { rgb(mix(p().boton, p().enboton, 0.14)) }
pub fn on_button() -> Rgba { rgb(p().enboton) }
pub fn ok() -> Rgba { rgb(p().bien) }
pub fn ok_dim() -> Rgba { rgb(p().bient) }
pub fn info() -> Rgba { rgb(p().cielo) }
pub fn danger() -> Rgba { rgb(p().mal) }
pub fn danger_dim() -> Rgba { rgb(p().malt) }
/// Velo de tinta muy suave (0–255), para lo que está bajo el ratón
pub fn veil(a: u32) -> Rgba { rgba(p().tinta << 8 | a.min(255)) }

/// Los colores de un tono, para las apps
pub trait TonoGpui { fn bg(self) -> Rgba; fn fg(self) -> Rgba; }
impl TonoGpui for Tono { fn bg(self) -> Rgba { rgb(self.da().0) } fn fg(self) -> Rgba { rgb(self.da().1) } }
