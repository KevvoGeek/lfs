//! Las piezas de las apps de BuzzOS («cristal» en el escritorio, «tinta y miel» en el móvil): cabecera con los botones de la ventana, menú lateral, cartas,
//! interruptores, avisos, menús… Los dibujos de línea (assets/glyphs) son originales de BuzzOS y se tiñen con el color del texto.
use crate::{theme::{self, TonoGpui}, SearchField};
use gpui::{div, prelude::*, px, svg, Div, FontWeight, Rgba, SharedString, Stateful, Window};
use std::borrow::Cow;
use crate::movil::si as movil;
/// Una medida del escritorio y la que lleva el móvil
fn me(pc: f32, m: f32) -> gpui::Pixels { px(if movil() { m } else { pc }) }

use crate::glifos::GLYPHS;

/// Fuente de recursos de GPUI con los iconos de línea incrustados (rutas «glyphs/NOMBRE.svg»)
pub struct Glyphs;
impl gpui::AssetSource for Glyphs {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        // «iconos/NOMBRE/TONO/LADO.svg»: los iconos en color, dibujados al tamaño que se pide
        if let Some(r) = path.strip_prefix("iconos/") {
            let mut v = r.trim_end_matches(".svg").split('/'); let (n, t, l) = (v.next().unwrap_or(""), v.next().and_then(|t| t.parse::<usize>().ok()).unwrap_or(0), v.next().and_then(|l| l.parse().ok()).unwrap_or(64));
            let t = theme::TONOS[t.min(5)]; return Ok(Some(Cow::Owned(crate::iconos::svg(n, t, l).into_bytes())));
        }
        if path == "marca.svg" { return Ok(Some(Cow::Borrowed(crate::iconos::MARCA.as_bytes()))); }
        let name = path.trim_start_matches("glyphs/").trim_end_matches(".svg");
        Ok(GLYPHS.iter().find(|(n, _)| *n == name).map(|(_, b)| Cow::Borrowed(*b)))
    }
    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(GLYPHS.iter().map(|(n, _)| SharedString::from(format!("glyphs/{n}.svg"))).collect())
    }
}

// ---------------------------------------------------------------- colores
/// Velo de lo que está bajo el ratón, y el de lo pulsado o elegido
pub fn subtle() -> Rgba { theme::veil(0x0e) }
pub fn subtle_strong() -> Rgba { theme::veil(0x18) }
/// Trazo de separadores y bordes de controles
pub fn stroke() -> Rgba { theme::veil(0x1c) }
/// Fondo de las cartas
pub fn card_bg() -> Rgba { theme::panel() }
/// Capa del contenido (la zona principal de una app con menú a la izquierda)
pub fn layer() -> Rgba { theme::panel() }
pub fn text2() -> Rgba { theme::muted() }
pub fn text3() -> Rgba { theme::hint() }

/// Radios: controles, cartas y paneles
pub const R_CONTROL: f32 = 9.; pub const R_CARTA: f32 = 20.;
/// Alto de la cabecera de las ventanas y el hueco que ocupan a la derecha sus botones
pub const CABECERA: f32 = 58.; pub const BOTONES: f32 = 130.;

/// Lo que se pulsa no arrastra la ventana aunque esté en la cabecera. En el móvil no se toca: allí el dedo desliza la lista desde cualquier sitio
pub trait Suelto: Sized { fn suelto(self) -> Self; }
impl<T: gpui::InteractiveElement> Suelto for T { fn suelto(self) -> Self { if crate::movil::si() { self } else { self.block_mouse_except_scroll() } } }

/// Icono de línea teñido
pub fn glyph(name: &str, size: f32) -> gpui::Svg {
    svg().path(SharedString::from(format!("glyphs/{name}.svg"))).size(px(size)).flex_none().text_color(theme::text())
}
/// Icono en color, como los del muelle. En el móvil, el dibujo dentro de su cuadro de tono suave
pub fn tile(name: &str, tono: theme::Tono, size: f32) -> Div {
    if !movil() { let t = theme::TONOS.iter().position(|t| *t == tono).unwrap_or(0); return div().size(px(size)).flex_none().child(gpui::img(SharedString::from(format!("iconos/{name}/{t}/{}.svg", size.ceil() as u32))).size(px(size))); }
    let name = crate::iconos::trazo(name);
    div().size(px(size)).flex_none().rounded(px(size * 0.34)).bg(tono.bg()).flex().items_center().justify_center().child(glyph(name, size * 0.5).text_color(tono.fg()))
}

/// Cabecera de la ventana: título grande y, a la derecha, el hueco de los botones. Lo que se añada va detrás del título
pub fn cabecera(titulo: impl Into<SharedString>) -> Div {
    div().h(px(CABECERA)).flex_none().flex().items_center().gap_2().pl(me(20., 24.)).pr(px(BOTONES)).when(!movil(), |d| d.border_b_1().border_color(theme::border()))
        .child(div().flex_none().mr_2().text_size(me(18., 21.)).font_weight(if movil() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(titulo.into()))
}
/// La tira de arriba de la ventana, de lado a lado: flechas o título, lo que haga falta, y el hueco de los botones
pub fn barra() -> Div { div().h(px(CABECERA)).w_full().flex_none().flex().items_center().gap(px(6.)).pl(px(14.)).pr(px(BOTONES)).border_b_1().border_color(theme::border()) }
/// El título en la tira de arriba
pub fn nombre(t: impl Into<SharedString>) -> Div { div().min_w_0().px(px(6.)).truncate().text_size(px(17.)).font_weight(FontWeight::MEDIUM).child(t.into()) }
/// Empuja a la derecha lo que venga detrás
pub fn hueco() -> Div { div().flex_1().min_w(px(8.)) }
/// Lo que queda a la derecha del lateral: se desliza entera
pub fn pagina(id: &'static str) -> Stateful<Div> { div().id(id).flex_1().min_w_0().min_h_0().overflow_y_scroll().flex().flex_col().px(px(24.)).pt(px(18.)).pb(px(24.)) }
/// Columna centrada, para las ventanas de una sola página: que en grande no se estire de lado a lado
pub fn columna() -> Div { div().w_full().max_w(px(760.)).mx_auto().flex().flex_col() }
/// Encabezado de una lista con columnas
pub fn columnas() -> Div { div().h(px(34.)).flex_none().flex().items_center().text_xs().text_color(text2()).border_b_1().border_color(theme::border()) }
/// Fila de una lista puesta directamente sobre el cristal
pub fn renglon(id: impl Into<gpui::ElementId>, alto: f32, elegido: bool) -> Stateful<Div> {
    div().id(id).w_full().h(px(alto)).flex_none().flex().items_center().px(px(12.)).rounded(px(R_CONTROL)).text_sm().cursor_pointer().map(|d| if elegido { d.bg(theme::accent_dim()) } else { d.hover(|s| s.bg(subtle())) })
}
/// Cuando no hay nada que enseñar: dibujo grande, una frase y, si hace falta, cómo empezar
pub fn vacio(icon: &str, tono: theme::Tono, t: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
    let s: SharedString = sub.into();
    div().flex_1().flex().flex_col().items_center().justify_center().gap(px(10.)).p(px(24.)).child(tile(icon, tono, 72.)).child(div().mt_1().font_weight(FontWeight::MEDIUM).child(t.into()))
        .when(!s.is_empty(), |d| d.child(div().max_w(px(420.)).text_center().text_sm().text_color(text2()).child(s)))
}

/// Los tres botones de la ventana. Los pone solos `run_app`
pub fn botones(maximizada: bool) -> Div {
    let b = |id: &'static str, icon: &str| div().id(id).size(px(32.)).rounded(px(8.)).flex().items_center().justify_center().cursor_pointer()
        .hover(|s| s.bg(theme::veil(0x1a))).child(glyph(icon, 15.));
    div().absolute().top(px(13.)).right(px(12.)).flex().gap(px(4.)).occlude()
        .child(b("v-min", "win-min").on_click(|_, w, _| w.minimize_window()))
        .child(b("v-max", if maximizada { "win-restore" } else { "win-max" }).on_click(|_, w, _| w.zoom_window()))
        .child(b("v-cerrar", "close").hover(|s| s.bg(theme::danger_dim())).on_click(|_, w, cx| cierra(w, cx)))
}
/// Lo mismo que cerrar desde el muelle: la app puede preguntar antes
pub fn cierra(w: &mut Window, cx: &mut gpui::App) { w.close_requested(cx); }
/// Menú lateral de una app
pub fn lateral(ancho: f32) -> Div { div().w(px(ancho)).flex_none().h_full().flex().flex_col().gap(px(2.)).p(px(12.)).when(!movil(), |d| d.border_r_1().border_color(theme::border())) }

/// Botón de la barra de órdenes (icono y, si se da, texto)
pub fn command(id: impl Into<gpui::ElementId>, icon: &str, label: Option<&str>) -> Stateful<Div> {
    let d = div().id(id).suelto().h(px(34.)).flex().flex_none().items_center().gap_2().rounded(px(R_CONTROL)).cursor_pointer().text_sm()
        .hover(|s| s.bg(subtle())).active(|s| s.bg(subtle_strong()))
        .child(glyph(icon, 17.));
    match label { Some(l) => d.px(px(11.)).child(l.to_string()), None => d.w(px(36.)).justify_center() }
}

/// Separador vertical de la barra de órdenes
pub fn vsep() -> Div { div().w(px(1.)).h(px(20.)).mx_1().flex_none().bg(stroke()) }
/// Separador horizontal
pub fn hsep() -> Div { div().h(px(1.)).w_full().my_1().bg(theme::border()) }

/// Elemento del menú lateral: lo elegido, en miel suave
pub fn nav_item(id: impl Into<gpui::ElementId>, icon: impl IntoElement, label: impl Into<SharedString>, selected: bool) -> Stateful<Div> {
    div().id(id).suelto().relative().h(px(40.)).flex().flex_none().items_center().gap_3().px(me(11., 13.)).rounded(me(10., 14.)).cursor_pointer().text_sm()
        .map(|d| if selected { d.bg(if movil() { theme::accent_dim() } else { theme::veil(0x17) }).font_weight(FontWeight::MEDIUM) } else { d.hover(|s| s.bg(subtle())) })
        .child(icon).map(|d| { let l: SharedString = label.into(); if l.is_empty() { d } else { d.child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(l)) } })
}

/// Interruptor
pub fn toggle(on: bool) -> Div {
    let d = div().w(px(46.)).h(px(28.)).flex_none().rounded_full().flex().items_center().px(px(4.));
    if on { d.bg(theme::accent()).justify_end().child(div().size(px(20.)).rounded_full().bg(if movil() { theme::on_accent() } else { gpui::rgb(0xffffff) })) }
    else { d.bg(if movil() { gpui::rgb(theme::mix(theme::p().suave, theme::p().tinta, 0.12)) } else { theme::veil(0x30) }).child(div().size(px(20.)).rounded_full().bg(if movil() { theme::panel() } else { gpui::rgb(if theme::oscuro() { 0xdfe4ea } else { 0xffffff }) })) }
}

/// Casilla
pub fn checkbox(on: bool) -> Div {
    let d = div().size(px(22.)).flex_none().rounded(px(7.)).flex().items_center().justify_center();
    if on { d.bg(theme::accent()).child(glyph("check", 14.).text_color(theme::on_accent())) } else { d.border_2().border_color(theme::veil(0x50)) }
}

/// Botón de opción
pub fn radio(on: bool) -> Div {
    let d = div().size(px(22.)).flex_none().rounded_full().flex().items_center().justify_center();
    if on { d.bg(theme::accent()).child(div().size(px(9.)).rounded_full().bg(theme::on_accent())) } else { d.border_2().border_color(theme::veil(0x50)) }
}

/// El canto iluminado de lo que es de cristal
pub fn canto() -> Rgba { theme::velo(0xffffff, if theme::oscuro() { 0.07 } else { 0.6 }) }
/// Carta
pub fn card() -> Div { div().flex().flex_col().rounded(me(14., R_CARTA)).bg(card_bg()).when(!movil(), |d| d.border_1().border_color(canto())) }

/// Fila de Ajustes: icono, título, descripción y control a la derecha
pub fn setting_row(icon: &str, title: impl Into<SharedString>, desc: Option<String>, control: impl IntoElement) -> Div {
    let m = crate::movil::si();
    card().flex_row().items_center().gap_4().when(m, |d| d.flex_wrap().gap_3()).px_5().py_3().min_h(px(68.))
        .child(glyph(icon, 20.).text_color(theme::muted()))
        .child(div().flex().flex_col().flex_1().min_w_0().when(m, |d| d.min_w(px(170.))).gap(px(2.))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title.into()))
            .when_some(desc, |d, t| d.child(div().text_xs().text_color(text2()).child(t))))
        .child(control)
}

/// Fila dentro de un `grupo`: dibujo, título, explicación y control
pub fn fila(icon: &str, title: impl Into<SharedString>, desc: Option<String>, control: impl IntoElement) -> Div {
    div().flex().items_center().gap_4().px_5().py_3().min_h(px(66.))
        .child(glyph(icon, 20.).text_color(theme::muted()))
        .child(div().flex().flex_col().flex_1().min_w_0().gap(px(2.))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title.into()))
            .when_some(desc, |d, t| d.child(div().text_xs().text_color(text2()).child(t))))
        .child(control)
}
/// Una carta con varias filas, separadas por una línea fina
pub fn grupo(filas: Vec<gpui::AnyElement>) -> Div {
    card().children(filas.into_iter().enumerate().map(|(i, f)| div().flex().flex_col().when(i > 0, |d| d.child(div().h(px(1.)).mx(px(18.)).bg(theme::border()))).child(f)))
}

/// Título de página con migas: «Sistema › Información»
pub fn page_title(parts: &[&str]) -> Div {
    let n = parts.len();
    div().flex().items_center().gap_2().mb_4().px(px(6.)).text_size(me(20., 29.)).font_weight(if movil() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
        .children(parts.iter().enumerate().map(move |(i, p)| {
            let last = i + 1 == n;
            div().flex().items_center().gap_2()
                .child(div().text_color(if last { theme::text() } else { text2() }).child(p.to_string()))
                .when(!last, |d| d.child(glyph("chevron-right", 18.).text_color(text2())))
        }))
}

/// Título de una sección dentro de una página
pub fn section(t: impl Into<SharedString>) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).text_color(text2()).mt_5().mb_2().px_1().child(t.into())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Severity { Info, Success, Error }

/// Barra de aviso
pub fn info_bar(kind: Severity, text: impl Into<SharedString>) -> Div {
    let (bg, fg, icon) = match kind {
        Severity::Success => (theme::ok_dim(), theme::ok(), "check"),
        Severity::Error => (theme::danger_dim(), theme::danger(), "info"),
        Severity::Info => (if movil() { theme::panel() } else { theme::panel_hi() }, theme::text(), "info"),
    };
    div().flex().items_center().gap_3().px_4().py(px(11.)).rounded(me(12., 16.)).bg(bg).text_sm().text_color(fg)
        .child(glyph(icon, 18.).text_color(fg)).child(div().flex_1().min_w_0().child(text.into()))
}

/// Cuadro de búsqueda, con la lupa a la derecha
pub fn search_box(field: &SearchField, window: &Window) -> Div {
    div().relative().flex_none().w(px(field.width)).child(field.render(window))
        .child(div().absolute().right(px(12.)).top(px(10.)).child(glyph("search", 15.).text_color(text2())))
}

/// Fondo de los campos donde se escribe
pub fn campo() -> Rgba { theme::velo(0xffffff, if theme::oscuro() { 0.09 } else { 0.68 }) }
/// Buscador en pastilla blanca, para la cabecera
pub fn buscador(field: &SearchField, window: &Window) -> Div {
    div().suelto().map(|d| if movil() { d.flex_1().min_w_0().h(px(38.)).bg(theme::panel()) } else { d.w(px(220.)).flex_shrink(1.).min_w(px(96.)).h(px(35.)).bg(campo()).border_1().border_color(canto()) }).px(px(14.)).rounded_full().flex().items_center().gap_3().text_sm()
        .child(glyph("search", 16.).text_color(text2())).child(field.inline(window).flex_1().min_w_0())
}
/// Botón de la cabecera: solo el dibujo (en el móvil, sobre un cuadro blanco)
pub fn redondo(id: impl Into<gpui::ElementId>, icon: &str, activo: bool) -> Stateful<Div> {
    div().id(id).suelto().size(me(34., 38.)).flex_none().rounded(me(9., 14.)).when(movil(), |d| d.bg(theme::panel())).flex().items_center().justify_center().cursor_pointer().hover(|s| s.bg(if movil() { theme::border() } else { theme::veil(0x14) }))
        .child(glyph(icon, 17.).text_color(if activo { theme::text() } else { theme::veil(0x50) }))
}
/// Botón principal en pastilla, con su dibujo
pub fn pastilla(id: impl Into<gpui::ElementId>, icon: &str, label: impl Into<SharedString>) -> Stateful<Div> {
    div().id(id).suelto().h(me(36., 40.)).px(me(15., 18.)).flex().flex_none().items_center().gap_2().rounded(me(10., 40.)).bg(theme::button()).text_color(theme::on_button()).text_sm().font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(|s| s.bg(theme::button_hover()))
        .child(glyph(icon, 17.).text_color(theme::on_button())).child(label.into())
}
/// Nombre de un apartado del lateral
pub fn apartado(t: impl Into<SharedString>) -> Div { div().h(px(38.)).flex_none().flex().items_end().pb(px(6.)).px(me(11., 13.)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(text2()).child(t.into()) }

/// Fondo oscurecido que tapa la ventana mientras hay una pregunta delante
pub fn velo() -> Div { div().absolute().inset_0().occlude().bg(gpui::rgba(0x14171a66)).flex().items_center().justify_center() }
/// Carta de una pregunta, para poner dentro de `velo`
pub fn pregunta(ancho: f32, titulo: impl Into<SharedString>, texto: impl Into<SharedString>) -> Div {
    div().w(px(ancho)).max_w_full().rounded(me(18., 24.)).bg(theme::flota()).shadow_lg().p(px(24.)).flex().flex_col().gap(px(10.))
        .child(div().text_size(me(19., 21.)).font_weight(if movil() { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(titulo.into())).child(div().text_sm().text_color(text2()).child(texto.into()))
}
/// Fila de botones al pie de una pregunta
pub fn pie() -> Div { div().pt(px(12.)).flex().flex_wrap().justify_end().gap(px(8.)) }
/// Pestaña de la cabecera (editor y terminal)
pub fn pestana(id: impl Into<gpui::ElementId>, ancho: f32, activa: bool) -> Stateful<Div> {
    div().id(id).group("tab").w(px(ancho)).h(px(38.)).flex_none().flex().items_center().gap(px(8.)).pl(px(14.)).pr(px(7.)).rounded(me(10., 14.)).text_sm().overflow_hidden().cursor_pointer().occlude()
        .map(|d| if activa { d.bg(theme::panel()).font_weight(FontWeight::MEDIUM) } else { d.text_color(text2()).hover(|s| s.bg(subtle())) })
}

/// La zona principal de una app con lateral: en el escritorio, sin otro fondo encima del cristal
pub fn principal() -> Div { div().flex_1().min_w_0().h_full().flex().flex_col() }

/// Avatar genérico (silueta)
pub fn avatar(size: f32) -> Div {
    div().size(px(size)).flex_none().rounded_full().bg(theme::accent_dim()).flex().items_center().justify_center()
        .child(glyph("person", size * 0.5).text_color(theme::Tono::Miel.fg()))
}

/// Fondo según lo ocupado que está algo (0..1): cada vez más miel
pub fn heat(frac: f32) -> Rgba {
    let f = frac.clamp(0.0, 1.0);
    Rgba { a: if f < 0.01 { 0.0 } else { 0.14 + 0.6 * f }, ..theme::accent() }
}

// ------------------------------------------------------------ menú contextual (clic derecho)

/// Elemento de un menú contextual: `key` identifica la acción que recibe `pick`
#[derive(Clone)]
pub struct MenuEntry { pub key: &'static str, pub icon: &'static str, pub label: SharedString, pub shortcut: Option<&'static str>, pub sep: bool, pub enabled: bool, pub danger: bool }
pub fn entry(key: &'static str, icon: &'static str, label: impl Into<SharedString>) -> MenuEntry {
    MenuEntry { key, icon, label: label.into(), shortcut: None, sep: false, enabled: true, danger: false }
}
impl MenuEntry {
    /// línea separadora antes de este elemento
    pub fn sep(mut self) -> Self { self.sep = true; self }
    pub fn shortcut(mut self, s: &'static str) -> Self { self.shortcut = Some(s); self }
    pub fn enabled(mut self, on: bool) -> Self { self.enabled = on; self }
    pub fn danger(mut self) -> Self { self.danger = true; self }
}

/// Menú contextual en `pos` (coordenadas de la ventana). `pick(key)` al elegir un
/// elemento; `close` al pulsar fuera o al elegir. Se dibuja por encima de todo (deferred + anchored).
pub fn context_menu(pos: gpui::Point<gpui::Pixels>, entries: Vec<MenuEntry>,
                    pick: impl Fn(&'static str, &mut Window, &mut gpui::App) + 'static,
                    close: impl Fn(&mut Window, &mut gpui::App) + 'static) -> impl IntoElement {
    let pick = std::rc::Rc::new(pick);
    let close = std::rc::Rc::new(close);
    let out = close.clone();
    let rows: Vec<gpui::AnyElement> = entries.into_iter().enumerate().flat_map(|(i, e)| {
        let mut v: Vec<gpui::AnyElement> = vec![];
        if e.sep { v.push(div().h(px(1.)).mx(px(8.)).my(px(5.)).bg(theme::border()).into_any_element()); }
        let color = if !e.enabled { text3() } else if e.danger { theme::danger() } else { theme::text() };
        let (p, c, key) = (pick.clone(), close.clone(), e.key);
        v.push(div().id(("ctx-item", i)).h(px(36.)).flex().items_center().gap(px(12.)).px(px(12.)).rounded(me(8., 12.)).text_color(color)
            .when(e.enabled, |d| d.cursor_pointer().hover(|s| s.bg(subtle()))
                .on_click(move |_, w, cx| { c(w, cx); p(key, w, cx); }))
            .child(div().w(px(16.)).flex_none().when(!e.icon.is_empty(), |d| d.child(glyph(e.icon, 16.).text_color(color))))
            .child(div().flex_1().child(e.label.clone()))
            .when_some(e.shortcut, |d, s| d.child(div().pl(px(16.)).text_xs().text_color(text3()).child(s)))
            .into_any_element());
        v
    }).collect();
    gpui::deferred(gpui::anchored().position(pos).snap_to_window_with_margin(px(8.)).child(
        div().id("ctx-menu").occlude().min_w(px(240.)).max_w(px(380.)).p(px(6.)).rounded(me(14., 18.))
            .bg(theme::flota()).border_1().border_color(theme::border()).shadow_lg().flex().flex_col().text_sm()
            // pulsar fuera lo cierra (el clic derecho fuera abre otro menú en su lugar)
            .on_mouse_down_out(move |ev: &gpui::MouseDownEvent, w, cx| { if ev.button != gpui::MouseButton::Right { out(w, cx); } })
            .children(rows))).with_priority(10)
}

// ------------------------------------------------------------ deslizador

/// Deslizador (0.0–1.0). `on_change` al pulsar y al arrastrar; `on_release` al soltar
pub fn slider(id: impl Into<gpui::ElementId>, value: f32, width: f32, enabled: bool,
              on_change: impl Fn(f32, &mut Window, &mut gpui::App) + 'static) -> impl IntoElement {
    use std::{cell::Cell, rc::Rc};
    let v = value.clamp(0.0, 1.0);
    let bounds: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));
    let on_change = Rc::new(on_change);
    let frac = |b: &Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>>, x: gpui::Pixels| -> Option<f32> {
        let b = b.get()?;
        Some(((x - b.origin.x) / b.size.width).clamp(0.0, 1.0))
    };
    let (b1, b2, b3) = (bounds.clone(), bounds.clone(), bounds);
    let (c1, c2) = (on_change.clone(), on_change);
    let fill = if enabled { theme::accent() } else { text3() };
    div().id(id).suelto().w(px(width)).h(px(24.)).relative().when(enabled, |d| d.cursor_pointer())
        .child(gpui::canvas(move |b, _, _| b3.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
        .child(div().absolute().left_0().top(me(9., 8.)).h(me(6., 8.)).w_full().rounded_full().bg(theme::panel_hi()))
        .child(div().absolute().left_0().top(me(9., 8.)).h(me(6., 8.)).w(px((width * v).max(8.))).rounded_full().bg(fill))
        .child(div().absolute().left(px((width * v - 9.).clamp(0., (width - 18.).max(0.)))).top(px(3.)).size(px(18.)).rounded_full().map(|d| if movil() { d.bg(theme::text()) } else { d.bg(gpui::rgb(0xffffff)).border_1().border_color(theme::veil(0x28)).shadow_sm() }))
        .when(enabled, |d| d
            .on_mouse_down(gpui::MouseButton::Left, move |ev, w, cx| { if let Some(f) = frac(&b1, ev.position.x) { c1(f, w, cx); } })
            .on_mouse_move(move |ev, w, cx| {
                if ev.pressed_button == Some(gpui::MouseButton::Left) { if let Some(f) = frac(&b2, ev.position.x) { c2(f, w, cx); } }
            }))
}

/// Desplegable sencillo (botón con el valor y una flecha)
pub fn dropdown(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>, width: f32) -> Stateful<Div> {
    div().id(id).suelto().w(px(width)).h(px(38.)).pl_4().pr_3().flex().flex_none().items_center().justify_between().gap_2().rounded(px(R_CONTROL)).cursor_pointer()
        .bg(theme::panel_hi()).hover(|s| s.bg(theme::border())).text_sm()
        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label.into())).child(glyph("chevron-down", 14.).text_color(text2()))
}
