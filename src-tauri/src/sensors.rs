// CPU temperature from the bundled KernSensors helper (LibreHardwareMonitorLib + PawnIO)
use std::{io::{BufRead, BufReader}, process::Stdio, sync::{atomic::{AtomicU32, Ordering}, Mutex}, thread};
use tauri::{path::BaseDirectory, AppHandle, Manager};

static TEMP: AtomicU32 = AtomicU32::new(0);
static STDIN: Mutex<Option<std::process::ChildStdin>> = Mutex::new(None);

pub fn start(app: &AppHandle) {
    let Ok(exe) = app.path().resolve("resources/sensors/KernSensors.exe", BaseDirectory::Resource) else { return };
    if !exe.exists() || !crate::is_admin() { return; }
    let Ok(mut child) = crate::hidden(exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
    // the helper exits as soon as this pipe closes, i.e. when Kern quits
    *STDIN.lock().unwrap() = child.stdin.take();
    let Some(out) = child.stdout.take() else { return };
    thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(t) = line.trim().parse::<u32>() { TEMP.store(t, Ordering::Relaxed); }
        }
        TEMP.store(0, Ordering::Relaxed);
        let _ = child.wait();
    });
}

pub fn cpu_temp() -> Option<f32> {
    match TEMP.load(Ordering::Relaxed) { 0 => None, t => Some(t as f32) }
}
