// kern-core: the privileged helper of Kern. Computes FPS (ETW) and CPU temperature and serves them,
// read-only, to Kern over a named pipe that only SYSTEM and the current user can open (see pipe.rs).
// No third-party code, no network.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fps;
mod pipe;
mod thermal;

use std::{io, process, thread, time::Duration};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_CHUNK: usize = 64; // the longest valid command is "fps 1"
const MAX_PENDING: usize = 256; // a "line" longer than this never ends: drop the client

fn serve(pipe: &pipe::Pipe) -> io::Result<()> {
    pipe.write_all(format!("H {} {}\n", thermal::is_admin() as u8, VERSION).as_bytes())?;
    let mut pending: Vec<u8> = Vec::with_capacity(MAX_PENDING);
    let mut tick = 0u32;
    loop {
        // an error here means the client has gone away
        let avail = pipe.available()? as usize;
        if avail > 0 {
            let mut buf = [0u8; MAX_CHUNK];
            let n = pipe.read(&mut buf[..avail.min(MAX_CHUNK)])?;
            if n == 0 { break; }
            pending.extend_from_slice(&buf[..n]);
            while let Some(i) = pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = pending.drain(..=i).collect();
                match std::str::from_utf8(&line).map(str::trim) {
                    Ok("fps 1") => if let Err(e) = fps::start() { pipe.write_all(format!("E {e}\n").as_bytes())?; },
                    Ok("fps 0") => fps::stop(),
                    Ok("quit") => { fps::stop(); process::exit(0) }
                    _ => {}
                }
            }
            if pending.len() > MAX_PENDING { break; }
        }
        tick += 1;
        let mut out = String::new();
        if tick % 6 == 0 {
            let (deg, src) = thermal::read();
            out += &format!("T {deg} {src}\n");
        }
        if tick % 4 == 0 {
            for (pid, avg, low) in fps::snapshot() { out += &format!("F {pid} {avg:.1} {low:.1}\n"); }
        }
        if !out.is_empty() { pipe.write_all(out.as_bytes())?; }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

fn main() {
    // the first pipe instance is the single-instance lock: a second core cannot create it and exits
    let Some(pipe) = pipe::Pipe::create() else { return };
    loop {
        if pipe.accept() {
            // one client at a time; the metrics stop when it goes away
            let _ = serve(&pipe);
            pipe.disconnect();
            fps::stop();
        } else {
            thread::sleep(Duration::from_millis(100));
        }
    }
}
