// Built-in benchmark, std only
use std::{fs, hint::black_box, io::Write, thread, time::{Duration, Instant}};

#[derive(serde::Serialize)]
pub struct Result_ { pub cpu_single: f64, pub cpu_multi: f64, pub ram_gbs: f64, pub disk_mbs: f64 }

fn spin() -> f64 {
    let (t, mut n, mut x) = (Instant::now(), 0u64, 0x9E3779B97F4A7C15u64);
    while t.elapsed() < Duration::from_millis(1500) {
        for _ in 0..100_000 { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x = black_box(x); }
        n += 100_000;
    }
    n as f64 / t.elapsed().as_secs_f64() / 1e6
}

pub fn run() -> Result<Result_, String> {
    let cpu_single = spin();
    let cores = thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let hs: Vec<_> = (0..cores).map(|_| thread::spawn(spin)).collect();
    let cpu_multi = hs.into_iter().filter_map(|h| h.join().ok()).sum();

    let src = vec![7u8; 128 << 20];
    let mut dst = vec![1u8; 128 << 20];
    let t = Instant::now();
    for _ in 0..8 { dst.copy_from_slice(black_box(&src)); black_box(&dst); }
    let ram_gbs = 1.0 / t.elapsed().as_secs_f64();

    let path = std::env::temp_dir().join(format!("kern-bench-{}.tmp", std::process::id()));
    let disk = (|| -> std::io::Result<f64> {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
        let t = Instant::now();
        for _ in 0..2 { f.write_all(&src)?; }
        f.sync_all()?;
        Ok(256.0 / t.elapsed().as_secs_f64())
    })();
    let _ = fs::remove_file(&path);
    Ok(Result_ { cpu_single, cpu_multi, ram_gbs, disk_mbs: disk.map_err(|e| e.to_string())? })
}
