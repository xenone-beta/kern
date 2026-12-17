// FPS via Intel PresentMon (console build), placed next to kern.exe
use std::{collections::{HashMap, VecDeque}, io::{BufRead, BufReader}, process::{Child, Stdio}, sync::Mutex, thread, time::{Duration, Instant}};

#[derive(Default)]
struct Data { frames: HashMap<String, VecDeque<(Instant, f32)>> }

static CHILD: Mutex<Option<Child>> = Mutex::new(None);
static DATA: Mutex<Option<Data>> = Mutex::new(None);

pub fn start() -> Result<(), String> {
    stop();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("PresentMon.exe");
    if !exe.exists() { return Err("missing".into()); }
    let mut cmd = crate::hidden(exe);
    cmd.args(["--output_stdout", "--no_console_stats", "--stop_existing_session", "--session_name", "KernFPS", "--v1_metrics"])
        .stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(900));
    if let Ok(Some(_)) = child.try_wait() { return Err("admin".into()); }
    let out = child.stdout.take().ok_or("stdout")?;
    *DATA.lock().unwrap() = Some(Data::default());
    thread::spawn(move || {
        let (mut app_col, mut ms_col) = (None, None);
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let cols: Vec<&str> = line.split(',').collect();
            if ms_col.is_none() {
                app_col = cols.iter().position(|c| c.eq_ignore_ascii_case("Application"));
                ms_col = cols.iter().position(|c| c.eq_ignore_ascii_case("msBetweenPresents") || c.eq_ignore_ascii_case("FrameTime"));
                continue;
            }
            let (Some(a), Some(m)) = (app_col, ms_col) else { continue };
            let (Some(name), Some(ms)) = (cols.get(a), cols.get(m).and_then(|v| v.parse::<f32>().ok())) else { continue };
            if ms <= 0.0 || ["dwm.exe", "kern.exe", "msedgewebview2.exe"].contains(&name.to_lowercase().as_str()) { continue; }
            if let Some(d) = DATA.lock().unwrap().as_mut() {
                let q = d.frames.entry(name.to_string()).or_default();
                q.push_back((Instant::now(), ms));
                if q.len() > 10_000 { q.pop_front(); }
            }
        }
    });
    *CHILD.lock().unwrap() = Some(child);
    Ok(())
}

pub fn stop() {
    if let Some(mut c) = CHILD.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); }
    *DATA.lock().unwrap() = None;
}

/// (average FPS, 1% low) of the busiest app over the last 10 seconds
pub fn read() -> Option<(f32, f32)> {
    let mut guard = DATA.lock().unwrap();
    let d = guard.as_mut()?;
    for q in d.frames.values_mut() {
        while q.front().is_some_and(|(t, _)| t.elapsed() > Duration::from_secs(10)) { q.pop_front(); }
    }
    d.frames.retain(|_, q| !q.is_empty());
    let q = d.frames.values()
        .filter(|q| q.back().is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(2)))
        .max_by_key(|q| q.len())?;
    if q.len() < 10 { return None; }
    let mut ms: Vec<f32> = q.iter().map(|x| x.1).collect();
    ms.sort_by(f32::total_cmp);
    let avg = ms.iter().sum::<f32>() / ms.len() as f32;
    let p99 = ms[(ms.len() - 1) * 99 / 100];
    Some((1000.0 / avg, 1000.0 / p99))
}
