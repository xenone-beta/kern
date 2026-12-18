#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bench;
mod fps;
mod sensors;
mod update;
#[cfg(windows)]
mod amd;
#[cfg(windows)]
mod win;

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
}

pub(crate) fn is_admin() -> bool {
    #[cfg(windows)]
    return unsafe { IsUserAnAdmin() != 0 };
    #[cfg(not(windows))]
    false
}

#[tauri::command]
fn install_prefs(app: AppHandle) -> String {
    app.path().app_data_dir().ok()
        .and_then(|d| std::fs::read_to_string(d.join("install.json")).ok())
        .unwrap_or_default()
}

#[tauri::command]
fn admin_status() -> bool { is_admin() }

fn run_elevated(path: &std::path::Path) -> Result<(), String> {
    // path goes through an env var, never into the script text; Windows shows the UAC prompt
    let out = hidden("powershell").env("KERN_RUN", path)
        .args(["-NoProfile", "-Command", "Start-Process -FilePath $env:KERN_RUN -Verb RunAs -ErrorAction Stop"])
        .output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err("cancelled".into()) }
}

#[tauri::command(async)]
fn relaunch_admin(app: AppHandle) -> Result<(), String> {
    run_elevated(&std::env::current_exe().map_err(|e| e.to_string())?)?;
    fps::stop();
    app.exit(0);
    Ok(())
}

#[tauri::command(async)]
fn install_driver(app: AppHandle) -> Result<(), String> {
    let p = app.path().resolve("resources/PawnIO_setup.exe", tauri::path::BaseDirectory::Resource).map_err(|e| e.to_string())?;
    if !p.exists() { return Err("missing".into()); }
    run_elevated(&p)
}

#[tauri::command]
fn open_link(which: String) {
    let url = match which.as_str() {
        "repo" => "https://github.com/xenone-beta/kern",
        "releases" => "https://github.com/xenone-beta/kern/releases",
        "issues" => "https://github.com/xenone-beta/kern/issues",
        _ => return,
    };
    let _ = hidden("explorer").arg(url).spawn();
}

use nvml_wrapper::{enum_wrappers::device::TemperatureSensor, Nvml};
use serde::Serialize;
use std::{collections::HashMap, sync::Mutex, thread, time::{Duration, Instant}};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use std::{ffi::OsStr, net::{SocketAddr, TcpStream}, process::Command, sync::atomic::{AtomicU32, Ordering}};
use tauri::{menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, LogicalSize, PhysicalPosition};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;

const PROTECTED: &[&str] = &[
    "system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe",
    "services.exe", "lsass.exe", "svchost.exe", "dwm.exe", "explorer.exe", "fontdrvhost.exe",
    "memory compression", "system idle process", "msmpeng.exe", "kern.exe", "msedgewebview2.exe",
];

fn protected(name: &str) -> bool {
    PROTECTED.contains(&name.to_lowercase().as_str())
}

struct Config { cpu_limit: f32, gpu_limit: f32, title: String }

#[derive(Serialize, Clone)]
struct Proc { name: String, path: Option<String>, cpu: f32, ram: u64, protected: bool }

#[derive(Serialize, Clone)]
struct Disk { name: String, used: u64, total: u64 }

#[derive(Serialize)]
struct Hardware { cpu: String, threads: usize, ram: u64, gpus: Vec<String>, os: String }

// ping in ms, 0 = no answer
static PING: AtomicU32 = AtomicU32::new(0);

pub(crate) fn hidden(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    c
}

#[derive(Serialize, Clone)]
struct Stats {
    cpu: f32, threads: usize, cpu_temp: Option<f32>,
    gpu: Option<f32>, gpu_temp: Option<f32>, gpu_name: Option<String>,
    ram_used: u64, ram_total: u64, procs: Vec<Proc>,
    disks: Vec<Disk>, down: f64, up: f64, ping: u32,
    fps: Option<f32>, fps_low: Option<f32>, game: Option<String>,
}

#[derive(Default)]
struct Lhm { cpu_temp: Option<f32>, gpu_temp: Option<f32>, gpu_load: Option<f32> }

// LibreHardwareMonitor web server: CPU temps, plus AMD / Intel GPU data
fn walk(v: &serde_json::Value, out: &mut Lhm) {
    let text = v["Text"].as_str().unwrap_or("");
    let kind = v["Type"].as_str().unwrap_or("");
    let val = v["Value"].as_str()
        .and_then(|s| s.split_whitespace().next())
        .and_then(|s| s.replace(',', ".").parse::<f32>().ok());
    match (kind, text) {
        ("Temperature", "CPU Package" | "Core (Tctl/Tdie)" | "Core (Tctl)") => out.cpu_temp = out.cpu_temp.or(val),
        ("Temperature", "GPU Core") => out.gpu_temp = out.gpu_temp.or(val),
        ("Load", "GPU Core") => out.gpu_load = out.gpu_load.or(val),
        _ => {}
    }
    if let Some(children) = v["Children"].as_array() {
        for c in children { walk(c, out); }
    }
}

fn read_lhm(agent: &ureq::Agent) -> Lhm {
    let mut out = Lhm::default();
    if let Ok(body) = agent.get("http://127.0.0.1:8085/data.json").call()
        .map_err(|_| ()).and_then(|r| r.into_string().map_err(|_| ())) {
        if let Ok(v) = serde_json::from_str(&body) { walk(&v, &mut out); }
    }
    out
}

#[tauri::command]
fn set_config(cfg: State<Mutex<Config>>, cpu_limit: f32, gpu_limit: f32, title: String) {
    *cfg.lock().unwrap() = Config { cpu_limit, gpu_limit, title };
}

fn running(name: &str) -> bool {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| p.name().to_string_lossy() == name)
}

/// Soft close sends WM_CLOSE (taskkill without /F); force is a separate, explicit step.
#[tauri::command(async)]
fn close_app(name: String, force: bool) -> Result<String, String> {
    if protected(&name) { return Err("protected".into()); }
    let mut cmd = hidden("taskkill");
    cmd.args(["/IM", &name]);
    if force { cmd.args(["/F", "/T"]); }
    cmd.output().map_err(|e| e.to_string())?;
    for _ in 0..8 {
        if !running(&name) { return Ok("closed".into()); }
        thread::sleep(Duration::from_millis(400));
    }
    Ok("running".into())
}

#[tauri::command(async)]
fn detect_hardware() -> Hardware {
    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();
    let gpus = hidden("powershell")
        .args(["-NoProfile", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-CimInstance Win32_VideoController).Name"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    Hardware {
        cpu: sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        threads: sys.cpus().len(),
        ram: sys.total_memory(),
        gpus,
        os: System::long_os_version().unwrap_or_default(),
    }
}

#[tauri::command(async)]
fn app_icon(path: String) -> Option<String> {
    if !std::path::Path::new(&path).is_file() { return None; }
    // path goes through an env var, never into the script text
    let script = "Add-Type -AssemblyName System.Drawing; $i=[System.Drawing.Icon]::ExtractAssociatedIcon($env:KERN_ICON); $m=New-Object IO.MemoryStream; $i.ToBitmap().Save($m,[System.Drawing.Imaging.ImageFormat]::Png); [Convert]::ToBase64String($m.ToArray())";
    let o = hidden("powershell").env("KERN_ICON", &path).args(["-NoProfile", "-Command", script]).output().ok()?;
    let b64 = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !b64.is_empty()).then(|| format!("data:image/png;base64,{b64}"))
}

#[tauri::command(async)]
fn set_fps(on: bool) -> Result<(), String> {
    if on { fps::start() } else { fps::stop(); Ok(()) }
}

#[tauri::command]
fn place_hud(app: AppHandle, corner: String) {
    let Some(w) = app.get_webview_window("overlay") else { return };
    let Ok(Some(m)) = w.primary_monitor() else { return };
    let Ok(size) = w.outer_size() else { return };
    let (pos, area) = (m.position(), m.size());
    let gap = (16.0 * m.scale_factor()) as i32;
    let x = if corner.ends_with('r') { pos.x + area.width as i32 - size.width as i32 - gap } else { pos.x + gap };
    let y = if corner.starts_with('b') { pos.y + area.height as i32 - size.height as i32 - gap * 4 } else { pos.y + gap };
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

#[tauri::command]
fn window_action(window: tauri::WebviewWindow, action: String) {
    let _ = match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() },
        _ => window.hide(),
    };
}

#[tauri::command]
fn set_compact(window: tauri::WebviewWindow, on: bool) {
    let _ = window.unmaximize();
    if on {
        let _ = window.set_min_size(Some(LogicalSize::new(300.0, 420.0)));
        let _ = window.set_size(LogicalSize::new(320.0, 540.0));
    } else {
        let _ = window.set_size(LogicalSize::new(1080.0, 800.0));
        let _ = window.set_min_size(Some(LogicalSize::new(900.0, 600.0)));
    }
    let _ = window.set_always_on_top(on);
}

const NOT_GAMES: &[&str] = &[
    "explorer.exe", "kern.exe", "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "browser.exe", "brave.exe",
    "vlc.exe", "powerpnt.exe", "code.exe", "applicationframehost.exe", "searchhost.exe", "lockapp.exe",
];

#[cfg(windows)]
fn foreground() -> Option<u32> { win::fullscreen_pid() }
#[cfg(not(windows))]
fn foreground() -> Option<u32> { None }

#[cfg(windows)]
fn current_game(sys: &System) -> Option<String> {
    let p = sys.process(sysinfo::Pid::from_u32(win::fullscreen_pid()?))?;
    let name = p.name().to_string_lossy().to_string();
    (!NOT_GAMES.contains(&name.to_lowercase().as_str())).then_some(name)
}
#[cfg(not(windows))]
fn current_game(_: &System) -> Option<String> { let _ = NOT_GAMES; None }

#[tauri::command(async)]
fn benchmark() -> Result<bench::Result_, String> { bench::run() }

#[tauri::command]
fn set_overlay(app: AppHandle, on: bool) -> bool {
    let Some(w) = app.get_webview_window("overlay") else { return false };
    let was = w.is_visible().unwrap_or(false);
    if on != was { toggle(&app); }
    was
}

#[tauri::command]
fn set_hotkey(app: AppHandle, combo: String) -> Result<(), String> {
    let gs = app.global_shortcut();
    let mut current = HOTKEY.lock().unwrap();
    let _ = gs.unregister_all();
    if let Err(e) = bind(&app, &combo) {
        let _ = bind(&app, &current);
        return Err(e);
    }
    *current = combo;
    Ok(())
}

static HOTKEY: Mutex<String> = Mutex::new(String::new());

fn bind(app: &AppHandle, combo: &str) -> Result<(), String> {
    app.global_shortcut().on_shortcut(combo, |app, _, ev| {
        if ev.state() == ShortcutState::Pressed { toggle(app); }
    }).map_err(|e| e.to_string())
}

fn toggle(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_ignore_cursor_events(true);
        }
    }
}

#[tauri::command]
fn toggle_overlay(app: AppHandle) { toggle(&app); }

fn sampler(app: AppHandle) {
    let mut sys = System::new();
    let nvml = Nvml::init().ok();
    #[cfg(windows)]
    let pdh = win::GpuLoad::new();
    #[cfg(windows)]
    let amd = amd::Amd::new();
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_millis(500)).build();
    let mut last_alert: Option<Instant> = None;
    let mut nets = Networks::new_with_refreshed_list();
    let mut disks = Disks::new_with_refreshed_list();
    let mut tick = Instant::now();
    thread::spawn(|| loop {
        let addr = SocketAddr::from(([1, 1, 1, 1], 443));
        let t = Instant::now();
        let ms = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map(|_| (t.elapsed().as_millis() as u32).max(1)).unwrap_or(0);
        PING.store(ms, Ordering::Relaxed);
        thread::sleep(Duration::from_secs(3));
    });
    loop {
        nets.refresh(true);
        disks.refresh(true);
        let secs = tick.elapsed().as_secs_f64().max(0.1);
        tick = Instant::now();
        let (down, up) = nets.values().fold((0u64, 0u64), |a, n| (a.0 + n.received(), a.1 + n.transmitted()));
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let threads = sys.cpus().len().max(1);
        let mut map: HashMap<String, Proc> = HashMap::new();
        for p in sys.processes().values() {
            let name = p.name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("system idle process") { continue; }
            let e = map.entry(name.clone()).or_insert(Proc { protected: protected(&name), path: p.exe().map(|x| x.to_string_lossy().to_string()), name, cpu: 0.0, ram: 0 });
            e.cpu += p.cpu_usage() / threads as f32;
            e.ram += p.memory();
        }
        let mut procs: Vec<Proc> = map.into_values().collect();
        procs.sort_by(|a, b| {
            let score = |p: &Proc| p.cpu + p.ram as f32 / sys.total_memory().max(1) as f32 * 100.0;
            score(b).total_cmp(&score(a))
        });
        procs.truncate(15);

        let lhm = read_lhm(&agent);
        let (mut gpu, mut gpu_temp, mut gpu_name) = (lhm.gpu_load, lhm.gpu_temp, None);
        // with several NVIDIA cards, take the one with the most memory
        let best = nvml.as_ref().and_then(|n| {
            (0..n.device_count().ok()?).filter_map(|i| n.device_by_index(i).ok())
                .max_by_key(|d| d.memory_info().map(|m| m.total).unwrap_or(0))
        });
        if let Some(d) = best {
            if let Ok(u) = d.utilization_rates() { gpu = Some(u.gpu as f32); }
            if let Ok(t) = d.temperature(TemperatureSensor::Gpu) { gpu_temp = Some(t as f32); }
            gpu_name = d.name().ok();
        }

        // any vendor, no extra software
        #[cfg(windows)]
        if gpu.is_none() { gpu = pdh.as_ref().and_then(|p| p.read()); }
        #[cfg(windows)]
        if gpu_temp.is_none() { gpu_temp = amd.as_ref().and_then(|a| a.temp()); }
        let frames = fps::read(foreground());
        let stats = Stats {
            disks: disks.list().iter().map(|d| Disk {
                name: d.mount_point().to_string_lossy().to_string(),
                used: d.total_space().saturating_sub(d.available_space()), total: d.total_space(),
            }).filter(|d| d.total > 0).collect(),
            down: down as f64 / secs, up: up as f64 / secs, ping: PING.load(Ordering::Relaxed),
            game: current_game(&sys),
            fps: frames.map(|f| f.0), fps_low: frames.map(|f| f.1),
            cpu: sys.global_cpu_usage(), threads, cpu_temp: sensors::cpu_temp().or(lhm.cpu_temp),
            gpu, gpu_temp, gpu_name,
            ram_used: sys.used_memory(), ram_total: sys.total_memory(), procs,
        };

        let alert = {
            let state = app.state::<Mutex<Config>>();
            let c = state.lock().unwrap();
            let mut parts = vec![];
            if let Some(t) = stats.cpu_temp.filter(|t| *t >= c.cpu_limit) { parts.push(format!("CPU {t:.0} °C")); }
            if let Some(t) = stats.gpu_temp.filter(|t| *t >= c.gpu_limit) { parts.push(format!("GPU {t:.0} °C")); }
            (!parts.is_empty()).then(|| (c.title.clone(), parts.join("  ·  ")))
        };
        if let Some((title, body)) = alert {
            if last_alert.map_or(true, |t| t.elapsed() > Duration::from_secs(120)) {
                let _ = app.notification().builder().title(title).body(body).show();
                last_alert = Some(Instant::now());
            }
        }

        let _ = app.emit("stats", stats);
        thread::sleep(Duration::from_millis(1500));
    }
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(Config { cpu_limit: 90.0, gpu_limit: 85.0, title: "Kern".into() }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![set_config, close_app, toggle_overlay, detect_hardware, app_icon, set_fps, place_hud, window_action, set_compact, benchmark, set_overlay, set_hotkey, admin_status, install_prefs, relaunch_admin, install_driver, open_link, update::check_update, update::install_update])
        .setup(|app| {
            *HOTKEY.lock().unwrap() = "ctrl+shift+k".into();
            if let Err(e) = bind(app.handle(), "ctrl+shift+k") { eprintln!("shortcut unavailable: {e}"); }
            let show = MenuItem::with_id(app, "show", "Kern", true, None::<&str>)?;
            let hud = MenuItem::with_id(app, "hud", "HUD", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Выход / Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &hud, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Kern")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main(app),
                    "hud" => toggle(app),
                    "quit" => { fps::stop(); app.exit(0) }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            sensors::start(app.handle());
            let handle = app.handle().clone();
            thread::spawn(move || sampler(handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running Kern")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event { fps::stop(); }
        });
}
