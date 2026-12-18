// Self-update from GitHub Releases: download the installer, verify its SHA-256, run it
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{io::Read, time::Duration};
use tauri::AppHandle;

const API: &str = "https://api.github.com/repos/xenone-beta/kern/releases/latest";
const PREFIX: &str = "https://github.com/xenone-beta/kern/releases/download/";

#[derive(Serialize)]
pub struct Info { version: String, notes: String }
struct Found { version: String, url: String, sha256: String, notes: String }

fn parts(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).build()
}

fn find(current: &str) -> Result<Option<Found>, String> {
    let body = agent().get(API).set("User-Agent", "Kern").call().map_err(|e| e.to_string())?
        .into_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let version = v["tag_name"].as_str().ok_or("no tag")?.trim_start_matches('v').to_string();
    if parts(&version) <= parts(current) { return Ok(None); }
    for a in v["assets"].as_array().ok_or("no assets")? {
        let url = a["browser_download_url"].as_str().unwrap_or("");
        let digest = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:"));
        if let Some(d) = digest {
            if url.starts_with(PREFIX) && url.ends_with("-setup.exe") {
                return Ok(Some(Found { version, url: url.to_string(), sha256: d.to_lowercase(), notes: v["body"].as_str().unwrap_or("").chars().take(4000).collect() }));
            }
        }
    }
    Err("no verifiable installer".into())
}

#[tauri::command(async)]
pub fn check_update(app: AppHandle) -> Result<Option<Info>, String> {
    Ok(find(&app.package_info().version.to_string())?.map(|f| Info { version: f.version, notes: f.notes }))
}

#[tauri::command(async)]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    let f = find(&app.package_info().version.to_string())?.ok_or("up to date")?;
    let mut bytes = Vec::new();
    agent().get(&f.url).set("User-Agent", "Kern").call().map_err(|e| e.to_string())?
        .into_reader().take(500 << 20).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != f.sha256 { return Err("checksum mismatch".into()); }
    let path = std::env::temp_dir().join(format!("Kern-{}-{}-setup.exe", f.version, std::process::id()));
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    crate::hidden(&path).arg("--silent").spawn().map_err(|e| e.to_string())?;
    crate::kcore::shutdown();
    app.exit(0);
    Ok(())
}
