#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::{
    fs, io::{Cursor, Read, Write}, path::{Path, PathBuf}, process::Command, thread,
};
use tauri::{AppHandle, Emitter, Manager};

static PAYLOAD: &[u8] = include_bytes!("../payload.zip");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UKEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kern";
const RUNKEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const MANIFEST: &str = "uninstall.json";

#[derive(Serialize, Deserialize, Clone)]
struct Opts { dir: String, desktop: bool, menu: bool, autostart: bool, lang: String, accent: String }

#[derive(Serialize, Deserialize, Default)]
struct Manifest { files: Vec<String>, opts: Option<Opts> }

#[derive(Serialize)]
struct Installed { dir: String, version: String }

#[derive(Serialize)]
struct State { version: String, installed: Option<Installed>, opts: Opts }

#[derive(Serialize, Clone)]
struct Progress { pct: f32, step: u8 }

fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}

fn reg_get(key: &str, name: &str) -> Option<String> {
    let out = hidden("reg").args(["query", key, "/v", name]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.contains("REG_SZ"))?;
    Some(line.split_once("REG_SZ")?.1.trim().to_string())
}

fn reg_set(key: &str, name: &str, value: &str) {
    let _ = hidden("reg").args(["add", key, "/v", name, "/t", "REG_SZ", "/d", value, "/f"]).output();
}

fn default_dir() -> String {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| r"C:\Users\Public".into());
    format!(r"{base}\Programs\Kern")
}

fn default_opts() -> Opts {
    Opts { dir: default_dir(), desktop: true, menu: true, autostart: false, lang: "ru".into(), accent: "ochre".into() }
}

/// Always installs into a folder called Kern, so uninstall can never touch a user's own folder
fn clean_dir(dir: &str) -> Result<PathBuf, String> {
    let d = dir.trim();
    if d.is_empty() || d.contains('"') || d.contains('%') || !Path::new(d).is_absolute() { return Err("dir".into()); }
    let mut p = PathBuf::from(d);
    if p.parent().is_none() { return Err("dir".into()); }
    if !p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("kern")) { p.push("Kern"); }
    Ok(p)
}

fn read_manifest(dir: &Path) -> Manifest {
    fs::read_to_string(dir.join(MANIFEST)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[tauri::command]
fn state() -> State {
    let installed = reg_get(UKEY, "InstallLocation").filter(|d| Path::new(d).join("kern.exe").exists()).map(|dir| Installed {
        version: reg_get(UKEY, "DisplayVersion").unwrap_or_default(), dir,
    });
    let opts = installed.as_ref().and_then(|i| read_manifest(Path::new(&i.dir)).opts).unwrap_or_else(default_opts);
    State { version: VERSION.into(), installed, opts }
}

#[tauri::command(async)]
fn browse(start: String) -> Option<String> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.SelectedPath=$env:START; if($d.ShowDialog() -eq 'OK'){$d.SelectedPath}";
    let out = hidden("powershell").env("START", start).args(["-NoProfile", "-STA", "-Command", script]).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn shortcut(kind: &str, target: &Path, remove: bool) {
    let script = "$d=[Environment]::GetFolderPath($env:KIND); $l=Join-Path $d 'Kern.lnk'; if($env:REMOVE -eq '1'){Remove-Item $l -ErrorAction SilentlyContinue}else{$s=(New-Object -ComObject WScript.Shell).CreateShortcut($l); $s.TargetPath=$env:TGT; $s.WorkingDirectory=Split-Path $env:TGT; $s.Save()}";
    let _ = hidden("powershell").env("KIND", kind).env("TGT", target).env("REMOVE", if remove { "1" } else { "0" })
        .args(["-NoProfile", "-Command", script]).output();
}

fn stop_kern() {
    for n in ["kern.exe", "kern-core.exe"] { let _ = hidden("taskkill").args(["/F", "/IM", n]).output(); }
    thread::sleep(std::time::Duration::from_millis(700));
}

fn do_install(app: Option<&AppHandle>, o: &Opts, write_prefs: bool) -> Result<(), String> {
    let emit = |pct: f32, step: u8| { if let Some(a) = app { let _ = a.emit("progress", Progress { pct, step }); } };
    let dir = clean_dir(&o.dir)?;
    emit(2.0, 0);
    stop_kern();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    emit(6.0, 1);
    let mut zip = zip::ZipArchive::new(Cursor::new(PAYLOAD)).map_err(|e| e.to_string())?;
    let total: u64 = (0..zip.len()).filter_map(|i| zip.by_index(i).ok().map(|f| f.size())).sum::<u64>().max(1);
    let (mut done, mut files) = (0u64, Vec::new());
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().replace('\\', "/");
        if f.is_dir() || name.starts_with('/') || name.split('/').any(|p| p == ".." || p.contains(':')) { continue; }
        let path = dir.join(&name);
        if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        let mut out = fs::File::create(&path).map_err(|e| format!("{name}: {e}"))?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            emit(6.0 + 74.0 * done as f32 / total as f32, 1);
        }
        files.push(name);
    }

    emit(84.0, 2);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let setup_copy = dir.join("KernSetup.exe");
    if me != setup_copy { fs::copy(&me, &setup_copy).map_err(|e| e.to_string())?; }
    files.push("KernSetup.exe".into());
    let kern = dir.join("kern.exe");
    let dirs = dir.to_string_lossy().to_string();
    reg_set(UKEY, "DisplayName", "Kern");
    reg_set(UKEY, "DisplayVersion", VERSION);
    reg_set(UKEY, "Publisher", "xenone-beta");
    reg_set(UKEY, "InstallLocation", &dirs);
    reg_set(UKEY, "DisplayIcon", &kern.to_string_lossy());
    reg_set(UKEY, "UninstallString", &format!("\"{}\" --uninstall", setup_copy.to_string_lossy()));
    shortcut("Desktop", &kern, !o.desktop);
    shortcut("Programs", &kern, !o.menu);
    if o.autostart { reg_set(RUNKEY, "Kern", &format!("\"{}\"", kern.to_string_lossy())); }
    else { let _ = hidden("reg").args(["delete", RUNKEY, "/v", "Kern", "/f"]).output(); }
    fs::write(dir.join(MANIFEST), serde_json::to_string(&Manifest { files, opts: Some(o.clone()) }).unwrap()).map_err(|e| e.to_string())?;

    emit(94.0, 3);
    if write_prefs {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let p = Path::new(&appdata).join("dev.kern.monitor");
            let _ = fs::create_dir_all(&p);
            let _ = fs::write(p.join("install.json"), serde_json::json!({ "lang": o.lang, "accent": o.accent }).to_string());
        }
    }
    emit(100.0, 4);
    Ok(())
}

#[tauri::command(async)]
fn install(app: AppHandle, opts: Opts) -> Result<(), String> { do_install(Some(&app), &opts, true) }

#[tauri::command(async)]
fn uninstall(dir: String) -> Result<(), String> {
    let dir = clean_dir(&dir)?;
    stop_kern();
    let m = read_manifest(&dir);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut dirs = std::collections::BTreeSet::new();
    for f in &m.files {
        let p = dir.join(f);
        if p == me { continue; }
        let _ = fs::remove_file(&p);
        let mut parent = p.parent();
        while let Some(d) = parent { if d == dir { break; } dirs.insert(d.to_path_buf()); parent = d.parent(); }
    }
    for d in dirs.iter().rev() { let _ = fs::remove_dir(d); }
    let _ = fs::remove_file(dir.join(MANIFEST));
    shortcut("Desktop", &dir.join("kern.exe"), true);
    shortcut("Programs", &dir.join("kern.exe"), true);
    let _ = hidden("reg").args(["delete", RUNKEY, "/v", "Kern", "/f"]).output();
    let _ = hidden("schtasks").args(["/Delete", "/TN", "KernCore", "/F"]).output();
    let _ = hidden("reg").args(["delete", UKEY, "/f"]).output();
    // the running setup deletes itself after exit
    let cmd = format!("ping 127.0.0.1 -n 3 >nul & del /F /Q \"{}\" & rmdir \"{}\"", me.display(), dir.display());
    let _ = hidden("cmd").args(["/C", &cmd]).spawn();
    Ok(())
}

#[tauri::command]
fn launch(dir: String) {
    if let Ok(d) = clean_dir(&dir) { let _ = Command::new(d.join("kern.exe")).current_dir(&d).spawn(); }
}

#[tauri::command]
fn wants_uninstall() -> bool { std::env::args().any(|a| a == "--uninstall") }

#[tauri::command]
fn window_action(window: tauri::WebviewWindow, action: String) {
    let _ = if action == "minimize" { window.minimize() } else { window.app_handle().exit(0); Ok(()) };
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let silent = args.iter().any(|a| a == "--silent");
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![state, browse, install, uninstall, launch, window_action, wants_uninstall])
        .setup(move |app| {
            if silent {
                // used by Kern's self-update: keep the saved options, reinstall, relaunch
                let st = state();
                let handle = app.handle().clone();
                thread::spawn(move || {
                    let mut o = st.opts;
                    if let Some(i) = &st.installed { o.dir = i.dir.clone(); }
                    if do_install(None, &o, false).is_ok() { launch(o.dir); }
                    handle.exit(0);
                });
            } else if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kern Setup");
}
