// kern-core: the privileged helper of Kern. Computes FPS (ETW) and CPU temperature and serves them,
// read-only, to Kern on 127.0.0.1. No third-party code, no network beyond the loopback interface.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fps;
mod thermal;

use std::{
    fs, io::{BufRead, BufReader, ErrorKind, Write}, net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream}, path::PathBuf,
    process, thread, time::Duration,
};

const PORT: u16 = 47631;
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn token_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var("APPDATA").ok()?).join("dev.kern.monitor").join("core.token"))
}

fn token() -> Option<String> {
    let t = fs::read_to_string(token_path()?).ok()?.trim().to_string();
    (t.len() >= 16).then_some(t)
}

fn serve(mut out: TcpStream) -> std::io::Result<()> {
    out.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut input = BufReader::new(out.try_clone()?);
    let mut line = String::new();
    // the first line must be the shared secret; anything else is dropped
    input.read_line(&mut line)?;
    match token() { Some(t) if t == line.trim() => {} _ => return Ok(()) }
    writeln!(out, "H {} {}", thermal::is_admin() as u8, VERSION)?;
    line.clear();
    let mut tick = 0u32;
    loop {
        match input.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                match line.trim() {
                    "fps 1" => if let Err(e) = fps::start() { writeln!(out, "E {e}")?; },
                    "fps 0" => fps::stop(),
                    "quit" => { fps::stop(); process::exit(0) }
                    _ => {}
                }
                line.clear();
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        tick += 1;
        if tick % 3 == 0 {
            let (deg, src) = thermal::read();
            writeln!(out, "T {deg} {src}")?;
        }
        if tick % 2 == 0 {
            for (pid, avg, low) in fps::snapshot() { writeln!(out, "F {pid} {avg:.1} {low:.1}")?; }
        }
    }
    Ok(())
}

fn main() {
    // one instance only: the port is the lock
    let Ok(listener) = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, PORT)) else { return };
    for conn in listener.incoming().flatten() {
        // one client at a time; the metrics stop when it goes away
        thread::scope(|_| { let _ = serve(conn); });
        fps::stop();
    }
}
