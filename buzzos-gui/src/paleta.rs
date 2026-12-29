//! Los colores de «tinta y miel», sin depender de nada más: los comparten las apps (theme.rs), el escritorio (buzz-shell) y el móvil, que lleva los suyos
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

pub struct Paleta { pub fondo: u32, pub carta: u32, pub tinta: u32, pub gris: u32, pub tenue: u32, pub linea: u32, pub suave: u32, pub miel: u32, pub mielt: u32, pub sobre: u32, pub boton: u32, pub enboton: u32,
    pub mal: u32, pub malt: u32, pub bien: u32, pub bient: u32, pub ojo: u32, pub cielo: u32 }
pub static CLARO: Paleta = Paleta { fondo: 0xf3f4f4, carta: 0xffffff, tinta: 0x1d2023, gris: 0x5b6268, tenue: 0x6b7278, linea: 0xe6e8e9, suave: 0xe9ebec, miel: 0xffc94a, mielt: 0xffe9b3, sobre: 0x1d2023, boton: 0x1d2023, enboton: 0xffffff,
    mal: 0xb3372b, malt: 0xf8e1dd, bien: 0x2b7549, bient: 0xd8e8dc, ojo: 0x8a5a00, cielo: 0x1f5f86 };
pub static NOCHE: Paleta = Paleta { fondo: 0x111315, carta: 0x1c1f22, tinta: 0xeceeef, gris: 0xa3abb1, tenue: 0x8b949a, linea: 0x2a2e32, suave: 0x282c30, miel: 0xf5bf45, mielt: 0x4a3b15, sobre: 0x1d2023, boton: 0xeceeef, enboton: 0x1d2023,
    mal: 0xffb0a6, malt: 0x43211d, bien: 0x8fd3a8, bient: 0x1c3527, ojo: 0xf5bf45, cielo: 0x9fcbe6 };

/// Los del escritorio, «cristal»: superficies translúcidas sobre el fondo desenfocado. Azul grisáceo y un toque de oro para lo encendido
pub static CRISTAL: Paleta = Paleta { fondo: 0xf3f6fa, carta: 0xffffff, tinta: 0x1b2027, gris: 0x4d5763, tenue: 0x5c6773, linea: 0xdce2e9, suave: 0xe8edf3, miel: 0xf2c063, mielt: 0xfae3b4, sobre: 0x2b2111, boton: 0x2b333d, enboton: 0xffffff,
    mal: 0xb32f2f, malt: 0xf9dedc, bien: 0x1f6e48, bient: 0xd3ebdf, ojo: 0x7d5200, cielo: 0x1f5f99 };
pub static CRISTAL_NOCHE: Paleta = Paleta { fondo: 0x1b2129, carta: 0x2a323d, tinta: 0xeff2f6, gris: 0xb3bcc7, tenue: 0x9da7b3, linea: 0x3a444f, suave: 0x333c47, miel: 0xefb95a, mielt: 0x574524, sobre: 0x2b2111, boton: 0xe9edf2, enboton: 0x1b2129,
    mal: 0xffb0a6, malt: 0x4f2926, bien: 0x92dab0, bient: 0x20402f, ojo: 0xf4c878, cielo: 0xa5cff2 };
/// En BuzzOS Mobile siguen los de «tinta y miel»
pub fn movil() -> bool { static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *S.get_or_init(|| std::env::var_os("BUZZ_MOVIL").is_some()) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tema { Claro, Oscuro, /// oscuro de las 21 a las 7
    Solo }
impl Tema {
    pub fn de(t: &str) -> Self { match t.trim() { "oscuro" => Tema::Oscuro, "solo" => Tema::Solo, _ => Tema::Claro } }
    pub fn nombre(self) -> &'static str { match self { Tema::Claro => "claro", Tema::Oscuro => "oscuro", Tema::Solo => "solo" } }
}
fn ajuste(n: &str) -> Option<String> {
    let user = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/buzz-shell").join(n));
    [user, Some(std::path::Path::new("/etc/buzz-shell").join(n))].into_iter().flatten().find_map(|p| std::fs::read_to_string(p).ok())
}
/// El tema elegido
pub fn tema() -> Tema { Tema::de(&std::env::var("BUZZ_TEMA").ok().or_else(|| ajuste("theme")).unwrap_or_default()) }
fn hora() -> u32 { unsafe { let mut t: libc::tm = std::mem::zeroed(); let n = libc::time(std::ptr::null_mut()); libc::localtime_r(&n, &mut t); t.tm_hour as u32 } }
static AHORA: AtomicU8 = AtomicU8::new(0);
static LETRA: AtomicU32 = AtomicU32::new(100);
/// Vuelve a mirar el tema y el tamaño de la letra; devuelve si algo ha cambiado
pub fn mira() -> bool {
    let n = match tema() { Tema::Claro => 1, Tema::Oscuro => 2, Tema::Solo => if (7..21).contains(&hora()) { 1 } else { 2 } };
    let l = ajuste("letra").and_then(|t| t.trim().parse().ok()).unwrap_or(100u32).clamp(80, 150);
    let (a, b) = (AHORA.swap(n, Relaxed), LETRA.swap(l, Relaxed));
    a != 0 && (a != n || b != l)
}
static SIEMPRE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Para la app que va siempre de noche, elija lo que elija el escritorio (la Terminal)
pub fn de_noche() { SIEMPRE.store(true, Relaxed); }
pub fn siempre_noche() -> bool { SIEMPRE.load(Relaxed) }
pub fn oscuro() -> bool { if SIEMPRE.load(Relaxed) { return true; } if AHORA.load(Relaxed) == 0 { mira(); } AHORA.load(Relaxed) == 2 }
/// Tamaño de letra elegido, en tanto por uno
pub fn letra() -> f32 { oscuro(); LETRA.load(Relaxed) as f32 / 100. }
pub fn p() -> &'static Paleta { match (movil(), oscuro()) { (true, true) => &NOCHE, (true, _) => &CLARO, (_, true) => &CRISTAL_NOCHE, _ => &CRISTAL } }

/// Mezcla dos colores (t = 0 → a, 1 → b)
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| -> u32 { let (x, y) = (((a >> s) & 0xff) as f32, ((b >> s) & 0xff) as f32); ((x + (y - x) * t).round() as u32) << s };
    ch(16) | ch(8) | ch(0)
}

/// Los tonos suaves de los iconos
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tono { Miel, Cielo, Salvia, Rosa, Lila, Gris }
pub const TONOS: [Tono; 6] = [Tono::Cielo, Tono::Rosa, Tono::Salvia, Tono::Lila, Tono::Miel, Tono::Gris];
impl Tono {
    /// (fondo, dibujo)
    pub fn da(self) -> (u32, u32) { use Tono::*; if oscuro() { match self { Miel => (0x3f3009, 0xffd879), Cielo => (0x1b3342, 0xb5d6ea), Salvia => (0x1c3527, 0xb9dbc4), Rosa => (0x43211d, 0xf3bdb5), Lila => (0x2e2748, 0xcfc5ee), Gris => (0x2b3034, 0xd3d8db) } }
        else { match self { Miel => (0xffe4a0, 0x6b4a00), Cielo => (0xd5e6f2, 0x1f4a66), Salvia => (0xd8e8dc, 0x24523a), Rosa => (0xf5dbd7, 0x7a2e25), Lila => (0xe2ddf0, 0x463a73), Gris => (0xe4e7e9, 0x33393e) } } }
    /// Siempre el mismo para el mismo nombre
    pub fn de(n: &str) -> Self { TONOS[n.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as usize % 5] }
}
/// El dibujo y el tono de cada app de BuzzOS. Las demás llevan su propio icono
pub fn app(id: &str) -> Option<(&'static str, Tono)> {
    use Tono::*;
    Some(match id.strip_prefix("buzz-")? {
        "files" => ("folder", Cielo), "calc" => ("dialpad", Gris), "calendar" => ("calendar", Miel), "pass" => ("key", Salvia), "backup" => ("save", Cielo), "firewall" => ("shield", Rosa),
        "edit" => ("rename", Miel), "photos" => ("picture", Rosa), "printers" => ("printer", Gris), "monitor" => ("gauge", Salvia), "services" => ("services", Gris), "music" => ("music", Lila),
        "notes" => ("document", Miel), "clock" => ("clock", Lila), "terminal" => ("terminal", Gris), "store" => ("package", Salvia), "video" => ("video", Rosa), "settings" => ("settings", Gris),
        "archive" => ("inbox", Miel), "usb" => ("usb", Cielo), "drop" => ("send", Salvia), "connect" => ("phone", Salvia), "pdf" => ("document", Rosa), "snip" => ("snip-rect", Lila),
        "rdp" => ("computer", Cielo), "wine" => ("apps", Lila), "steam" => ("play", Cielo), "installer" => ("download", Miel), "trash" => ("delete", Gris), "report" => ("info", Rosa),
        _ => return None,
    })
}

#[cfg(test)]
fn contraste(a: u32, b: u32) -> f32 {
    let l = |c: u32| [(16, 0.2126), (8, 0.7152), (0, 0.0722)].iter().map(|(s, k)| { let v = (c >> s & 255) as f32 / 255.; k * if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f32>();
    let (x, y) = (l(a), l(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
#[cfg(test)] #[test]
fn se_lee() {
    for p in [&CLARO, &NOCHE, &CRISTAL, &CRISTAL_NOCHE] {
        for f in [p.fondo, p.carta] { for (c, n) in [(p.tinta, "tinta"), (p.gris, "gris"), (p.tenue, "tenue"), (p.mal, "mal"), (p.bien, "bien"), (p.ojo, "ojo"), (p.cielo, "cielo")] { assert!(contraste(c, f) >= 4.4, "{n} {c:06x} sobre {f:06x}: {}", contraste(c, f)); } }
        assert!(contraste(p.enboton, p.boton) > 7. && contraste(p.sobre, p.miel) > 7. && contraste(p.mal, p.malt) > 4.4 && contraste(p.bien, p.bient) > 4.4);
    }
}
