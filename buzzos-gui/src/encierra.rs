//! Lo que se le quita a un programa que abre archivos ajenos (vídeo, música, fotos, PDF): si uno lo engaña, no puede leer lo oculto de la carpeta
//! personal (claves, contraseñas, el navegador), ni escribir fuera de lo suyo, ni salir a Internet, ni pedir permisos de administrador. Se hereda y no tiene
//! vuelta atrás. Va al principio de «main», antes de crear hilos. Para buscar averías, /etc/buzz-sin-encerrar lo quita
use std::{fs, io, io::Write, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt, net::UnixStream}}, path::{Path, PathBuf}, process::Command, sync::{Mutex, OnceLock}};
fn va(r: i64) -> io::Result<i64> { if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r) } }
const LEE: u64 = 0b1101; const MIRA: u64 = 0b1000;
/// Landlock: cada carpeta con lo que se puede hacer en ella; lo demás, nada. Falso: este núcleo no sabe
fn disco(lee: &[PathBuf], escribe: &[PathBuf], mira: &[PathBuf]) -> io::Result<bool> {
    // 1 ejecutar, 2 escribir, 4 leer, 8 ver carpetas, y de ahí a 4096 crear y borrar; 8192 mover (2), 16384 vaciar (3)
    let abi = unsafe { libc::syscall(444, std::ptr::null::<u8>(), 0usize, 1u32) }; if abi < 1 { return Ok(false); } let todo: u64 = (1 << (13 + (abi >= 2) as u32 + (abi >= 3) as u32)) - 1;
    // desde la 6, además: ni señales ni enchufes abstractos hacia programas de fuera
    let a = [todo, 0u64, 3u64]; let r = va(unsafe { libc::syscall(444, a.as_ptr(), if abi >= 6 { 24usize } else { 8 }, 0u32) })?; let r = unsafe { OwnedFd::from_raw_fd(r as i32) };
    let regla = |p: &Path, d: u64| -> io::Result<()> {
        let Ok(f) = fs::OpenOptions::new().read(true).custom_flags(libc::O_PATH).open(p) else { return Ok(()) }; let d = if f.metadata()?.is_dir() { d } else { d & (0b111 | 1 << 14) }; if d == 0 { return Ok(()); }
        let mut b = [0u8; 12]; b[..8].copy_from_slice(&d.to_ne_bytes()); b[8..].copy_from_slice(&f.as_raw_fd().to_ne_bytes()); va(unsafe { libc::syscall(445, r.as_raw_fd(), 1u32, b.as_ptr(), 0u32) }).map(|_| ())
    };
    for p in mira { regla(p, MIRA)?; } for p in lee { regla(p, LEE)?; } for p in escribe { regla(p, todo)?; }
    va(unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } as i64)?; va(unsafe { libc::syscall(446, r.as_raw_fd(), 0u32) })?; Ok(true)
}
/// Órdenes del núcleo que ninguno usa y sí quien quiere salirse. Los enchufes: locales y, con `red`, Internet
fn criba(red: bool) -> io::Result<()> {
    #[cfg(target_arch = "aarch64")] const ARQ: u32 = 0xC000_00B7; #[cfg(target_arch = "x86_64")] const ARQ: u32 = 0xC000_003E;
    let i = |code: u32, jt: u8, jf: u8, k: u32| libc::sock_filter { code: code as u16, jt, jf, k }; let (carga, si, bits, fin) = (0x20, 0x15, 0x45, 0x06); let no = |e: i32| 0x0005_0000 | e as u32;
    let mut f = vec![i(carga, 0, 0, 4), i(si, 1, 0, ARQ), i(fin, 0, 0, 0x8000_0000), i(carga, 0, 0, 0)]; #[cfg(target_arch = "x86_64")] f.extend([i(0x35, 0, 1, 0x4000_0000), i(fin, 0, 0, no(libc::ENOSYS))]);
    for n in [libc::SYS_ptrace, libc::SYS_process_vm_readv, libc::SYS_process_vm_writev, libc::SYS_kcmp, libc::SYS_pidfd_getfd, libc::SYS_mount, libc::SYS_umount2, libc::SYS_pivot_root, libc::SYS_chroot, libc::SYS_setns, libc::SYS_unshare, libc::SYS_open_tree, libc::SYS_move_mount, libc::SYS_fsopen, libc::SYS_fsconfig, libc::SYS_fsmount, libc::SYS_fspick, libc::SYS_mount_setattr, libc::SYS_bpf, libc::SYS_perf_event_open, libc::SYS_userfaultfd, libc::SYS_io_uring_setup, libc::SYS_io_uring_enter, libc::SYS_io_uring_register, libc::SYS_keyctl, libc::SYS_add_key, libc::SYS_request_key, libc::SYS_init_module, libc::SYS_finit_module, libc::SYS_delete_module, libc::SYS_kexec_load, libc::SYS_reboot, libc::SYS_swapon, libc::SYS_swapoff, libc::SYS_syslog, libc::SYS_acct, libc::SYS_quotactl, libc::SYS_open_by_handle_at, libc::SYS_name_to_handle_at, libc::SYS_personality, libc::SYS_clock_settime, libc::SYS_settimeofday, libc::SYS_sethostname, libc::SYS_setdomainname, libc::SYS_fanotify_init, libc::SYS_mq_open] { f.extend([i(si, 0, 1, n as u32), i(fin, 0, 0, no(libc::EPERM))]); }
    // clone3 no se puede mirar por dentro: «no existe», y las bibliotecas usan clone, sin espacios propios
    f.extend([i(si, 0, 1, libc::SYS_clone3 as u32), i(fin, 0, 0, no(libc::ENOSYS)), i(si, 0, 3, libc::SYS_clone as u32), i(carga, 0, 0, 16), i(bits, 0, 1, 0x7e02_0000), i(fin, 0, 0, no(libc::EPERM)), i(carga, 0, 0, 0)]);
    let ok: &[i32] = if red { &[libc::AF_UNIX, libc::AF_INET, libc::AF_INET6, libc::AF_NETLINK] } else { &[libc::AF_UNIX] };
    f.extend([i(si, 0, ok.len() as u8 + 2, libc::SYS_socket as u32), i(carga, 0, 0, 16)]); for (k, a) in ok.iter().enumerate() { f.push(i(si, (ok.len() - k) as u8, 0, *a as u32)); } f.extend([i(fin, 0, 0, no(libc::EACCES)), i(fin, 0, 0, 0x7fff_0000)]);
    let p = libc::sock_fprog { len: f.len() as u16, filter: f.as_mut_ptr() }; va(unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } as i64)?; va(unsafe { libc::prctl(libc::PR_SET_SECCOMP, 2, &p as *const _, 0, 0) } as i64).map(|_| ())
}
fn casa() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/nonexistent".into()) }
fn dentro(d: &Path) -> Vec<PathBuf> { fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default() }
fn oculto(p: &Path) -> bool { p.file_name().is_some_and(|n| n.as_bytes().starts_with(b".")) }
/// Lo de la carpeta personal que se ve: sin lo que empieza por punto
fn visible() -> Vec<PathBuf> { dentro(&casa()).into_iter().filter(|p| !oculto(p)).collect() }
/// Lo que se puede leer: el sistema, lo visible de la carpeta personal, lo que se le ha pedido abrir y, de lo oculto, letras, iconos y el aspecto
fn lee(args: &[PathBuf]) -> Vec<PathBuf> {
    let h = casa(); let mut v: Vec<PathBuf> = dentro(Path::new("/")).into_iter().filter(|p| !["/home", "/root", "/lost+found"].iter().any(|n| p == Path::new(n)) && !h.starts_with(p)).collect(); v.extend(visible());
    for d in [".config/buzz-shell", ".config/fontconfig", ".config/user-dirs.dirs", ".cache/fontconfig", ".local/share/fonts", ".local/share/icons", ".fonts", ".icons", ".asoundrc"] { v.push(h.join(d)); }
    // un archivo que está dentro de algo oculto: él solo. Uno de otra carpeta, su carpeta, para poder pasar al siguiente
    for a in args { let Ok(a) = fs::canonicalize(a) else { continue }; if a.strip_prefix(&h).is_ok_and(|r| r.components().next().is_some_and(|c| c.as_os_str().as_bytes().starts_with(b"."))) || a.parent() == Some(&h) { v.push(a); } else if let Some(d) = a.parent() { if d != Path::new("/") && !h.starts_with(d) { v.push(d.into()); } } }
    v
}
/// Lo que un programa hace fuera de lo suyo
#[derive(Default)] pub struct Deja<'a> { pub red: bool, /// lo visible de la carpeta personal, los discos enchufados y la papelera
    pub visible: bool, /// de la carpeta personal: las carpetas acaban en «/»; lo demás son archivos
    pub suyo: &'a [&'a str], /// carpetas enteras
    pub otras: &'a [PathBuf] }
pub fn app(d: Deja) {
    prepara_abrir(); if Path::new("/etc/buzz-sin-encerrar").exists() { eprintln!("sin encerrar: lo pide /etc/buzz-sin-encerrar"); return; }
    let h = casa(); let mut w: Vec<PathBuf> = vec!["/tmp".into(), "/dev".into(), "/var/tmp".into()]; w.extend(std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)); w.extend(d.otras.iter().cloned());
    // las reglas van a lo que ya existe: se crea antes lo que falte
    for s in d.suyo.iter().chain(&[".cache/mesa_shader_cache/", ".cache/mesa_shader_cache_db/", ".cache/fontconfig/", ".local/state/buzzos/fallos/"]) { let p = h.join(s); if s.ends_with('/') { let _ = fs::create_dir_all(&p); } else { if let Some(q) = p.parent() { let _ = fs::create_dir_all(q); } let _ = fs::OpenOptions::new().append(true).create(true).open(&p); } w.push(p); }
    if d.visible { w.extend(visible()); w.extend(["/media", "/mnt", "/run/media"].map(PathBuf::from)); let t = h.join(".local/share/Trash"); let _ = fs::create_dir_all(&t); w.push(t); }
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|a| a.exists()).collect();
    match disco(&lee(&args), &w, &[h]) { Ok(true) => {} Ok(false) => eprintln!("este núcleo no limita el disco"), Err(e) => { eprintln!("no me puedo encerrar: {e}"); std::process::exit(126) } }
    if let Err(e) = criba(d.red) { eprintln!("no me puedo encerrar: {e}"); std::process::exit(126) }
}
// Abrir la carpeta en Archivos, imprimir o parar la música: lo hace un ayudante que se queda fuera y solo sabe eso
static FUERA: OnceLock<Mutex<UnixStream>> = OnceLock::new();
#[derive(Clone, Copy)] pub enum Abre { Carpeta = 1, Imprime = 2, CallaMusica = 3 }
fn orden(k: u8, p: &Path) -> Option<Command> {
    let (o, a): (&str, &[&str]) = match k { 1 if p.is_absolute() && p.is_dir() => ("buzz-files", &[]), 2 if p.is_absolute() && p.is_file() => ("buzz-printers", &["--print"]), 3 => ("buzz-music", &["--pause"]), _ => return None };
    let mut c = Command::new(o); c.args(a); if k != 3 { c.arg(p); } Some(c)
}
fn prepara_abrir() {
    use std::io::Read; let Ok((a, mut b)) = UnixStream::pair() else { return };
    match unsafe { libc::fork() } { 0 => {
        drop(a); unsafe { libc::signal(libc::SIGCHLD, libc::SIG_IGN); libc::prctl(libc::PR_SET_NAME, c"buzz-abre".as_ptr(), 0, 0, 0); } let mut t = [0u8; 3];
        while b.read_exact(&mut t).is_ok() { let mut p = vec![0; u16::from_le_bytes([t[1], t[2]]) as usize]; if b.read_exact(&mut p).is_err() { break; } if let Some(mut c) = orden(t[0], Path::new(&std::ffi::OsString::from_vec(p))) { let _ = c.spawn(); } } unsafe { libc::_exit(0) }
    } h if h > 0 => { let _ = FUERA.set(Mutex::new(a)); } _ => {} }
}
/// Si no hay ayudante (programa sin encerrar), se abre sin más
pub fn abre(k: Abre, p: &Path) -> io::Result<()> {
    let Some(f) = FUERA.get() else { return match orden(k as u8, p) { Some(mut c) => c.spawn().map(|mut h| { std::thread::spawn(move || h.wait()); }), None => Err(io::ErrorKind::NotFound.into()) } };
    let b = p.as_os_str().as_bytes(); let mut m = vec![k as u8]; m.extend(u16::try_from(b.len()).map_err(|_| io::ErrorKind::InvalidInput)?.to_le_bytes()); m.extend(b); f.lock().map_err(|_| io::ErrorKind::Other)?.write_all(&m)
}
#[cfg(test)] mod tests {
    use super::*;
    fn hijo(f: impl FnOnce() -> i32) -> i32 { let h = unsafe { libc::fork() }; if h == 0 { let r = f(); unsafe { libc::_exit(r) } } let mut e = 0; unsafe { libc::waitpid(h, &mut e, 0); } if libc::WIFEXITED(e) { libc::WEXITSTATUS(e) } else { 100 + libc::WTERMSIG(e) } }
    #[test] fn ayudante() {
        use std::os::unix::fs::PermissionsExt; let d = std::env::temp_dir().join(format!("abre-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); let f = d.join("buzz-files"); fs::write(&f, "#!/bin/sh\necho \"$1\" > \"$0.visto\"\n").unwrap(); fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        let g = d.clone(); let r = hijo(move || { std::env::set_var("PATH", format!("{}:/usr/bin:/bin", g.display())); prepara_abrir(); if disco(&[], &[], &[]).is_err() || criba(false).is_err() { return 1; } if abre(Abre::Carpeta, &g).is_err() || abre(Abre::Carpeta, "/no/existe".as_ref()).is_err() { return 2; } std::thread::sleep(std::time::Duration::from_millis(400)); 0 });
        assert_eq!(r, 0); assert_eq!(fs::read_to_string(d.join("buzz-files.visto")).unwrap().trim(), d.display().to_string()); let _ = fs::remove_dir_all(&d);
    }
    #[test] fn no_se_sale() {
        let d = std::env::temp_dir().join(format!("encierra-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let h = d.join("yo"); for x in [".ssh", ".config/buzz-shell", "Vídeos", "Fotos"] { fs::create_dir_all(h.join(x)).unwrap(); fs::write(h.join(x).join("a"), "1").unwrap(); }
        std::env::set_var("HOME", &h); let g = h.clone(); let r = hijo(move || {
            // la carpeta de pruebas cuelga de /tmp: aquí se dan solo las de casa y el sistema
            let mut l = visible(); l.extend(["/usr", "/bin", "/lib", "/lib64", "/etc", "/proc"].map(PathBuf::from)); l.push(g.join(".config/buzz-shell"));
            match disco(&l, &[g.join("Fotos"), "/dev/null".into()], &[g.clone()]) { Ok(false) => return 0, Err(_) => return 1, Ok(true) => {} } if criba(false).is_err() { return 2; }
            if fs::read(g.join(".ssh/a")).is_ok() { return 3; } if fs::read(g.join("Vídeos/a")).is_err() || fs::read(g.join(".config/buzz-shell/a")).is_err() || fs::read_dir(&g).is_err() { return 4; }
            if fs::write(g.join("Vídeos/b"), "2").is_ok() || fs::write(g.join(".bashrc"), "2").is_ok() || fs::rename(g.join("Vídeos/a"), g.join("Fotos/z")).is_ok() { return 5; } if fs::write(g.join("Fotos/b"), "2").is_err() || fs::rename(g.join("Fotos/b"), g.join("Fotos/c")).is_err() { return 6; }
            // un programa lanzado desde aquí sigue igual de encerrado
            if Command::new("/bin/cat").arg(g.join(".ssh/a")).stderr(std::process::Stdio::null()).status().map_or(true, |s| s.success()) { return 7; } if std::net::UdpSocket::bind("127.0.0.1:0").is_ok() { return 8; } if UnixStream::pair().is_err() { return 9; } if std::thread::spawn(|| 5).join().ok() != Some(5) { return 10; } 0 }); assert_eq!(r, 0);
        assert!(orden(1, &h.join("Fotos")).is_some() && orden(1, &h.join("Fotos/a")).is_none() && orden(1, Path::new("-x")).is_none() && orden(2, &h.join("Fotos/a")).is_some() && orden(9, &h).is_none()); let _ = fs::remove_dir_all(&d);
    }
}
