//! Los iconos en color de BuzzOS para el escritorio: se dibujan aquí (SVG) a partir de los dibujos de línea y los comparten las apps y el muelle.
//! Un nombre es el del dibujo («music»), con «carpeta-» delante si es una carpeta con ese dibujo, o «hoja-» si es un archivo
use crate::{glifos::GLYPHS, paleta::Tono};

fn tono(t: Tono) -> (&'static str, &'static str) {
    use Tono::*;
    match t { Miel => ("#ffd272", "#ee9a33"), Cielo => ("#7cbcf8", "#2f7be0"), Salvia => ("#74d6a7", "#259468"), Rosa => ("#ff9a92", "#dd4a5c"), Lila => ("#b79bfa", "#6a48d9"), Gris => ("#a3adb8", "#5a6572") }
}
/// El dibujo de línea, metido en un hueco de `l` de lado y del color dado
fn linea(n: &str, x: f32, y: f32, l: f32, c: &str, grueso: f32) -> String {
    let Some((_, b)) = GLYPHS.iter().find(|g| g.0 == n) else { return String::new() };
    let t = String::from_utf8_lossy(b).trim().to_string();
    let (Some(i), Some(f)) = (t.find('>'), t.rfind("</svg>")) else { return String::new() };
    let vb = t.split("viewBox=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("0 0 16 16"); let lado: f32 = vb.split(' ').nth(2).and_then(|v| v.parse().ok()).unwrap_or(16.);
    // los atributos de la etiqueta de fuera (trazo, relleno) valen para todo lo de dentro
    let fuera: String = ["fill", "stroke", "stroke-linecap", "stroke-linejoin"].iter().filter_map(|a| { let k = format!(" {a}=\""); let v = t[..i].split(&k).nth(1)?.split('"').next()?; Some(format!(" {a}=\"{v}\"")) }).collect();
    let g = |s: &str| s.replace("#000000", c).replace("#000", c).replace("currentColor", c);
    let mut d = g(&t[i + 1..f]); for w in ["1.2", "1.3", "1.4", "1.5"] { d = d.replace(&format!("stroke-width=\"{w}\""), &format!("stroke-width=\"{}\"", grueso * lado / 16.)); }
    format!("<g transform=\"translate({x} {y}) scale({})\" stroke-width=\"{}\"{}>{d}</g>", l / lado, grueso * lado / 16., g(&fuera))
}
fn grad(id: &str, a: &str, b: &str) -> String { format!("<linearGradient id=\"{id}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"{a}\"/><stop offset=\"1\" stop-color=\"{b}\"/></linearGradient>") }
const BRILLO: &str = "<linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\".42\"/><stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/></linearGradient>";

fn carpeta(a: &str, b: &str, atras: &str, dentro: &str) -> String {
    format!("<defs>{}{BRILLO}</defs><path d=\"M4 17a5 5 0 0 1 5-5h13.500a5 5 0 0 1 3.700 1.600l3.600 4H55a5 5 0 0 1 5 5V46H4z\" fill=\"{atras}\"/><rect x=\"4\" y=\"21\" width=\"56\" height=\"33\" rx=\"5\" fill=\"url(#a)\"/><path d=\"M4.600 27a5 5 0 0 1 4.400-5.400h46a5 5 0 0 1 4.400 5.400\" fill=\"none\" stroke=\"#fff\" stroke-opacity=\".55\" stroke-width=\"1.100\"/><rect x=\"4\" y=\"21\" width=\"56\" height=\"16\" rx=\"5\" fill=\"url(#b)\" opacity=\".45\"/>{dentro}", grad("a", a, b))
}
fn engranaje() -> String {
    let mut d = String::new(); let n = 8;
    for i in 0..n { for (k, (g, r)) in [(-13.0f32, 21.5f32), (-9.0, 28.5), (9.0, 28.5), (13.0, 21.5)].into_iter().enumerate() {
        let a = (i as f32 * 360. / n as f32 + g).to_radians(); d += &format!("{}{:.2} {:.2}", if i == 0 && k == 0 { "M" } else { "L" }, 32. + r * a.sin(), 32. - r * a.cos());
    } }
    format!("<defs>{}{}</defs><path d=\"{d}z\" fill=\"url(#a)\" stroke=\"url(#a)\" stroke-width=\"3\" stroke-linejoin=\"round\"/><circle cx=\"32\" cy=\"32\" r=\"17\" fill=\"none\" stroke=\"#fff\" stroke-opacity=\".25\" stroke-width=\"1.400\"/><circle cx=\"32\" cy=\"32\" r=\"10.500\" fill=\"url(#c)\"/><circle cx=\"32\" cy=\"32\" r=\"10.500\" fill=\"none\" stroke=\"#3a4148\" stroke-opacity=\".55\" stroke-width=\"1.200\"/>", grad("a", "#b4bac1", "#62696f"), grad("c", "#d9dde1", "#f4f6f8"))
}
fn papelera(llena: bool) -> String {
    let papel = if llena { "<path d=\"M19 17l5-11 9 4 6-6 7 13z\" fill=\"#f6f7f9\" stroke=\"#c3c9cf\" stroke-width=\"1\" stroke-linejoin=\"round\"/>" } else { "" };
    let tapa = if llena { "" } else { "<path d=\"M25 10.500V8a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v2.500\" fill=\"none\" stroke=\"#747c84\" stroke-width=\"3\"/>" };
    format!("<defs>{}{}</defs>{papel}{tapa}<path d=\"M14 18h36l-2.600 36.500A5 5 0 0 1 42.400 59H21.600a5 5 0 0 1-5-4.500z\" fill=\"url(#a)\"/><path d=\"M24 26l1 25M32 26v25M40 26l-1 25\" stroke=\"#5b636b\" stroke-opacity=\".75\" stroke-width=\"2.600\" stroke-linecap=\"round\"/><rect x=\"10\" y=\"11\" width=\"44\" height=\"8\" rx=\"3.500\" fill=\"url(#c)\"/>", grad("a", "#aab1b8", "#858d95"), grad("c", "#a2a9b1", "#7a828a"))
}
fn hexagono() -> String {
    format!("<defs>{}{}{BRILLO}</defs><path d=\"M32 3.500l24 14v29l-24 14-24-14v-29z\" fill=\"url(#a)\" stroke=\"url(#a)\" stroke-width=\"4\" stroke-linejoin=\"round\"/><path d=\"M32 17l13 7.500-13 7.500-13-7.500z\" fill=\"#e9dcff\"/><path d=\"M19 24.500L32 32v15l-13-7.500z\" fill=\"#c3a6fb\"/><path d=\"M45 24.500L32 32v15l13-7.500z\" fill=\"#a27cf2\"/>", grad("a", "#9b6bf0", "#5a2fc0"), grad("c", "#fff", "#fff"))
}
fn hoja(d: &str, t: Tono) -> String {
    let (_, b) = tono(t); let dib = if d == "document" { format!("<path d=\"M21 31h22M21 38h22M21 45h14\" stroke=\"{b}\" stroke-width=\"2.600\" stroke-linecap=\"round\"/>") } else { linea(d, 20., 27., 24., b, 1.35) };
    format!("<defs>{}</defs><path d=\"M13 9a5 5 0 0 1 5-5h20l14 14v37a5 5 0 0 1-5 5H18a5 5 0 0 1-5-5z\" fill=\"url(#a)\" stroke=\"#aeb8c4\" stroke-width=\"1.200\"/><path d=\"M38 4l14 14H42a4 4 0 0 1-4-4z\" fill=\"#cfd7e0\"/>{dib}", grad("a", "#ffffff", "#e9edf2"))
}
/// El icono, como documento SVG de `lado` píxeles
pub fn svg(n: &str, t: Tono, lado: u32) -> String {
    let d = if n == "carpeta" { carpeta("#93a5bd", "#6a7d98", "#5f728d", "") } else if let Some(g) = n.strip_prefix("carpeta-") { carpeta("#93a5bd", "#6a7d98", "#5f728d", &linea(g, 23., 28.5, 18., "#e9eef5", 1.4)) }
        else if let Some(g) = n.strip_prefix("hoja-") { hoja(g, t) }
        else { match (n, t) {
            ("folder", _) => carpeta("#84bff8", "#3d86e6", "#3574cf", ""), ("settings", _) => engranaje(), ("delete", t) => papelera(t == Tono::Miel), ("package", Tono::Salvia) => hexagono(),
            _ => { let (a, b) = if n == "terminal" { ("#3a424c", "#12161b") } else { tono(t) };
                format!("<defs>{}{BRILLO}</defs><rect x=\"4\" y=\"4\" width=\"56\" height=\"56\" rx=\"14\" fill=\"url(#a)\"/><rect x=\"4\" y=\"4\" width=\"56\" height=\"28\" rx=\"14\" fill=\"url(#b)\" opacity=\".6\"/><rect x=\"4.600\" y=\"4.600\" width=\"54.800\" height=\"54.800\" rx=\"13.400\" fill=\"none\" stroke=\"#fff\" stroke-opacity=\".28\" stroke-width=\"1.200\"/>{}{}", grad("a", a, b), linea(n, 17., 18.2, 30., "#00000030", 1.45), linea(n, 17., 17., 30., "#ffffff", 1.45)) }
        } };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{lado}\" height=\"{lado}\" viewBox=\"0 0 64 64\">{d}</svg>")
}
/// Con el dibujo de línea que le toca, sin el prefijo
pub fn trazo(n: &str) -> &str { if n == "carpeta" { "folder" } else { n.strip_prefix("carpeta-").or_else(|| n.strip_prefix("hoja-")).unwrap_or(n) } }
/// El de la marca: los tres hexágonos
pub const MARCA: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"64\" viewBox=\"0 0 256 256\"><defs><linearGradient id=\"a\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#35c3f3\"/><stop offset=\"1\" stop-color=\"#1a7fdc\"/></linearGradient><linearGradient id=\"b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#a56bf7\"/><stop offset=\"1\" stop-color=\"#6a3fd6\"/></linearGradient><linearGradient id=\"c\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"#ffb35c\"/><stop offset=\"1\" stop-color=\"#ee7a2a\"/></linearGradient></defs><g stroke-width=\"16\" stroke-linejoin=\"round\"><path d=\"M128 18l50 29v58l-50 29-50-29V47z\" fill=\"url(#a)\" stroke=\"url(#a)\"/><path d=\"M68 124l50 29v58l-50 29-50-29v-58z\" fill=\"url(#b)\" stroke=\"url(#b)\"/><path d=\"M188 124l50 29v58l-50 29-50-29v-58z\" fill=\"url(#c)\" stroke=\"url(#c)\"/></g></svg>";

#[cfg(test)] #[test]
fn muestra() {
    let Ok(dir) = std::env::var("BUZZ_MUESTRA_ICONOS") else { return };
    for (n, t) in ["files", "calc", "calendar", "pass", "backup", "firewall", "edit", "photos", "printers", "monitor", "services", "music", "notes", "clock", "terminal", "store", "video", "settings", "archive", "usb", "drop", "connect", "pdf", "snip", "rdp", "wine", "steam", "installer", "trash", "report"].iter().map(|a| crate::paleta::app(&format!("buzz-{a}")).unwrap())
        .chain([("delete", Tono::Miel), ("carpeta", Tono::Gris), ("carpeta-music", Tono::Gris), ("carpeta-picture", Tono::Gris), ("hoja-document", Tono::Cielo), ("hoja-picture", Tono::Rosa), ("hoja-package", Tono::Gris), ("hoja-terminal", Tono::Gris)]) { std::fs::write(format!("{dir}/{n}-{t:?}.svg"), svg(n, t, 96)).unwrap(); }
    std::fs::write(format!("{dir}/0marca.svg"), MARCA).unwrap();
}
