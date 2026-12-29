//! Seleccionar texto con el dedo, como en cualquier móvil: mantener pulsado coge la palabra, las dos asas la alargan
//! y encima sale la barra con Cortar, Copiar, Pegar y Seleccionar todo. En el escritorio nada de esto aparece
use crate::theme;
use gpui::{anchored, canvas, deferred, div, fill, point, prelude::*, px, rgba, size, AnyElement, App, Bounds, Corners, FontWeight, LongPressEvent, MouseButton, Pixels, Point, TouchDragEvent, TouchPhase, Window};
use std::{cell::Cell, rc::Rc};

/// Radio de la bola del asa, y lo lejos que puede caer el dedo
const R: f32 = 12.; const DEDO: f32 = 28.;
/// Un extremo de la selección: dónde acaba por abajo, y el alto de su línea
#[derive(Clone, Copy, Debug)]
pub struct Punta { pub x: f32, pub y: f32, pub alto: f32 }
/// Qué asa lleva el dedo (true: la del principio) y a cuánto estaba el dedo de la línea
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cogida { pub inicio: bool, dx: f32, dy: f32 }
pub type Mano = Rc<Cell<Option<Cogida>>>;

fn bola(p: Punta, inicio: bool) -> (f32, f32) { (p.x + if inicio { -R } else { R }, p.y + R) }
/// Lo lejos que cae el dedo del asa: de la bola o del borde de lo elegido, que también se coge
fn lejos(p: Punta, inicio: bool, x: f32, y: f32) -> f32 { let (bx, by) = bola(p, inicio); let (ax, ay) = (p.x, p.y - p.alto); let (dx, dy) = (bx - ax, by - ay); let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1.)).clamp(0., 1.); (ax + dx * t - x).hypot(ay + dy * t - y) }
/// ¿Cae el dedo en un asa? Si están juntas, la más cercana
fn coge(a: Option<Punta>, z: Option<Punta>, x: f32, y: f32) -> Option<Cogida> {
    [(a, true), (z, false)].into_iter().filter_map(|(p, inicio)| { let p = p?; let d = lejos(p, inicio, x, y); (d <= DEDO).then_some((d, Cogida { inicio, dx: p.x - x, dy: p.y - p.alto / 2. - y })) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}
/// Las dos asas, por encima de todo. `puntas` se mira al pintar; `mueve` recibe el asa, el punto del texto y si es el último
pub fn asas(mano: Mano, puntas: impl Fn() -> (Option<Punta>, Option<Punta>) + 'static, mueve: impl Fn(bool, Option<Point<Pixels>>, &mut Window, &mut App) + 'static) -> impl IntoElement {
    deferred(anchored().position(point(px(0.), px(0.))).child(canvas(|_, _, _| (), move |_, _, w, _| {
        let (a, z) = puntas(); let c = theme::accent();
        for (p, inicio) in [(a, true), (z, false)] { if let Some(p) = p { let (bx, by) = bola(p, inicio); let r = px(R); let k = if inicio { Corners { top_left: r, top_right: px(0.), bottom_left: r, bottom_right: r } } else { Corners { top_left: px(0.), top_right: r, bottom_left: r, bottom_right: r } };
            w.paint_quad(fill(Bounds::new(point(px(bx - R), px(by - R)), size(px(R * 2.), px(R * 2.))), c).corner_radii(k)); } }
        // el dedo puede arrastrar enseguida o apoyarse un momento antes: lo segundo llega como pulsación larga, y también es el asa
        let lleva = Rc::new(move |fase: TouchPhase, desde: Point<Pixels>, en: Point<Pixels>, w: &mut Window, cx: &mut App| {
            if fase == TouchPhase::Started { let (x, y) = (f32::from(desde.x), f32::from(desde.y)); if let Some(k) = coge(a, z, x, y) { mano.set(Some(k)); w.prevent_default(); cx.stop_propagation(); mueve(k.inicio, Some(en + point(px(k.dx), px(k.dy))), w, cx); } return; }
            let Some(k) = mano.get() else { return }; cx.stop_propagation(); if matches!(fase, TouchPhase::Ended | TouchPhase::Cancelled) { mano.set(None); mueve(k.inicio, None, w, cx); } else { mueve(k.inicio, Some(en + point(px(k.dx), px(k.dy))), w, cx); } });
        let l = lleva.clone(); w.on_mouse_event(move |e: &LongPressEvent, f, w, cx| if f.bubble() { l(e.phase, e.start_position, e.position, w, cx) });
        w.on_mouse_event(move |e: &TouchDragEvent, f, w, cx| if f.bubble() { lleva(e.phase, e.start_position, e.position, w, cx) });
    }).size(px(1.)))).with_priority(2)
}
/// Pulsación larga dentro de `b`: empieza, se mueve y acaba. Se llama al pintar
/// `mia` tiene que durar de un fotograma a otro: dice si la pulsación en marcha es de este campo
pub fn al_mantener(b: Bounds<Pixels>, mia: Rc<Cell<bool>>, w: &mut Window, f: impl Fn(TouchPhase, Point<Pixels>, &mut Window, &mut App) + 'static) {
    let visible = b.intersect(&w.content_mask().bounds);
    w.on_mouse_event(move |e: &LongPressEvent, fase, w, cx| { if !fase.bubble() { return; }
        if e.phase == TouchPhase::Started { mia.set(false); if w.default_prevented() || !visible.contains(&e.start_position) { return; } mia.set(true); w.prevent_default(); cx.stop_propagation(); } else if !mia.get() { return; } else { cx.stop_propagation(); }
        if matches!(e.phase, TouchPhase::Ended | TouchPhase::Cancelled) { mia.set(false); } f(e.phase, e.position, w, cx); });
}
/// Si el dedo cae en un hueco, la palabra de al lado: antes la de la izquierda
pub fn a_palabra(t: &str, i: usize) -> usize {
    let hueco = |c: Option<char>| c.is_none_or(char::is_whitespace); if !hueco(t[i..].chars().next()) { return i; }
    if let Some(c) = t[..i].chars().next_back().filter(|c| !c.is_whitespace()) { return i - c.len_utf8(); }
    t[i..].char_indices().find(|x| !x.1.is_whitespace()).map(|x| i + x.0).or_else(|| t[..i].char_indices().rev().find(|x| !x.1.is_whitespace()).map(|x| x.0)).unwrap_or(i)
}
/// ¿Está cerca del campo, donde salen la barra y las asas?
pub fn cerca(b: Bounds<Pixels>, p: Point<Pixels>) -> bool { let y = f32::from(p.y); y > f32::from(b.origin.y) - 64. && y < f32::from(b.origin.y + b.size.height) + 84. }
/// La barra flotante. `arriba` y `abajo`: el alto que ocupa lo seleccionado en la ventana
pub fn barra(x: f32, arriba: f32, abajo: f32, hay: bool, texto: bool, secreto: bool, haz: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> AnyElement {
    let haz = Rc::new(haz); let v = [("cut", "Cortar", hay && !secreto), ("copy", "Copiar", hay && !secreto), ("paste", "Pegar", true), ("all", "Seleccionar todo", texto)]; let ancho = v.iter().filter(|b| b.2).map(|b| b.1.chars().count() as f32 * 7.7 + 24.).sum::<f32>() + 8.; let y = if arriba > 64. { arriba - 58. } else { abajo + 2. * R + 14. };
    deferred(anchored().position(point(px((x - ancho / 2.).max(8.)), px(y))).snap_to_window_with_margin(px(8.)).child(div().id("barra-texto").occlude().h(px(46.)).px(px(4.)).rounded_full().bg(theme::bar()).border_1().border_color(rgba(0x8080801f)).shadow_lg().flex().items_center().whitespace_nowrap().text_size(px(14.5)).font_weight(FontWeight::MEDIUM).text_color(theme::text()).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(v.into_iter().filter(|b| b.2).map(|(k, t, _)| { let haz = haz.clone(); div().id(k).h(px(38.)).px(px(12.)).rounded_full().flex().items_center().active(|s| s.bg(rgba(0x80808040))).child(t).on_click(move |_, w, cx| haz(k, w, cx)) })))).with_priority(3).into_any_element()
}
#[cfg(test)] #[test]
fn que_asa() {
    let t = "uno  día "; assert_eq!([0, 3, 4, 5, t.len()].map(|i| a_palabra(t, i)), [0, 2, 5, 5, t.len() - 2]); assert_eq!((a_palabra("", 0), a_palabra("  ", 1)), (0, 1));
    let p = |x| Some(Punta { x, y: 100., alto: 20. }); let k = coge(p(50.), p(90.), 38., 112.).unwrap(); assert!(k.inicio && (k.dx, k.dy) == (12., -22.)); assert!(!coge(p(50.), p(90.), 101., 108.).unwrap().inicio);
    // con una sola letra elegida las bolas se separan, cada una hacia su lado
    assert!(!coge(p(50.), p(56.), 66., 110.).unwrap().inicio); assert!(coge(p(50.), p(56.), 40., 110.).unwrap().inicio); assert_eq!(coge(p(50.), p(90.), 200., 110.), None); assert_eq!(coge(None, None, 0., 0.), None);
    // el borde de lo elegido también se coge; lejos, por arriba o en medio de una selección ancha, no
    assert!(!coge(p(50.), p(190.), 192., 88.).unwrap().inicio); assert!(coge(p(50.), p(190.), 46., 84.).unwrap().inicio); assert_eq!(coge(p(50.), p(190.), 120., 90.), None); assert_eq!(coge(p(50.), p(190.), 190., 40.), None);
}
