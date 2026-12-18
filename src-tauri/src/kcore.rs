// Client for kern-core (the bundled privileged helper). Talks to it over 127.0.0.1 with a shared secret.
use serde::Serialize;
use std::{
    collections::HashMap, fs, io::{BufRead, BufReader, Write}, net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream},
    path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Mutex}, thread, time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

const PORT: u16 = 47631;
const TASK: &str = "KernCore";

#[derive(Default)]
struct State {
    connected: bool, admin: bool, temp: Option<f32>, src: String,
    fps: HashMap<u32, (f32, f32, Instant)>, tx: Option<TcpStream>, error: Option<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static WANT_FPS: AtomicBool = AtomicBool::new(false);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(Default::default))
}

#[derive(Serialize)]
pub struct Status { connected: bool, admin: bool, task: bool, driver: bool, error: Option<String> }

fn core_exe() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?.with_file_name("kern-core.exe");
    p.exists().then_some(p)
}

#[cfg(windows)]
#[link(name = "bcrypt")]
extern "system" {
    fn BCryptGenRandom(alg: usize, buf: *mut u8, len: u32, flags: u32) -> i32;
}

fn make_token() -> Option<String> {
    let mut b = [0u8; 24];
    #[cfg(windows)]
    if unsafe { BCryptGenRandom(0, b.as_mut_ptr(), 24, 2) } != 0 { return None; }
    #[cfg(not(windows))]
    return None;
    #[allow(unreachable_code)]
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn token(app: &AppHandle) -> Option<String> {
    let dir = app.path().app_data_dir().ok()?;
    let path = dir.join("core.token");
    if let Ok(t) = fs::read_to_string(&path) { if t.trim().len() >= 16 { return Some(t.trim().to_string()); } }
    fs::create_dir_all(&dir).ok()?;
    let t = make_token()?;
    fs::write(&path, &t).ok()?;
    Some(t)
}

fn task_exists() -> bool {
    crate::hidden("schtasks").args(["/Query", "/TN", TASK]).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn start(app: &AppHandle) {
    let Some(tok) = token(app) else { return };
    thread::spawn(move || {
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT));
        let mut last_spawn = Instant::now() - Duration::from_secs(60);
        loop {
            let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
                // not running: start an unprivileged core, unless the logon task is about to start a privileged one
                if last_spawn.elapsed() > Duration::from_secs(15) {
                    last_spawn = Instant::now();
                    if let Some(exe) = core_exe() { if !task_exists() { let _ = crate::hidden(exe).spawn(); } }
                }
                thread::sleep(Duration::from_millis(1500));
                continue;
            };
            let Ok(mut w) = stream.try_clone() else { continue };
            let _ = writeln!(w, "{tok}");
            if WANT_FPS.load(Ordering::Relaxed) { let _ = writeln!(w, "fps 1"); }
            with(|s| { s.connected = true; s.tx = Some(w); s.error = None; });
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let mut p = line.split_whitespace();
                with(|s| match p.next() {
                    Some("H") => s.admin = p.next() == Some("1"),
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
            with(|s| { s.connected = false; s.admin = false; s.temp = None; s.tx = None; s.fps.clear(); });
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
    let (connected, admin, error, driver) = with(|s| (s.connected, s.admin, s.error.clone(), s.src == "driver"));
    Status { connected, admin, task: task_exists(), driver, error }
}

/// Restart the core with administrator rights (one UAC prompt)
pub fn elevate() -> Result<(), String> {
    let exe = core_exe().ok_or("missing")?;
    send("quit");
    thread::sleep(Duration::from_millis(900));
    crate::run_elevated(&exe)
}

fn run_script(script: &str) -> Result<(), String> {
    // the whole script runs in an elevated PowerShell; paths inside are validated by the caller
    let out = crate::hidden("powershell").env("KERN_SCRIPT", script)
        .args(["-NoProfile", "-Command", "Start-Process powershell -Verb RunAs -Wait -ErrorAction Stop -ArgumentList '-NoProfile','-Command',$env:KERN_SCRIPT"])
        .output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err("cancelled".into()) }
}

fn safe(p: &std::path::Path) -> Result<String, String> {
    let s = p.to_string_lossy().to_string();
    if s.contains('\'') || s.contains('"') || s.contains('`') || s.contains('$') { return Err("path".into()); }
    Ok(s)
}

/// Starts the core with Windows, with highest privileges, without a prompt at every logon
pub fn install_autostart() -> Result<(), String> {
    let exe = safe(&core_exe().ok_or("missing")?)?;
    send("quit");
    run_script(&format!(
        "$a=New-ScheduledTaskAction -Execute '{exe}'; $t=New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME; \
         $s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero); \
         $p=New-ScheduledTaskPrincipal -UserId $env:USERNAME -RunLevel Highest -LogonType Interactive; \
         Register-ScheduledTask {TASK} -Action $a -Trigger $t -Settings $s -Principal $p -Force | Out-Null; Start-ScheduledTask {TASK}"
    ))
}

pub fn remove_autostart() -> Result<(), String> {
    run_script(&format!("Unregister-ScheduledTask {TASK} -Confirm:$false -ErrorAction SilentlyContinue"))
}

/// Registers and starts the experimental KCPUTemp driver. Windows refuses it unless the signature is trusted.
pub fn install_driver() -> Result<(), String> {
    let sys = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("KCPUTemp.sys");
    if !sys.exists() { return Err("missing".into()); }
    let sys = safe(&sys)?;
    run_script(&format!(
        "sc.exe stop KCPUTemp | Out-Null; sc.exe delete KCPUTemp | Out-Null; \
         sc.exe create KCPUTemp type= kernel start= demand binPath= '{sys}' | Out-Null; sc.exe start KCPUTemp | Out-Null"
    ))
}
