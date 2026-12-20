// Client for kern-core (the bundled privileged helper).
//  - talks to it over a named pipe that only SYSTEM and the current user can open (no TCP port, no shared secret)
//  - only trusts a server whose executable is a known kern-core.exe, so a process that grabbed the pipe name first is ignored
//  - the privileged copy of the core lives in %ProgramFiles%\Kern, which ordinary users cannot write to; the autostart task
//    and the "run as administrator" button launch that copy, never the one in the user-writable install folder
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap, fs::{File, OpenOptions}, io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Mutex}, thread, time::{Duration, Instant},
};
use tauri::AppHandle;

const PIPE: &str = r"\\.\pipe\kern-core-v1";
const TASK: &str = "KernCore";
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default)]
struct State {
    connected: bool, admin: bool, temp: Option<f32>, src: String, ver: String,
    fps: HashMap<u32, (f32, f32, Instant)>, tx: Option<File>, error: Option<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static WANT_FPS: AtomicBool = AtomicBool::new(false);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(Default::default))
}

#[derive(Serialize)]
pub struct Status { connected: bool, admin: bool, task: bool, driver: bool, outdated: bool, error: Option<String> }

/// kern-core.exe next to kern.exe (user-writable install folder): only ever started without privileges from here
fn core_exe() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?.with_file_name("kern-core.exe");
    p.exists().then_some(p)
}

/// The protected folder that holds the privileged copies
fn prog_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into())).join("Kern")
}

fn norm(p: &Path) -> String { p.to_string_lossy().replace('/', "\\").to_lowercase() }

// ---- the pipe -------------------------------------------------------------------------------------------------

fn open_pipe() -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    // Ask for exactly what the core's DACL grants: FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE.
    // read(true).write(true) would also ask for FILE_APPEND_DATA, which on a pipe is FILE_CREATE_PIPE_INSTANCE, and the
    // DACL withholds that on purpose, so Windows would answer "access denied".
    // SECURITY_IDENTIFICATION: even a fake server could not act with our identity.
    OpenOptions::new().access_mode(0x0010_0083).security_qos_flags(0x0001_0000).open(PIPE)
}

#[link(name = "kernel32")]
extern "system" {
    fn GetNamedPipeServerProcessId(h: isize, pid: *mut u32) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, buf: *mut u16, len: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
}

/// True only if the process on the other end of the pipe runs one of our kern-core.exe files
fn server_trusted(pipe: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    let mut allowed = vec![norm(&prog_dir().join("kern-core.exe"))];
    if let Some(p) = core_exe() { allowed.push(norm(&p)); }
    unsafe {
        let mut pid = 0u32;
        if GetNamedPipeServerProcessId(pipe.as_raw_handle() as isize, &mut pid) == 0 { return false; }
        let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION works across integrity levels
        if h == 0 { return false; }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        ok && allowed.contains(&String::from_utf16_lossy(&buf[..len as usize]).replace('/', "\\").to_lowercase())
    }
}

fn task_exists() -> bool {
    crate::hidden("schtasks").args(["/Query", "/TN", TASK]).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn start(_app: &AppHandle) {
    thread::spawn(move || {
        let mut last_spawn = Instant::now() - Duration::from_secs(60);
        loop {
            let stream = match open_pipe() {
                Ok(f) => f,
                Err(e) => {
                    match e.raw_os_error() {
                        // 2 = no such pipe: the core is not running.
                        // If the logon task exists it owns the privileged core: start it now instead of waiting for the next
                        // logon (an update or a crash leaves no core until then). Otherwise, or if the task cannot be
                        // started, run an unprivileged core from the install folder.
                        Some(2) if last_spawn.elapsed() > Duration::from_secs(15) => {
                            last_spawn = Instant::now();
                            let started = task_exists()
                                && crate::hidden("schtasks").args(["/Run", "/TN", TASK]).output().map(|o| o.status.success()).unwrap_or(false);
                            if !started { if let Some(exe) = core_exe() { let _ = crate::hidden(exe).spawn(); } }
                        }
                        // 5 = the pipe exists but we may not open it: a core of another account owns it
                        Some(5) => with(|s| s.error = Some("denied".into())),
                        _ => {}
                    }
                    thread::sleep(Duration::from_millis(1500));
                    continue;
                }
            };
            if !server_trusted(&stream) {
                with(|s| s.error = Some("identity".into()));
                thread::sleep(Duration::from_secs(5));
                continue;
            }
            let Ok(mut w) = stream.try_clone() else { continue };
            if WANT_FPS.load(Ordering::Relaxed) { let _ = writeln!(w, "fps 1"); }
            with(|s| { s.connected = true; s.tx = Some(w); s.error = None; });
            // the server is verified above; still drop anything that is not one of our short lines
            for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                if line.len() > 256 { break; }
                let line = String::from_utf8_lossy(&line).into_owned();
                let mut p = line.split_whitespace();
                with(|s| match p.next() {
                    Some("H") => { s.admin = p.next() == Some("1"); s.ver = p.next().unwrap_or("").to_string(); }
                    Some("T") => {
                        let d: i32 = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                        s.temp = (d > 0).then_some(d as f32);
                        s.src = p.next().unwrap_or("none").to_string();
                    }
                    Some("F") => {
                        if let (Some(pid), Some(a), Some(l)) = (p.next().and_then(|x| x.parse().ok()), p.next().and_then(|x| x.parse().ok()), p.next().and_then(|x| x.parse().ok())) {
                            s.fps.insert(pid, (a, l, Instant::now()));
                        }
                    }
                    Some("E") => s.error = p.next().map(str::to_string),
                    _ => {}
                });
            }
            with(|s| { s.connected = false; s.admin = false; s.temp = None; s.tx = None; s.fps.clear(); s.ver.clear(); });
        }
    });
}

fn send(cmd: &str) -> bool {
    with(|s| s.tx.as_mut().is_some_and(|t| writeln!(t, "{cmd}").is_ok()))
}

pub fn set_fps(on: bool) -> Result<(), String> {
    WANT_FPS.store(on, Ordering::Relaxed);
    if !send(if on { "fps 1" } else { "fps 0" }) { return Err("core".into()); }
    if on {
        thread::sleep(Duration::from_millis(900));
        if let Some(e) = with(|s| s.error.take()) { return Err(e); }
    }
    Ok(())
}

pub fn temp() -> (Option<f32>, String) { with(|s| (s.temp, s.src.clone())) }

pub fn fps(prefer: Option<u32>) -> Option<(f32, f32)> {
    with(|s| {
        s.fps.retain(|_, v| v.2.elapsed() < Duration::from_secs(4));
        let pick = prefer.and_then(|p| s.fps.get(&p)).or_else(|| s.fps.values().max_by(|a, b| a.0.total_cmp(&b.0)));
        pick.map(|v| (v.0, v.1))
    })
}

pub fn shutdown() { let _ = send("fps 0"); }

pub fn status() -> Status {
    // outdated: the privileged copy in Program Files is older than this Kern (an update replaces only the user copy)
    let (connected, admin, error, driver, outdated) =
        with(|s| (s.connected, s.admin, s.error.clone(), s.src == "driver", s.connected && !s.ver.is_empty() && s.ver != VERSION));
    Status { connected, admin, task: task_exists(), driver, outdated, error }
}

// ---- privileged installation ----------------------------------------------------------------------------------

fn run_script(script: &str) -> Result<(), String> {
    // The script runs in an elevated, hidden PowerShell. Nothing but the exit code gets out of that process, so a failing
    // step does `throw 'name'` and the wrapper turns the name into a code: hash 11, create 12, start 13, sig 14.
    let wrapped = format!(
        "try {{ {script} }} catch {{ $c=@{{hash=11;create=12;start=13;sig=14}}[$_.Exception.Message]; if (-not $c) {{ $c=1 }}; exit $c }}"
    );
    let out = crate::hidden("powershell").env("KERN_SCRIPT", wrapped)
        .args(["-NoProfile", "-Command",
               "$p=Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ErrorAction Stop -ArgumentList '-NoProfile','-Command',$env:KERN_SCRIPT; exit $p.ExitCode"])
        .output().map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(11) => Err("hash".into()),
        Some(12) => Err("create".into()),
        Some(13) => Err("start".into()),
        Some(14) => Err("sig".into()),
        _ => Err("cancelled".into()), // UAC refused, or the script failed in some other way
    }
}

fn safe(p: &Path) -> Result<String, String> {
    let s = p.to_string_lossy().to_string();
    if s.contains('\'') || s.contains('"') || s.contains('`') || s.contains('$') { return Err("path".into()); }
    Ok(s)
}

fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// PowerShell that copies `src` into the protected folder ($d) and checks the copy against the hash taken here.
/// The folder is protected, so once the copy is verified nobody without admin rights can change it any more.
fn copy_checked(src: &Path, name: &str) -> Result<String, String> {
    let (s, h) = (safe(src)?, sha256_file(src)?);
    Ok(format!(
        "Copy-Item -Force '{s}' (Join-Path $d '{name}'); \
         if ((Get-FileHash (Join-Path $d '{name}') -Algorithm SHA256).Hash.ToLower() -ne '{h}') {{ Remove-Item -Force (Join-Path $d '{name}'); throw 'hash' }}; "
    ))
}

/// Creates %ProgramFiles%\Kern: SYSTEM and Administrators full control, Users read and execute only (well-known SIDs, so any Windows language)
const PREP: &str = "$ErrorActionPreference='Stop'; $d=Join-Path $env:ProgramFiles 'Kern'; New-Item -ItemType Directory -Force $d | Out-Null; \
    icacls $d /inheritance:r | Out-Null; \
    icacls $d /grant:r '*S-1-5-18:(OI)(CI)F' | Out-Null; \
    icacls $d /grant:r '*S-1-5-32-544:(OI)(CI)F' | Out-Null; \
    icacls $d /grant:r '*S-1-5-32-545:(OI)(CI)RX' | Out-Null; ";

/// Puts the verified core into the protected folder
fn deploy_script() -> Result<String, String> {
    let core = core_exe().ok_or("missing")?;
    Ok(format!(
        "{PREP} Stop-Process -Name kern-core -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 500; {}",
        copy_checked(&core, "kern-core.exe")?
    ))
}

/// Restart the core with administrator rights (one UAC prompt), from the protected folder
pub fn elevate() -> Result<(), String> {
    let script = format!("{} Start-Process (Join-Path $d 'kern-core.exe')", deploy_script()?);
    send("quit");
    thread::sleep(Duration::from_millis(900));
    run_script(&script)
}

/// Starts the core with Windows, with highest privileges, without a prompt at every logon. The task runs the protected copy.
pub fn install_autostart() -> Result<(), String> {
    let script = format!(
        "{} $a=New-ScheduledTaskAction -Execute (Join-Path $d 'kern-core.exe'); $t=New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME; \
         $s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero); \
         $p=New-ScheduledTaskPrincipal -UserId $env:USERNAME -RunLevel Highest -LogonType Interactive; \
         Register-ScheduledTask {TASK} -Action $a -Trigger $t -Settings $s -Principal $p -Force | Out-Null; Start-ScheduledTask {TASK}",
        deploy_script()?
    );
    send("quit");
    run_script(&script)
}

pub fn remove_autostart() -> Result<(), String> {
    run_script(&format!(
        "Unregister-ScheduledTask {TASK} -Confirm:$false -ErrorAction SilentlyContinue; Stop-Process -Name kern-core -Force -ErrorAction SilentlyContinue; \
         Remove-Item -Force (Join-Path $env:ProgramFiles 'Kern\\kern-core.exe') -ErrorAction SilentlyContinue"
    ))
}

/// Registers and starts the experimental KCPUTemp driver from the protected folder. Windows refuses it unless the signature is trusted.
pub fn install_driver() -> Result<(), String> {
    let sys = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("KCPUTemp.sys");
    if !sys.exists() { return Err("missing".into()); }
    let script = format!(
        "{PREP} {} $sys=Join-Path $d 'KCPUTemp.sys'; sc.exe stop KCPUTemp | Out-Null; sc.exe delete KCPUTemp | Out-Null; \
         sc.exe create KCPUTemp type= kernel start= demand binPath= $sys | Out-Null; if ($LASTEXITCODE -ne 0) {{ throw 'create' }}; \
         sc.exe start KCPUTemp | Out-Null; $c=$LASTEXITCODE; \
         if ($c -ne 0) {{ sc.exe delete KCPUTemp | Out-Null; if ($c -eq 577) {{ throw 'sig' }}; throw 'start' }}",
        copy_checked(&sys, "KCPUTemp.sys")?
    );
    run_script(&script)
}
