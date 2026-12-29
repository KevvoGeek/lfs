//! Composición de una salida: cursor, interfaz del shell, ventanas con su barra de título y fondo
use crate::{redonda::{Cristal, Redonda, Sombra}, shell::{titlebar, RADIO, RADIO_AJENA, TITLE_H}, state::{wdata, Buzz}};
use smithay::{
    backend::renderer::{
        element::{
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            Id,
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            Kind,
        },
        gles::GlesRenderer,
    },
    desktop::PopupManager,
    input::pointer::{CursorIcon, CursorImageStatus},
    output::Output,
    utils::{Logical, Physical, Point, Rectangle, Scale, Size},
    wayland::compositor::with_states,
    input::pointer::CursorImageSurfaceData,
    utils::IsAlive,
};

smithay::backend::renderer::element::render_elements! {
    pub Element<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Memory=MemoryRenderBufferRenderElement<GlesRenderer>,
    Redonda=Redonda,
    Sombra=Sombra,
    Cristal=Cristal,
}

fn mem(r: &mut GlesRenderer, buf: &MemoryRenderBuffer, x: i32, y: i32, scale: f64) -> Option<Element> { mem_a(r, buf, x as f64, y as f64, scale, 1.0) }
fn mem_a(r: &mut GlesRenderer, buf: &MemoryRenderBuffer, x: f64, y: f64, scale: f64, alpha: f32) -> Option<Element> {
    let loc: Point<f64, Physical> = (x * scale, y * scale).into();
    MemoryRenderBufferRenderElement::from_buffer(r, loc, buf, (alpha < 1.0).then_some(alpha), None, None, Kind::Unspecified).ok().map(Element::Memory)
}

/// Una imagen que ocupa la pantalla entera (ver udev::compose)
pub fn whole(r: &mut GlesRenderer, buf: &MemoryRenderBuffer) -> Option<Element> { mem(r, buf, 0, 0, 1.0) }

/// `buf` estirado hasta `size`; si no tiene su forma, recortado por los lados que sobren
fn cover(r: &mut GlesRenderer, buf: &MemoryRenderBuffer, from: (i32, i32), size: Size<i32, Logical>, scale: f64) -> Option<Element> {
    let (fw, fh, w, h) = (from.0 as f64, from.1 as f64, size.w.max(1) as f64, size.h.max(1) as f64);
    let k = (fw / w).min(fh / h);
    let src = Rectangle::new(((fw - w * k) / 2.0, (fh - h * k) / 2.0).into(), (w * k, h * k).into());
    let at: Point<f64, Physical> = (0.0, 0.0).into();
    let _ = scale;
    MemoryRenderBufferRenderElement::from_buffer(r, at, buf, None, Some(src), Some(size), Kind::Unspecified).ok().map(Element::Memory)
}

/// El trozo de fondo desenfocado que queda detrás de una ventana. `pantalla`: el tamaño de la salida, que enseña el fondo como `cover`
fn cristal(r: &mut GlesRenderer, buf: &MemoryRenderBuffer, from: (i32, i32), pantalla: Size<i32, Logical>, v: Rectangle<i32, Logical>, marco: Rectangle<i32, Physical>, radio: f32, alpha: f32) -> Option<Element> {
    let (fw, fh, w, h) = (from.0 as f64, from.1 as f64, pantalla.w.max(1) as f64, pantalla.h.max(1) as f64); let o = crate::draw::OCTAVO as f64;
    let k = (fw / w).min(fh / h); let (x0, y0) = ((fw - w * k) / 2.0, (fh - h * k) / 2.0);
    let (iw, ih) = ((fw / o).ceil(), (fh / o).ceil()); let (sw, sh) = ((v.size.w as f64 * k / o).clamp(1.0, iw), (v.size.h as f64 * k / o).clamp(1.0, ih));
    // si la ventana asoma fuera de la pantalla, se queda en el borde del fondo
    let src = Rectangle::new((((x0 + v.loc.x as f64 * k) / o).clamp(0.0, iw - sw), ((y0 + v.loc.y as f64 * k) / o).clamp(0.0, ih - sh)).into(), (sw, sh).into());
    let e = MemoryRenderBufferRenderElement::from_buffer(r, marco.loc.to_f64(), buf, (alpha < 1.0).then_some(alpha), Some(src), Some(v.size), Kind::Unspecified).ok()?;
    Some(Element::Cristal(Cristal::new(r, e, (iw, ih), marco, radio)))
}

/// De 0 a 1 en `ms`, frenando al llegar
fn entra(desde: Option<std::time::Instant>, ms: u32) -> f32 {
    let k = desde.map_or(1.0, |t| (t.elapsed().as_secs_f32() * 1000.0 / ms as f32).min(1.0)); 1.0 - (1.0 - k).powi(3)
}

impl Buzz {
    /// Elementos de delante hacia atrás
    pub fn elements(&mut self, r: &mut GlesRenderer, output: &Output, draw_cursor: bool) -> Vec<Element> {
        let scale = output.current_scale().fractional_scale();
        let geo = self.space.output_geometry(output).unwrap_or(Rectangle::from_size(self.output_size().into()));
        let o = geo.loc; let tam = geo.size;
        let first = self.is_primary(output);
        // la interfaz se actualiza una vez por fotograma: al dibujar la principal
        if first { self.tick(); }
        if !first && self.shell.blank { return vec![]; }
        let mut out: Vec<Element> = vec![];
        if draw_cursor { self.cursor_elements(r, o, scale, &mut out); }
        if self.shell.night {
            if let Some(l) = &self.shell.night_layer { if let Some(e) = cover(r, &l.buf, self.shell.size, geo.size, scale) { out.push(e); } }
        }
        let anima = self.shell.anima; let menu = if anima { entra(self.shell.desde, 130) } else { 1.0 };
        // con una ventana en pantalla completa la barra queda detrás, salvo que haya un menú abierto
        let hidden = self.shell.bar_hidden() && self.shell.snip.is_none() && self.shell.pops.is_empty();
        if !hidden {
            for l in &self.shell.layers {
                let (k, baja) = if l.anim { (menu, 10.0 * (1.0 - menu as f64)) } else { (1.0, 0.0) };
                if let Some(e) = mem_a(r, &l.buf, (l.x - o.x) as f64, (l.y - o.y) as f64 + baja, scale, k) { out.push(e); }
            }
        }
        // ventanas de arriba a abajo
        let focused = self.focused();
        let tablet = self.shell.tablet();
        // bloqueado: no se pinta ninguna ventana
        let ws: Vec<_> = if self.shell.greeter.is_some() { vec![] } else { self.space.elements().rev().cloned().collect() };
        for w in ws {
            let Some(loc) = self.space.element_location(&w) else { continue };
            let loc = loc - o;
            let (geo, esc) = (w.geometry(), Scale::from(scale));
            let render_loc: Point<i32, Physical> = (loc - geo.loc).to_physical_precise_round(esc);
            let (deco, full) = (!tablet && self.has_deco(&w), Self::is_full(&w)); let delante = Some(&w) == focused.as_ref();
            let (title, app_id) = crate::state::title_of(&w);
            // al abrirse entra con un fundido corto
            let alpha = if anima { entra(Some(wdata(&w, |d| *d.nace.get_or_insert_with(std::time::Instant::now))), 150) } else { 1.0 };
            let Some(top) = w.toplevel().map(|t| t.wl_surface().clone()) else { continue };
            // sus menús, enteros
            for (p, po) in PopupManager::popups_for_surface(&top) {
                let off: Point<i32, Physical> = (geo.loc + po - p.geometry().loc).to_physical_precise_round(esc);
                out.extend(render_elements_from_surface_tree(r, p.wl_surface(), render_loc + off, esc, 1.0, Kind::Unspecified).into_iter().map(Element::Surface));
            }
            let own: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = render_elements_from_surface_tree(r, &top, render_loc, esc, alpha, Kind::Unspecified);
            if full || tablet { out.extend(own.into_iter().map(Element::Surface)); continue; }
            let radio = if app_id.starts_with("buzz-") { RADIO } else { RADIO_AJENA };
            let th = if deco { TITLE_H } else { 0 };
            let marco: Rectangle<i32, Physical> = Rectangle::<i32, Logical>::new((loc.x, loc.y - th).into(), (geo.size.w, geo.size.h + th).into()).to_physical_precise_round(esc);
            let r_px = (radio as f64 * scale) as f32; let l = crate::paleta::p().linea; let oscuro = crate::paleta::oscuro();
            let propia = app_id.starts_with("buzz-"); let _ = l;
            // el canto del cristal: blanco de día, apenas visible de noche
            let linea = if oscuro { [1.0, 1.0, 1.0, 0.16] } else if propia || deco { [1.0, 1.0, 1.0, 0.7] } else { [0.0; 4] };
            for e in own { out.push(match Redonda::new(r, e, marco, r_px, linea) { Ok(e) => Element::Redonda(e), Err(e) => Element::Surface(e) }); }
            if deco {
                let key = (title.clone(), geo.size.w, delante, wdata(&w, |d| d.deco_hover), oscuro);
                let cached = wdata(&w, |d| d.deco.as_ref().filter(|(k, _)| *k == key).map(|(_, b)| b.clone()));
                let buf = cached.unwrap_or_else(|| {
                    let icon = self.shell.title_icon(&app_id, &title);
                    let b = titlebar(&mut self.shell.fonts, icon.as_ref(), &title, geo.size.w, key.2, key.3);
                    wdata(&w, |d| d.deco = Some((key.clone(), b.clone())));
                    b
                });
                if let Some(e) = mem_a(r, &buf, loc.x as f64, (loc.y - TITLE_H) as f64, scale, alpha) { out.push(e); }
            }
            if propia || deco { if let Some(b) = self.shell.borroso.as_ref().map(|b| b.1.clone()) {
                let v = Rectangle::new((loc.x, loc.y - th).into(), (geo.size.w, geo.size.h + th).into());
                if let Some(e) = cristal(r, &b, self.shell.size, tam, v, marco, r_px, alpha) { out.push(e); }
            } }
            let id = wdata(&w, |d| d.sombra.get_or_insert_with(Id::new).clone());
            if let Some(s) = Sombra::new(r, id, marco, r_px, scale as f32, delante, oscuro, alpha) { out.push(Element::Sombra(s)); }
        }
        if self.shell.greeter.is_none() && !self.shell.blank {
            for (b, x, y) in self.shell.desk_layers() { if let Some(e) = mem(r, b, x - o.x, y - o.y, scale) { out.push(e); } }
        }
        if let Some(wp) = &self.shell.wallpaper {
            if let Some(e) = cover(r, &wp.buf, self.shell.size, geo.size, scale) { out.push(e); }
        }
        out
    }

    fn cursor_elements(&mut self, r: &mut GlesRenderer, o: Point<i32, Logical>, scale: f64, out: &mut Vec<Element>) {
        let p = self.pointer_location - o.to_f64();
        match &self.cursor_status {
            CursorImageStatus::Hidden if self.shell.edge_cursor.is_none() => {}
            CursorImageStatus::Surface(s) if s.alive() && self.shell.edge_cursor.is_none() => {
                let hot = with_states(s, |st| st.data_map.get::<CursorImageSurfaceData>().map(|d| d.lock().unwrap().hotspot)).unwrap_or_default();
                let loc = (p - hot.to_f64()).to_physical(scale).to_i32_round();
                out.extend(render_elements_from_surface_tree(r, s, loc, scale, 1.0, Kind::Cursor));
            }
            st => {
                let name = self.shell.edge_cursor.unwrap_or(match st {
                    CursorImageStatus::Named(i) => match i {
                        CursorIcon::Text | CursorIcon::VerticalText => "text",
                        CursorIcon::Pointer | CursorIcon::Grab | CursorIcon::Grabbing => "pointer",
                        CursorIcon::EwResize | CursorIcon::EResize | CursorIcon::WResize | CursorIcon::ColResize => "ew",
                        CursorIcon::NsResize | CursorIcon::NResize | CursorIcon::SResize | CursorIcon::RowResize => "ns",
                        CursorIcon::NwseResize | CursorIcon::NwResize | CursorIcon::SeResize => "nwse",
                        CursorIcon::NeswResize | CursorIcon::NeResize | CursorIcon::SwResize => "nesw",
                        _ => "default",
                    },
                    _ => "default",
                });
                let (buf, hot) = self.shell.cursors[name].clone();
                let loc: Point<f64, Physical> = ((p.x as i32 - hot.0) as f64 * scale, (p.y as i32 - hot.1) as f64 * scale).into();
                if let Ok(e) = MemoryRenderBufferRenderElement::from_buffer(r, loc, &buf, None, None, None, Kind::Cursor) { out.push(Element::Memory(e)); }
            }
        }
    }

    /// Inactividad, barra, menús y memoria de ventanas
    fn tick(&mut self) {
        let size = self.output_size();
        // inactividad: apagar la pantalla y suspender (salvo que algo lo impida, p. ej. un vídeo)
        {
            use smithay::utils::IsAlive;
            self.inhibitors.retain(|s| s.alive());
            if !self.inhibitors.is_empty() { self.last_input = std::time::Instant::now(); }
            let idle = self.last_input.elapsed().as_secs();
            if self.shell.screen_off > 0 && idle >= self.shell.screen_off && !self.shell.blank && self.shell.snip.is_none() {
                self.shell.blank = true; self.shell.close_popups(); self.shell.dirty = true;
            }
            if self.shell.sleep_after > 0 && idle >= self.shell.sleep_after && !self.slept && self.playing.is_none_or(|t| t.elapsed().as_secs() > 60) && self.shell.greeter.as_ref().is_none_or(|g| g.ask.is_some()) {
                self.slept = true;
                self.lock();
                crate::shell::spawn("bpower suspend");
            }
        }
        self.refresh_full();
        let wins = self.window_infos();
        self.win_tick();
        if self.shell.esconde {
            let d = self.shell.dock_rect();
            self.shell.tapado = self.space.elements().any(|w| self.rect_of(w).overlaps(d));
        }
        self.shell.update(wins, size);
        if std::mem::take(&mut self.shell.just_unlocked) { self.focus_top(); }
    }

    /// Avisa a los clientes de que se pintó un fotograma
    pub fn frame_done(&mut self, output: &Output) {
        let t = self.start.elapsed();
        // cada ventana, al ritmo de una sola pantalla
        for w in self.space.elements().filter(|w| self.drives(output, w)) {
            w.send_frame(output, t, Some(std::time::Duration::ZERO), |_, _| Some(output.clone()));
        }
        self.space.refresh();
        self.popups.cleanup();
        let _ = self.dh.flush_clients();
    }
}
