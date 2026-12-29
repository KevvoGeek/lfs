//! Acceso al sistema: /proc, base de datos de bpm y servicios SysV
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::process::Command;

// ------------------------------------------------------------------ CPU y memoria

#[derive(Clone, Copy, Default)]
pub struct CpuTimes { pub busy: u64, pub total: u64 }

/// Tiempos de CPU: índice 0 = total, 1.. = cada núcleo
pub fn cpu_times() -> Vec<CpuTimes> {
    fs::read_to_string("/proc/stat").unwrap_or_default().lines()
        .filter(|l| l.starts_with("cpu"))
        .map(|l| {
            let v: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            let idle = v.get(3).copied().unwrap_or(0) + v.get(4).copied().unwrap_or(0);
            let total: u64 = v.iter().take(8).sum();
            CpuTimes { busy: total - idle, total }
        }).collect()
}

pub fn cpu_usage(prev: &[CpuTimes], now: &[CpuTimes]) -> Vec<f32> {
    now.iter().zip(prev).map(|(n, p)| {
        let dt = n.total.saturating_sub(p.total);
        if dt == 0 { 0.0 } else { n.busy.saturating_sub(p.busy) as f32 / dt as f32 }
    }).collect()
}

pub struct Mem { pub total: u64, pub used: u64, pub swap_total: u64, pub swap_used: u64 }

pub fn mem() -> Mem {
    let s = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let g = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) * 1024;
    Mem { total: g("MemTotal:"), used: g("MemTotal:") - g("MemAvailable:"), swap_total: g("SwapTotal:"), swap_used: g("SwapTotal:") - g("SwapFree:") }
}

pub fn uptime() -> String {
    let s = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let secs = s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    format!("{}d {}h {}m", secs / 86400, secs % 86400 / 3600, secs % 3600 / 60)
}

pub fn loadavg() -> String {
    fs::read_to_string("/proc/loadavg").unwrap_or_default().split_whitespace().take(3).collect::<Vec<_>>().join("  ")
}

pub fn os_name() -> String {
    fs::read_to_string("/etc/os-release").unwrap_or_default().lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string()))
        .unwrap_or("BuzzOS".into())
}

// ------------------------------------------------------------------ procesos

#[derive(Clone)]
pub struct Proc { pub pid: u32, pub name: String, pub user: String, pub ticks: u64, pub rss: u64, pub cpu: f32, pub state: char }

fn users() -> HashMap<u32, String> {
    fs::read_to_string("/etc/passwd").unwrap_or_default().lines().filter_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        Some((f.get(2)?.parse().ok()?, f[0].to_string()))
    }).collect()
}

pub fn processes(prev: &HashMap<u32, u64>, dt_ticks: u64) -> Vec<Proc> {
    let users = users();
    let page = 4096u64;
    let mut v = Vec::new();
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let (Some(a), Some(b)) = (stat.find('('), stat.rfind(')')) else { continue };
        let name = stat[a + 1..b].to_string();
        let rest: Vec<&str> = stat[b + 2..].split_whitespace().collect();
        let state = rest.first().and_then(|s| s.chars().next()).unwrap_or('?');
        let ticks = rest.get(11).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) + rest.get(12).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let rss = rest.get(21).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) * page;
        let uid = fs::read_to_string(format!("/proc/{pid}/status")).ok()
            .and_then(|s| s.lines().find(|l| l.starts_with("Uid:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<u32>().ok()))
            .unwrap_or(0);
        let cpu = match prev.get(&pid) {
            // fracción de un núcleo (como top): dt_ticks son los jiffies de un núcleo en el intervalo
            Some(p) if dt_ticks > 0 => ticks.saturating_sub(*p) as f32 / dt_ticks as f32,
            _ => 0.0,
        };
        v.push(Proc { pid, name, user: users.get(&uid).cloned().unwrap_or(uid.to_string()), ticks, rss, cpu, state });
    }
    v
}

pub fn kill(pid: u32, sig: &str) -> Result<(), String> {
    run("kill", &[&format!("-{sig}"), &pid.to_string()]).map(|_| ())
}

// ------------------------------------------------------------------ bpm

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PkgInfo {
    pub name: String,
    pub version: String,
    #[serde(default)] pub description: String,
    #[serde(default)] pub license: String,
    #[serde(default)] pub depends: Vec<String>,
    #[serde(default)] pub installed_size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RepoEntry { #[serde(flatten)] pub info: PkgInfo, #[serde(default)] pub size: u64 }

#[derive(Debug, Deserialize, Default)]
struct RepoIndex { #[serde(default, rename = "package")] packages: Vec<RepoEntry> }

fn bpm_db() -> String { format!("{}/var/lib/bpm", std::env::var("BPM_ROOT").unwrap_or_default().trim_end_matches('/')) }

pub fn installed() -> Vec<PkgInfo> {
    let mut v: Vec<PkgInfo> = fs::read_dir(format!("{}/local", bpm_db())).into_iter().flatten().flatten()
        .filter_map(|e| toml::from_str(&fs::read_to_string(e.path().join("info.toml")).ok()?).ok()).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

pub fn file_count(name: &str) -> usize {
    fs::read_to_string(format!("{}/local/{name}/files", bpm_db())).map(|s| s.lines().count()).unwrap_or(0)
}

/// (repositorio, entrada) de todos los índices sincronizados
/// La misma comparación de versiones que usa bpm
#[path = "../../buzzos/bpm/src/version.rs"]
pub mod version;

/// Paquetes disponibles, uno por nombre: si está en varios repos, la versión más alta (a igualdad, el primer repo), como bpm
pub fn available() -> Vec<(String, RepoEntry)> {
    let mut v = Vec::new();
    for e in fs::read_dir(format!("{}/sync", bpm_db())).into_iter().flatten().flatten() {
        let repo = e.path().file_stem().unwrap().to_string_lossy().to_string();
        if let Ok(idx) = toml::from_str::<RepoIndex>(&fs::read_to_string(e.path()).unwrap_or_default()) {
            v.extend(idx.packages.into_iter().map(|p| (repo.clone(), p)));
        }
    }
    v.sort_by(|a: &(String, RepoEntry), b| a.1.info.name.cmp(&b.1.info.name)
        .then_with(|| version::cmp(&b.1.info.version, &a.1.info.version)).then_with(|| a.0.cmp(&b.0)));
    v.dedup_by(|b, a| a.1.info.name == b.1.info.name);
    v
}

// ------------------------------------------------------------------ servicios

#[derive(Clone)]
pub struct Service { pub name: String, pub desc: String, pub running: Option<bool>, pub levels: Vec<String> }

const RC: &str = "/etc/rc.d";

pub fn services() -> Vec<Service> {
    let skip = ["functions", "rc", "README"];
    let mut names: Vec<String> = fs::read_dir(format!("{RC}/init.d")).into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !skip.contains(&n.as_str())).collect();
    names.sort();
    names.into_iter().map(|name| {
        let body = fs::read_to_string(format!("{RC}/init.d/{name}")).unwrap_or_default();
        let desc = body.lines().find_map(|l| l.strip_prefix("# Short-Description:").map(|v| v.trim().to_string())).unwrap_or_default();
        let mut levels = Vec::new();
        for l in ["S", "1", "2", "3", "4", "5"] {
            if fs::read_dir(format!("{RC}/rc{l}.d")).into_iter().flatten().flatten()
                .any(|e| { let n = e.file_name().to_string_lossy().to_string(); n.starts_with('S') && n.get(3..) == Some(name.as_str()) }) {
                levels.push(l.to_string());
            }
        }
        let running = Command::new(format!("{RC}/init.d/{name}")).arg("status").output().ok().and_then(|o| {
            let t = (String::from_utf8_lossy(&o.stdout) + String::from_utf8_lossy(&o.stderr)).to_lowercase();
            if t.contains("usage") { None } else if t.contains("not running") || t.contains("stopped") { Some(false) }
            else if t.contains("running") { Some(true) } else { Some(o.status.success()) }
        });
        Service { name, desc, running, levels }
    }).collect()
}

// ------------------------------------------------------------------ utilidades

pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new(cmd).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    let out = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    let out = strip_ansi(&out);
    if o.status.success() { Ok(out) } else { Err(out) }
}

/// Avance de bpm (0.0–1.0, o negativo si aún no se sabe) y lo que está haciendo
pub type Progreso = std::sync::Arc<std::sync::Mutex<(f32, String)>>;
pub fn progreso() -> Progreso { std::sync::Arc::new(std::sync::Mutex::new((-1.0, String::new()))) }

/// Como `run`, pero pide a bpm el progreso (BPM_PROGRESO=1, pasa también por badmin) y lo va dejando en `p`.
/// Devuelve (salió bien, stdout, stderr sin las líneas de progreso)
pub fn run_progreso(cmd: &str, args: &[&str], p: &Progreso) -> Result<(bool, String, String), String> {
    use std::io::BufRead;
    *p.lock().unwrap() = (-1.0, String::new()); PRECISO.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut ch = Command::new(cmd).args(args).env("BPM_PROGRESO", "1").stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| format!("{cmd}: {e}"))?;
    // con un bpm que aún no cuenta el progreso, se deduce de lo que escribe (paquetes, descargas, «instalando…»)
    let (so, p2) = (ch.stdout.take().unwrap(), p.clone());
    let t = std::thread::spawn(move || { let mut s = String::new(); let mut l = Lectura::default();
        for x in std::io::BufReader::new(so).lines().map_while(Result::ok) { let x = strip_ansi(&x);
            if let Some(v) = l.linea(&x) { let mut g = p2.lock().unwrap(); if !l.preciso { *g = v; } }
            s.push_str(&x); s.push('\n'); }
        s });
    let mut err = String::new();
    for l in std::io::BufReader::new(ch.stderr.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(r) = l.strip_prefix("@@progreso ") { PRECISO.store(true, std::sync::atomic::Ordering::Relaxed);
            let (n, txt) = r.split_once(' ').unwrap_or((r, ""));
            if let Ok(n) = n.parse::<f32>() { *p.lock().unwrap() = ((n / 1000.0).clamp(0.0, 1.0), txt.to_string()); }
        } else { err.push_str(&l); err.push('\n'); }
    }
    let ok = ch.wait().map(|s| s.success()).unwrap_or(false);
    Ok((ok, strip_ansi(&t.join().unwrap_or_default()), strip_ansi(&err)))
}

static PRECISO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Lo que se deduce de la salida normal de bpm
#[derive(Default)]
struct Lectura { pasos: u32, paso: u32, total: u64, bajado: u64, actual: u64, bajadas: u32, preciso: bool }
impl Lectura {
    fn linea(&mut self, l: &str) -> Option<(f32, String)> {
        self.preciso = PRECISO.load(std::sync::atomic::Ordering::Relaxed);
        let t = l.trim(); let m = t.strip_prefix(":: ").unwrap_or("");
        if let Some(n) = t.strip_prefix("Paquetes (").and_then(|r| r.strip_suffix("):")) { self.pasos = n.parse().unwrap_or(0); return None; }
        if l.starts_with("  ") && t.contains(" -> ") { self.pasos += 1; return None; }
        if let Some(v) = t.strip_prefix("Descarga total: ") { self.total = bytes(v); return None; }
        let txt = if let Some(r) = m.strip_prefix("descargando ") {
            self.bajado += self.actual; self.bajadas += 1;
            self.actual = r.rsplit_once(" (").and_then(|(_, k)| k.strip_suffix(" KiB)")).and_then(|k| k.parse::<u64>().ok()).unwrap_or(0) * 1024;
            format!("Descargando {}", nombre(r.split(' ').next().unwrap_or(r)))
        } else if let Some((v, r)) = [("instalando ", "Instalando"), ("actualizando ", "Actualizando"), ("eliminando ", "Quitando")].iter().find_map(|(k, v)| m.strip_prefix(k).map(|r| (*v, r))) {
            self.bajado = self.total; self.actual = 0; self.bajadas = self.pasos; self.paso += 1; format!("{v} {}", r.split(' ').next().unwrap_or(r))
        } else if m.contains(" actualizado (") { format!("Buscando actualizaciones: {}", m.split(' ').next().unwrap_or("")) } else { return None };
        let inst = if self.pasos == 0 { 0.0 } else { self.paso.saturating_sub(1) as f32 / self.pasos as f32 };
        let dl = if self.total > 0 { self.bajado.min(self.total) as f32 / self.total as f32 } else if self.pasos > 0 { self.bajadas.saturating_sub(1).min(self.pasos) as f32 / self.pasos as f32 } else { 0.0 };
        Some(((if self.pasos == 0 { 0.0 } else { 0.7 * dl + 0.3 * inst }).clamp(0.0, 1.0), txt))
    }
}
/// «1.8 MiB» → bytes
fn bytes(v: &str) -> u64 {
    let (n, u) = v.trim().split_once(' ').unwrap_or((v, "B")); let n: f64 = n.parse().unwrap_or(0.0);
    (n * match u { "KiB" => 1024.0, "MiB" => 1048576.0, "GiB" => 1073741824.0, _ => 1.0 }) as u64
}
/// «alsa-utils-1.2.16-1-x86_64.bpk» → «alsa-utils»
fn nombre(f: &str) -> String {
    let b = f.trim_end_matches(".bpk"); let parts: Vec<&str> = b.split('-').collect();
    if parts.len() > 3 { parts[..parts.len() - 3].join("-") } else { b.to_string() }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn deduce_el_progreso() {
        let mut l = Lectura::default();
        for x in ["Paquetes (2):", "  core/alsa-lib 1.2.16.1-1", "  core/alsa-utils 1.2.16-1", "Descarga total: 1.8 MiB"] { assert!(l.linea(x).is_none()); }
        assert_eq!(l.linea(":: descargando alsa-lib-1.2.16.1-1-x86_64.bpk (655 KiB)").unwrap().1, "Descargando alsa-lib");
        let (f, _) = l.linea(":: descargando alsa-utils-1.2.16-1-x86_64.bpk (1188 KiB)").unwrap(); assert!(f > 0.2 && f < 0.3, "{f}");
        let (f, t) = l.linea(":: instalando alsa-lib 1.2.16.1-1").unwrap(); assert!((f - 0.7).abs() < 0.01, "{f}"); assert_eq!(t, "Instalando alsa-lib");
        let (f, _) = l.linea(":: instalando alsa-utils 1.2.16-1").unwrap(); assert!((f - 0.85).abs() < 0.01);
        let mut u = Lectura::default(); u.linea("  firefox 1 -> 2"); u.linea("  mesa 1 -> 2");
        let (f, _) = u.linea(":: descargando mesa-2-1-x86_64.bpk (10 KiB)").unwrap(); assert_eq!(f, 0.0);
        let (f, _) = u.linea(":: descargando firefox-2-1-x86_64.bpk (10 KiB)").unwrap(); assert!((f - 0.35).abs() < 0.01, "sin total, cada descarga cuenta igual: {f}");
    }
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' { while let Some(n) = it.next() { if n.is_ascii_alphabetic() { break; } } } else { out.push(c); }
    }
    out
}

pub fn is_root() -> bool { unsafe { libc_geteuid() == 0 } }
extern "C" { #[link_name = "geteuid"] fn libc_geteuid() -> u32; }
