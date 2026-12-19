// Self-update from GitHub Releases: download the installer, verify its SHA-256 and its Ed25519 signature, run it
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{io::Read, time::Duration};
use tauri::AppHandle;

const API: &str = "https://api.github.com/repos/xenone-beta/kern/releases/latest";
const PREFIX: &str = "https://github.com/xenone-beta/kern/releases/download/";

/// Ed25519 public key of the release signing key: 64 hex characters. The private key lives only in the CI secret
/// UPDATE_SIGNING_KEY. Updates refuse to install until this is set (docs/SIGNING.md). The SHA-256 from GitHub alone
/// proves the download is intact, not that it came from us: anyone who gets into the release could change both.
const UPDATE_PUBKEY: &str = "f6706b37f3b7422bd5ca3bdaf05d91f7bdd98b5e63a11db43ef72f7394b93fe8";

fn hex_key(h: &str) -> Option<[u8; 32]> {
    if h.len() != 64 || !h.is_ascii() { return None; }
    let mut k = [0u8; 32];
    for i in 0..32 { k[i] = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok()?; }
    Some(k)
}

fn verify(bytes: &[u8], sig: &[u8]) -> Result<(), String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let key = hex_key(UPDATE_PUBKEY).ok_or("update signing key is not configured")?;
    let vk = VerifyingKey::from_bytes(&key).map_err(|e| e.to_string())?;
    let sig = Signature::from_slice(sig).map_err(|_| "bad signature file".to_string())?;
    vk.verify_strict(bytes, &sig).map_err(|_| "bad signature".to_string())
}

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
    // fail before downloading hundreds of megabytes if there is nothing to verify against
    if hex_key(UPDATE_PUBKEY).is_none() { return Err("update signing key is not configured".into()); }
    let mut bytes = Vec::new();
    agent().get(&f.url).set("User-Agent", "Kern").call().map_err(|e| e.to_string())?
        .into_reader().take(500 << 20).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != f.sha256 { return Err("checksum mismatch".into()); }
    let mut sig = Vec::new();
    agent().get(&format!("{}.sig", f.url)).set("User-Agent", "Kern").call().map_err(|e| e.to_string())?
        .into_reader().take(256).read_to_end(&mut sig).map_err(|e| e.to_string())?;
    verify(&bytes, &sig)?;
    let path = std::env::temp_dir().join(format!("Kern-{}-{}-setup.exe", f.version, std::process::id()));
    // create_new: never write through a file or link somebody planted at this name
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    crate::hidden(&path).arg("--silent").spawn().map_err(|e| e.to_string())?;
    crate::kcore::shutdown();
    app.exit(0);
    Ok(())
}
