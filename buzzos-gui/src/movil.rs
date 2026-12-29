//! Lo que cambia en BuzzOS Mobile: allí no hay teclado físico y el de pantalla sale cuando la app dice que hay un campo de texto
use gpui::{App, Bounds, FocusHandle, InputHandler, Pixels, UTF16Selection, Window};
use std::{ops::Range, sync::OnceLock};

/// ¿Estamos en el móvil? Lo dice su interfaz al abrir la app
pub fn si() -> bool { static S: OnceLock<bool> = OnceLock::new(); *S.get_or_init(|| std::env::var_os("BUZZ_MOVIL").is_some()) }

/// Al pintar un campo de texto: mientras tenga el foco, el teclado de pantalla está a la vista. Lo escrito llega como pulsaciones
pub fn escribe_aqui(foco: &FocusHandle, w: &mut Window, cx: &mut App) { if si() { w.handle_input(foco, Campo, cx); } }

struct Campo;
impl InputHandler for Campo {
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut App) -> Option<UTF16Selection> { None }
    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> { None }
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut App) -> Option<String> { None }
    // la pulsación ya la ha recibido el campo
    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: &mut Window, _: &mut App) {}
    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, _: &str, _: Option<Range<usize>>, _: &mut Window, _: &mut App) {}
    fn unmark_text(&mut self, _: &mut Window, _: &mut App) {}
    fn bounds_for_range(&mut self, _: Range<usize>, _: &mut Window, _: &mut App) -> Option<Bounds<Pixels>> { None }
    fn character_index_for_point(&mut self, _: gpui::Point<Pixels>, _: &mut Window, _: &mut App) -> Option<usize> { None }
    fn accepts_text_input(&mut self, _: &mut Window, _: &mut App) -> bool { true }
}
