//! Campo de texto de una línea: cursor que parpadea, selección con ratón y teclado, portapapeles, deshacer y menú contextual.
//! Quien lo usa solo guarda el campo, lo dibuja con `render` y le pasa las teclas con `key`
use crate::{fluent, theme};
use gpui::{canvas, div, fill, point, prelude::*, px, size, App, Bounds, Context, Div, FocusHandle, KeyDownEvent, Keystroke, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, ShapedLine, TextRun, Window};
use std::{cell::RefCell, ops::Range, rc::Rc, time::{Duration, Instant}};

const BLINK: u128 = 530;

/// Lo que cambia sin que cambie el texto. Las posiciones son bytes del texto
struct State {
    cur: usize, anchor: usize,
    /// el texto que se conocía: si el dueño lo cambia por su cuenta, el cursor va al final
    seen: String,
    undo: Vec<(String, usize)>, undoing: bool,
    menu: Option<Point<Pixels>>,
    bounds: Bounds<Pixels>, line: Option<ShapedLine>, scroll: f32,
    drag: bool,
    /// el teclado es del campo y no de la lista de la ventana (se pulsó fuera o se bajó con las flechas)
    active: bool,
    since: Instant, timer: bool,
    /// con el dedo: la barra a la vista, el asa cogida, si la pulsación larga es de este campo y la palabra con la que empezó
    barra: bool, mano: crate::toque::Mano, larga: Rc<std::cell::Cell<bool>>, palabra: Option<Range<usize>>,
}

pub struct SearchField {
    pub text: String,
    pub focus: FocusHandle,
    pub placeholder: &'static str,
    /// Oculta el contenido (contraseñas)
    pub secret: bool,
    pub width: f32,
    /// vacío, deja pasar Ctrl+V a la ventana (en el explorador pega archivos)
    pub shared: bool,
    /// de la línea, para letras más grandes que las de siempre
    pub alto: f32,
    st: Rc<RefCell<State>>,
}

/// 0: espacio, 1: palabra, 2: signos
fn class(c: char) -> u8 { if c.is_whitespace() { 0 } else if c.is_alphanumeric() || c == '_' { 1 } else { 2 } }
/// Los acentos sueltos, variantes y uniones de emojis van pegados al carácter anterior
fn joined(c: char) -> bool { matches!(c as u32, 0x300..=0x36f | 0x200d | 0xfe00..=0xfe0f | 0x1f3fb..=0x1f3ff) }
fn prev(t: &str, i: usize) -> usize {
    let mut j = i;
    while let Some(c) = t[..j].chars().next_back() { j -= c.len_utf8(); if !joined(c) && !t[..j].ends_with('\u{200d}') { break; } }
    j
}
fn next(t: &str, i: usize) -> usize {
    let mut j = i + t[i..].chars().next().map_or(0, char::len_utf8);
    while let Some(c) = t[j..].chars().next() { if joined(c) || t[..j].ends_with('\u{200d}') { j += c.len_utf8(); } else { break; } }
    j
}
fn prev_word(t: &str, mut i: usize) -> usize {
    while let Some(c) = t[..i].chars().next_back().filter(|c| class(*c) == 0) { i -= c.len_utf8(); }
    let k = t[..i].chars().next_back().map(class);
    while let Some(c) = t[..i].chars().next_back().filter(|c| Some(class(*c)) == k) { i -= c.len_utf8(); }
    i
}
fn next_word(t: &str, mut i: usize) -> usize {
    let k = t[i..].chars().next().map(class);
    while let Some(c) = t[i..].chars().next().filter(|c| Some(class(*c)) == k) { i += c.len_utf8(); }
    while let Some(c) = t[i..].chars().next().filter(|c| class(*c) == 0) { i += c.len_utf8(); }
    i
}
fn word_at(t: &str, i: usize) -> Range<usize> {
    let Some(k) = t[i..].chars().next().or_else(|| t[..i].chars().next_back()).map(class) else { return 0..0 };
    let (mut a, mut z) = (i, i);
    while let Some(c) = t[..a].chars().next_back().filter(|c| class(*c) == k) { a -= c.len_utf8(); }
    while let Some(c) = t[z..].chars().next().filter(|c| class(*c) == k) { z += c.len_utf8(); }
    a..z
}

impl State {
    fn sync(&mut self, t: &str) { if self.seen != t { self.seen = t.into(); self.cur = t.len(); self.anchor = self.cur; self.scroll = 0.; self.barra = false; } }
    fn sel(&self) -> Range<usize> { self.cur.min(self.anchor)..self.cur.max(self.anchor) }
    fn go(&mut self, to: usize, extend: bool) { self.cur = to; if !extend { self.anchor = to; } self.since = Instant::now(); self.active = true; }
    /// Cambia la selección por `s` y devuelve el texto resultante
    fn put(&mut self, s: &str) -> String {
        if !std::mem::take(&mut self.undoing) { self.undo.push((self.seen.clone(), self.cur)); if self.undo.len() > 200 { self.undo.remove(0); } }
        self.barra = false; let r = self.sel(); let at = r.start + s.len(); self.seen.replace_range(r, s); self.go(at, false); self.seen.clone()
    }
    /// La pulsación larga: coge la palabra, y al arrastrar sigue por palabras
    fn mantiene(&mut self, i: usize, empieza: bool, secret: bool) {
        let w = if secret { 0..self.seen.len() } else { word_at(&self.seen, crate::toque::a_palabra(&self.seen, i)) }; if empieza { self.palabra = Some(w.clone()); self.go(w.start, false); self.go(w.end, true); return; }
        let Some(p) = self.palabra.clone() else { return }; if i < p.start { self.go(p.end, false); self.go(w.start, true); } else { self.go(p.start, false); self.go(w.end.max(p.end), true); }
    }
    /// Mueve un extremo; el otro se queda. Nunca deja la selección vacía
    fn estira(&mut self, inicio: bool, i: usize) { let r = self.sel(); let fijo = if inicio { r.end } else { r.start }; if i != fijo { self.go(fijo, false); self.go(i, true); } }
    /// Los extremos de lo seleccionado, en la ventana
    fn puntas(&self, secret: bool) -> (Option<crate::toque::Punta>, Option<crate::toque::Punta>) {
        let (r, Some(l)) = (self.sel(), &self.line) else { return (None, None) }; if r.is_empty() { return (None, None); } let b = self.bounds;
        let p = |i: usize| { let i = if secret { self.seen[..i].chars().count() * '•'.len_utf8() } else { i }; let x = f32::from(b.origin.x) + f32::from(l.x_for_index(i)) - self.scroll; (x >= f32::from(b.origin.x) - 2. && x <= f32::from(b.origin.x + b.size.width) + 2.).then_some(crate::toque::Punta { x, y: f32::from(b.origin.y + b.size.height), alto: f32::from(b.size.height) }) }; (p(r.start), p(r.end))
    }
    /// Posición del texto bajo el ratón
    fn at(&self, x: Pixels, secret: bool) -> usize {
        let Some(l) = &self.line else { return self.cur };
        let i = l.closest_index_for_x(x - self.bounds.origin.x + px(self.scroll));
        if self.seen.is_empty() { 0 } else if secret { self.seen.char_indices().nth(i / '•'.len_utf8()).map_or(self.seen.len(), |c| c.0) }
        else { let mut i = i.min(self.seen.len()); while !self.seen.is_char_boundary(i) { i -= 1; } i }
    }
}

fn press(key: &str, ch: Option<String>) -> Keystroke { Keystroke { modifiers: Default::default(), key: key.into(), key_char: ch } }
fn paste(w: &mut Window, cx: &mut App) {
    // una sola línea: los saltos de línea se convierten en espacios
    let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
    let t: String = t.trim_end_matches(['\n', '\r']).chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if !t.is_empty() { w.dispatch_keystroke(press("v", Some(t)), cx); }
}

impl SearchField {
    pub fn new<V>(placeholder: &'static str, cx: &mut Context<V>) -> Self {
        let st = State { cur: 0, anchor: 0, seen: String::new(), undo: vec![], undoing: false, menu: None, bounds: Default::default(), line: None, scroll: 0., drag: false, active: true, since: Instant::now(), timer: false, barra: false, mano: Default::default(), larga: Default::default(), palabra: None };
        SearchField { text: String::new(), focus: cx.focus_handle(), placeholder, secret: false, width: 260., shared: false, alto: 20., st: Rc::new(RefCell::new(st)) }
    }

    /// Deja seleccionada una parte del texto (por ejemplo, el nombre sin la extensión)
    pub fn select(&mut self, r: Range<usize>) {
        let mut s = self.st.borrow_mut(); s.sync(&self.text);
        if self.text.is_char_boundary(r.start) && self.text.is_char_boundary(r.end) { s.go(r.start, false); s.go(r.end, true); }
    }
    pub fn select_all(&mut self) { self.select(0..self.text.len()); }

    /// Las asas y la barra, con el campo en uso
    fn dedo(&self) -> impl IntoElement {
        let (st, st2, st3, secret, focus) = (self.st.clone(), self.st.clone(), self.st.clone(), self.secret, self.focus.clone()); let s = self.st.borrow(); let mano = s.mano.clone(); let (a, z) = s.puntas(secret); let (hay, texto, b) = (!s.sel().is_empty(), !s.seen.is_empty() && s.sel() != (0..s.seen.len()), s.bounds); let l = f32::from(b.origin.x);
        // a medias fuera de la vista, por el borde
        let cx0 = s.line.as_ref().map_or(l, |i| l + f32::from(i.x_for_index(if secret { 0 } else { s.cur })) - s.scroll); let (x0, x1) = (a.map_or(if hay { l } else { cx0 }, |p| p.x), z.map_or(if hay { l + f32::from(b.size.width) } else { cx0 }, |p| p.x));
        let ba = (s.barra && s.mano.get().is_none() && !s.larga.get()).then(|| crate::toque::barra((x0 + x1) / 2., f32::from(b.origin.y), f32::from(b.origin.y + b.size.height), hay, texto, secret, move |k, w, cx| {
            let sel = { let mut s = st3.borrow_mut(); s.barra = k == "all"; s.active = true; s.seen[s.sel()].to_string() }; focus.focus(w, cx);
            match k { "cut" | "copy" => { cx.write_to_clipboard(gpui::ClipboardItem::new_string(sel)); if k == "cut" { w.dispatch_keystroke(press("backspace", None), cx); } else { let mut s = st3.borrow_mut(); let f = s.sel().end; s.go(f, false); } } "paste" => paste(w, cx), _ => { let mut s = st3.borrow_mut(); let n = s.seen.len(); s.go(0, false); s.go(n, true); } } w.refresh(); }));
        let asas = hay.then(|| crate::toque::asas(mano, move || st.borrow().puntas(secret), move |inicio, p, w, _| { let mut s = st2.borrow_mut(); s.barra = true; if let Some(p) = p { let i = s.at(p.x, secret); s.estira(inicio, i); } w.refresh(); })); div().absolute().children(asas).children(ba)
    }

    /// Menú contextual. Las ediciones llegan al campo como pulsaciones normales (el dueño ya las pasa a `key`),
    /// así no hace falta que cada app gestione el menú
    fn context_menu(&self, pos: Point<Pixels>) -> impl IntoElement {
        use fluent::entry;
        let (has, some) = (!self.text.is_empty(), !self.st.borrow().sel().is_empty());
        let entries = vec![
            entry("cut", "cut", "Cortar").shortcut("Ctrl+X").enabled(some && !self.secret),
            entry("copy", "copy", "Copiar").shortcut("Ctrl+C").enabled(some && !self.secret),
            entry("paste", "paste", "Pegar").shortcut("Ctrl+V"),
            entry("clear", "delete", "Eliminar").enabled(some),
            entry("all", "select-all", "Seleccionar todo").shortcut("Ctrl+A").sep().enabled(has),
        ];
        let (focus, st, st2) = (self.focus.clone(), self.st.clone(), self.st.clone());
        fluent::context_menu(pos, entries, move |k, w, cx| {
            let sel = { let mut s = st.borrow_mut(); s.menu = None; s.active = true; s.seen[s.sel()].to_string() };
            focus.focus(w, cx);
            if k == "cut" || k == "copy" { cx.write_to_clipboard(gpui::ClipboardItem::new_string(sel)); }
            if k == "cut" || k == "clear" { w.dispatch_keystroke(press("backspace", None), cx); }
            if k == "paste" { paste(w, cx); }
            if k == "all" { let mut s = st.borrow_mut(); let n = s.seen.len(); s.go(0, false); s.go(n, true); }
            w.refresh();
        }, move |w, _| { st2.borrow_mut().menu = None; w.refresh(); })
    }

    /// Aplica una pulsación; devuelve true si cambió el texto
    pub fn key(&mut self, ev: &KeyDownEvent) -> bool {
        let k = &ev.keystroke;
        if k.modifiers.control || k.modifiers.platform { return false; }
        let mut s = self.st.borrow_mut(); s.sync(&self.text);
        match k.key.as_str() {
            "backspace" => {
                if s.sel().is_empty() { let p = prev(&s.seen, s.cur); s.anchor = p; }
                if s.sel().is_empty() { return false; }
                self.text = s.put(""); true
            }
            "tab" | "enter" => false,
            "escape" => { if self.text.is_empty() { return false; } s.anchor = 0; s.cur = s.seen.len(); self.text = s.put(""); true }
            _ => match &k.key_char {
                Some(c) if !c.chars().any(|c| c.is_control()) => { self.text = s.put(c); true }
                _ => false,
            },
        }
    }

    pub fn render(&self, window: &Window) -> Div {
        let focused = self.focus.is_focused(window);
        self.inline(window).px_3().py(px(6.)).w(px(self.width)).rounded(px(12.)).border_2()
            .map(|d| if focused { d.bg(theme::panel()).border_color(theme::accent()) } else { if crate::movil::si() { d.bg(theme::panel_hi()).border_color(theme::panel_hi()) } else { d.bg(crate::piezas::campo()).border_color(theme::veil(0x1c)) } })
    }

    /// El campo sin marco, para ponerlo dentro de otro control
    pub fn inline(&self, window: &Window) -> Div {
        let focused = self.focus.is_focused(window);
        self.st.borrow_mut().sync(&self.text);
        let secret = self.secret;
        let shown: String = if self.text.is_empty() { self.placeholder.into() } else if secret { "•".repeat(self.text.chars().count()) } else { self.text.clone() };
        let menu = self.st.borrow().menu;
        let (st, h) = (self.st.clone(), self.focus.clone());
        let left = move |ev: &gpui::MouseDownEvent, w: &mut Window, cx: &mut App| {
            let ya = h.is_focused(w); h.focus(w, cx);
            let mut s = st.borrow_mut(); let i = s.at(ev.position.x, secret);
            match ev.click_count {
                // tocar donde ya está el cursor saca la barra, para pegar
                1 => { s.barra = crate::movil::si() && ya && !s.barra && s.sel().is_empty() && s.cur == i; s.go(i, ev.modifiers.shift); s.drag = true; }
                2 if !secret => { let r = word_at(&s.seen, i); s.go(r.start, false); s.go(r.end, true); s.barra = crate::movil::si(); }
                _ => { let n = s.seen.len(); s.go(0, false); s.go(n, true); s.barra = crate::movil::si(); }
            }
            w.refresh();
        };
        let (st, h) = (self.st.clone(), self.focus.clone());
        let right = move |ev: &gpui::MouseDownEvent, w: &mut Window, cx: &mut App| {
            h.focus(w, cx); cx.stop_propagation();
            let mut s = st.borrow_mut(); let i = s.at(ev.position.x, secret); s.menu = Some(ev.position);
            if s.sel().is_empty() || !(s.sel().start..=s.sel().end).contains(&i) { s.go(i, false); }
            w.refresh();
        };
        let out = self.st.clone();
        let (st, shared) = (self.st.clone(), self.shared);
        let keys = move |ev: &KeyDownEvent, w: &mut Window, cx: &mut App| if nav(&st, &ev.keystroke, secret, shared, w, cx) { cx.stop_propagation(); w.refresh(); };
        let (st, stm) = (self.st.clone(), self.st.clone()); let (foco, active) = (self.focus.clone(), focused && self.st.borrow().active);
        // track_focus: sin esto GPUI no tiene a qué elemento entregar las teclas y se pierden
        use crate::piezas::Suelto;
        div().track_focus(&self.focus).suelto().cursor_text().min_w_0().flex().items_center()
            .on_key_down(keys)
            .on_mouse_down(MouseButton::Left, left).on_mouse_down(MouseButton::Right, right)
            .on_mouse_down_out(move |e, _, _| { let mut s = out.borrow_mut(); s.active = false; if !(s.barra && crate::toque::cerca(s.bounds, e.position)) { s.barra = false; } })
            .when_some(menu, |d, pos| d.child(self.context_menu(pos)))
            .children((focused && crate::movil::si()).then(|| self.dedo()))
            .text_sm().text_color(if self.text.is_empty() { theme::muted() } else { theme::text() })
            .child(canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, w, cx| { if active { crate::movil::escribe_aqui(&foco, w, cx); } if crate::movil::si() { mantener(&stm, &foco, secret, b, w); } paint(&st, shown, secret, focused, b, w, cx) }).flex_1().min_w_0().h(px(self.alto)))
    }
}

/// Teclas que no cambian el texto (mover, seleccionar, copiar) y las que se convierten en otras más sencillas.
/// Devuelve false si la tecla es para la ventana
fn nav(st: &Rc<RefCell<State>>, k: &Keystroke, secret: bool, shared: bool, w: &mut Window, cx: &mut App) -> bool {
    let (ctrl, shift) = (k.modifiers.control, k.modifiers.shift);
    if k.modifiers.alt || k.modifiers.platform { return false; }
    let mut s = st.borrow_mut();
    if s.menu.is_some() { s.menu = None; if k.key == "escape" { return true; } }
    if matches!(k.key.as_str(), "up" | "down") { s.active = false; return false; }
    let (n, cur, sel) = (s.seen.len(), s.cur, s.sel());
    let key = match (k.key.as_str(), ctrl, shift) { ("insert", true, false) => "c", ("insert", false, true) => "v", ("delete", false, true) if !sel.is_empty() => "x", (x, true, _) => x, (x, false, _) if matches!(x, "left" | "right" | "home" | "end" | "delete") => x, _ => return false };
    if key == "v" {
        if shared && (n == 0 || !s.active) { return false; }
        drop(s); paste(w, cx); return true;
    }
    if key == "z" {
        let Some((t, c)) = s.undo.pop() else { return n > 0 };
        s.anchor = 0; s.cur = n; s.undoing = true; drop(s);
        // con el texto vacío no hay nada que borrar
        if t.is_empty() { if n > 0 { w.dispatch_keystroke(press("backspace", None), cx); } } else { w.dispatch_keystroke(press("v", Some(t.clone())), cx); }
        let mut s = st.borrow_mut(); s.undoing = false; if s.seen == t { s.go(c.min(t.len()), false); }
        return true;
    }
    if n == 0 || !s.active { return false; }
    let t = std::mem::take(&mut s.seen);
    let mut used = true; let mut erase = false;
    match key {
        "left" => { let to = if secret && ctrl { 0 } else if ctrl { prev_word(&t, cur) } else if !shift && !sel.is_empty() { sel.start } else { prev(&t, cur) }; s.go(to, shift); }
        "right" => { let to = if secret && ctrl { n } else if ctrl { next_word(&t, cur) } else if !shift && !sel.is_empty() { sel.end } else { next(&t, cur) }; s.go(to, shift); }
        "home" => s.go(0, shift),
        "end" => s.go(n, shift),
        "a" => { s.go(0, false); s.go(n, true); }
        "c" | "x" => {
            used = !sel.is_empty();
            if used && !secret { cx.write_to_clipboard(gpui::ClipboardItem::new_string(t[sel.clone()].to_string())); erase = key == "x"; }
        }
        "delete" | "backspace" => {
            if sel.is_empty() { s.anchor = match (key, ctrl && !secret) { ("delete", false) => next(&t, cur), ("delete", true) => next_word(&t, cur), _ if ctrl && secret => 0, _ => prev_word(&t, cur) }; }
            // Supr al final del texto es para la ventana
            erase = s.anchor != s.cur; used = erase || key == "backspace";
        }
        _ => used = false,
    }
    s.seen = t; drop(s);
    if erase { w.dispatch_keystroke(press("backspace", None), cx); }
    used
}

/// La pulsación larga del dedo sobre el campo
fn mantener(st: &Rc<RefCell<State>>, foco: &FocusHandle, secret: bool, b: Bounds<Pixels>, w: &mut Window) {
    // el dedo es más gordo que la línea
    let b = Bounds::new(b.origin - point(px(12.), px(14.)), b.size + size(px(24.), px(28.))); let (larga, st, foco) = (st.borrow().larga.clone(), st.clone(), foco.clone());
    crate::toque::al_mantener(b, larga, w, move |f, p, w, cx| { use gpui::TouchPhase::*; if f == Started { foco.focus(w, cx); } let mut s = st.borrow_mut(); s.drag = false; if matches!(f, Started | Moved) { let i = s.at(p.x, secret); s.mantiene(i, f == Started, secret); } s.barra = true; w.refresh(); });
}

fn paint(st: &Rc<RefCell<State>>, shown: String, secret: bool, focused: bool, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
    let style = w.text_style(); let font = style.font_size.to_pixels(w.rem_size());
    let run = TextRun { len: shown.len(), font: style.font(), color: style.color, background_color: None, underline: None, strikethrough: None };
    let line = w.text_system().shape_line(shown.into(), font, &[run], None);
    let blink = {
        let mut s = st.borrow_mut();
        let empty = s.seen.is_empty();
        let x = |i: usize| if empty { px(0.) } else { line.x_for_index(if secret { s.seen[..i].chars().count() * '•'.len_utf8() } else { i }) };
        let (cx0, r) = (f32::from(x(s.cur)), s.sel()); let (a, z) = (x(r.start), x(r.end));
        // el cursor siempre a la vista, sin dejar hueco a la derecha
        let (ww, total) = (f32::from(b.size.width), if empty { 0. } else { f32::from(line.width) + 2. });
        let mut sc = if focused { s.scroll.min(cx0).max(cx0 + 2. - ww) } else { 0. };
        sc = sc.min((total - ww).max(0.)).max(0.);
        s.scroll = sc; s.bounds = b;
        let o = point(b.origin.x - px(sc), b.origin.y); let h = b.size.height;
        let on = focused && (!w.is_window_active() || (s.since.elapsed().as_millis() / BLINK) % 2 == 0);
        let some = !r.is_empty();
        w.with_content_mask(Some(gpui::ContentMask { bounds: Bounds::new(point(b.origin.x - px(1.), b.origin.y), size(b.size.width + px(2.), h)) }), |w| {
            if some && focused { w.paint_quad(fill(Bounds::new(point(o.x + a, o.y), size(z - a, h)), theme::selection())); }
            let _ = line.paint(o, h, gpui::TextAlign::Left, None, w, cx);
            if on { w.paint_quad(fill(Bounds::new(point(o.x + px(cx0), o.y + px(1.)), size(px(1.5), h - px(2.))), theme::text())); }
        });
        s.line = Some(line);
        let go = focused && w.is_window_active() && !s.timer;
        if go { s.timer = true; Some(BLINK - s.since.elapsed().as_millis() % BLINK) } else { None }
    };
    if let Some(ms) = blink {
        let (st, view) = (st.clone(), w.current_view());
        w.spawn(cx, async move |cx| {
            cx.background_executor().timer(Duration::from_millis(ms as u64 + 5)).await;
            st.borrow_mut().timer = false;
            let _ = cx.update(|_, cx| cx.notify(view));
        }).detach();
    }
    let (m, u, view) = (st.clone(), st.clone(), w.current_view());
    w.on_mouse_event(move |ev: &MouseMoveEvent, _, _, cx| {
        let mut s = m.borrow_mut();
        if !s.drag { return; }
        if ev.pressed_button != Some(MouseButton::Left) { s.drag = false; return; }
        let i = s.at(ev.position.x, secret); if i != s.cur { s.go(i, true); cx.notify(view); }
    });
    w.on_mouse_event(move |_: &MouseUpEvent, _, _, _| u.borrow_mut().drag = false);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(t: &str) -> State { State { cur: t.len(), anchor: t.len(), seen: t.into(), undo: vec![], undoing: false, menu: None, bounds: Default::default(), line: None, scroll: 0., drag: false, active: true, since: Instant::now(), timer: false, barra: false, mano: Default::default(), larga: Default::default(), palabra: None } }
    #[test]
    fn palabras() {
        let t = "hola, añadir  uno"; assert_eq!(&t[word_at(t, 9)], "añadir"); assert_eq!(&t[word_at(t, t.len())], "uno"); assert_eq!(word_at("", 0), 0..0);
        assert_eq!(prev_word(t, t.len()), t.len() - 3); assert_eq!(next_word(t, 0), 4); assert_eq!(next_word(t, 4), 6); assert_eq!(prev_word(t, 6), 4); assert_eq!(next_word(t, t.len()), t.len()); assert_eq!(prev_word(t, 0), 0);
    }
    #[test]
    fn caracteres() { let t = "ae\u{301}👩\u{200d}💻z"; let mut i = 0; let mut v = vec![]; while i < t.len() { i = next(t, i); v.push(i); } assert_eq!(v, [1, 4, 15, 16]); let mut b = vec![]; while i > 0 { i = prev(t, i); b.push(i); } assert_eq!(b, [15, 4, 1, 0]); }
    #[test]
    fn con_el_dedo() {
        let mut f = s("uno dos tres"); f.mantiene(5, true, false); assert_eq!(&f.seen[f.sel()], "dos"); f.mantiene(9, false, false); assert_eq!(&f.seen[f.sel()], "dos tres"); f.mantiene(1, false, false); assert_eq!(&f.seen[f.sel()], "uno dos"); f.mantiene(5, false, false); assert_eq!(&f.seen[f.sel()], "dos", "al volver, la palabra de antes");
        f.estira(false, 6); assert_eq!(&f.seen[f.sel()], "do"); f.estira(true, 0); assert_eq!(&f.seen[f.sel()], "uno do"); f.estira(true, 6); assert_eq!(&f.seen[f.sel()], "uno do", "nunca vacía"); f.barra = true; f.put("x"); assert!(!f.barra, "al escribir se quita"); let mut v = s(""); v.mantiene(0, true, false); assert!(v.sel().is_empty()); let mut c = s("clave uno"); c.mantiene(2, true, true); assert_eq!(c.sel(), 0..9);
    }
    #[test]
    fn edicion() {
        let mut f = s("uno dos"); f.go(0, false); f.go(3, true); assert_eq!(f.put("x"), "x dos"); assert_eq!((f.cur, f.anchor), (1, 1)); assert_eq!(f.undo.last().unwrap().0, "uno dos");
        f.sync("x dos"); assert_eq!(f.cur, 1); f.sync("otro"); assert_eq!(f.cur, 4);
    }
}
