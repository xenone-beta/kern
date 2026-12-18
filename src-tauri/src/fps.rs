// Own FPS counter: counts Present calls from the DXGI and D3D9 ETW providers. Needs administrator rights.
use std::{collections::{HashMap, VecDeque}, sync::Mutex, time::{Duration, Instant}};

struct Proc { last_ts: i64, seen: Instant, frames: VecDeque<(Instant, f32)> }
static DATA: Mutex<Option<HashMap<u32, Proc>>> = Mutex::new(None);

fn frame(pid: u32, ts: i64) {
    let Ok(mut guard) = DATA.lock() else { return };
    let Some(map) = guard.as_mut() else { return };
    let now = Instant::now();
    let p = map.entry(pid).or_insert(Proc { last_ts: 0, seen: now, frames: VecDeque::new() });
    let ms = (ts - p.last_ts) as f32 / 10_000.0;
    if p.last_ts != 0 && ms > 0.2 && ms < 1000.0 {
        p.frames.push_back((now, ms));
        if p.frames.len() > 10_000 { p.frames.pop_front(); }
    }
    p.last_ts = ts;
    p.seen = now;
}

/// (average FPS, 1% low) over the last 10 seconds; prefers the foreground process
pub fn read(prefer: Option<u32>) -> Option<(f32, f32)> {
    let mut guard = DATA.lock().ok()?;
    let map = guard.as_mut()?;
    for p in map.values_mut() {
        while p.frames.front().is_some_and(|(t, _)| t.elapsed() > Duration::from_secs(10)) { p.frames.pop_front(); }
    }
    map.retain(|_, p| p.seen.elapsed() < Duration::from_secs(10));
    let p = match prefer.and_then(|id| map.get(&id)) {
        Some(p) => p,
        None => map.values().filter(|p| p.seen.elapsed() < Duration::from_secs(2)).max_by_key(|p| p.frames.len())?,
    };
    if p.frames.len() < 10 || p.seen.elapsed() > Duration::from_secs(2) { return None; }
    let mut ms: Vec<f32> = p.frames.iter().map(|x| x.1).collect();
    ms.sort_by(f32::total_cmp);
    let avg = ms.iter().sum::<f32>() / ms.len() as f32;
    Some((1000.0 / avg, 1000.0 / ms[(ms.len() - 1) * 99 / 100]))
}

#[cfg(not(windows))]
pub fn start() -> Result<(), String> { let _ = frame; Err("unsupported".into()) }
#[cfg(not(windows))]
pub fn stop() {}

#[cfg(windows)]
pub use etw::{start, stop};

#[cfg(windows)]
mod etw {
    use std::{ffi::c_void, mem::size_of, ptr::null, thread};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid { a: u32, b: u16, c: u16, d: [u8; 8] }
    const DXGI: Guid = Guid { a: 0xCA11C036, b: 0x0102, c: 0x4A2D, d: [0xA6, 0xAD, 0xF0, 0x3C, 0xFE, 0xD5, 0xD3, 0xC9] };
    const D3D9: Guid = Guid { a: 0x783ACA0A, b: 0x790E, c: 0x4D7F, d: [0x84, 0x51, 0xAA, 0x85, 0x05, 0x11, 0xC6, 0xB9] };

    // EVENT_TRACE_PROPERTIES (x64) followed by room for the logger name
    #[repr(C)]
    struct Props {
        buffer_size: u32, provider_id: u32, context: u64, timestamp: i64, guid: [u8; 16], client: u32, flags: u32,
        cfg: [u32; 8], stats: [u32; 6], thread: u64, file_offset: u32, name_offset: u32,
        name: [u16; 128],
    }
    // EVENT_TRACE_LOGFILEW (x64), only the fields we touch
    #[repr(C)]
    struct Logfile {
        file_name: *const u16, logger_name: *const u16, time: i64, buffers_read: u32, mode: u32,
        body: [u64; 46], buffer_callback: usize, sizes: [u32; 3], _pad: u32,
        callback: unsafe extern "system" fn(*const Record), kernel: u64, context: usize,
    }
    // start of EVENT_RECORD
    #[repr(C)]
    struct Record { size: u16, kind: u16, flags: u16, prop: u16, tid: u32, pid: u32, ts: i64, provider: Guid, id: u16 }
    const _: () = assert!(size_of::<Logfile>() == 448);
    const _: () = assert!(size_of::<Props>() == 120 + 256);

    #[link(name = "advapi32")]
    extern "system" {
        fn StartTraceW(handle: *mut u64, name: *const u16, props: *mut Props) -> u32;
        fn ControlTraceW(handle: u64, name: *const u16, props: *mut Props, code: u32) -> u32;
        fn EnableTraceEx2(handle: u64, provider: *const Guid, code: u32, level: u8, any: u64, all: u64, timeout: u32, params: *const c_void) -> u32;
        fn OpenTraceW(logfile: *mut Logfile) -> u64;
        fn ProcessTrace(handles: *const u64, count: u32, start: *const c_void, end: *const c_void) -> u32;
        fn CloseTrace(handle: u64) -> u32;
    }

    fn name() -> Vec<u16> { "KernFPS\0".encode_utf16().collect() }
    fn props() -> Box<Props> {
        let mut p: Box<Props> = Box::new(unsafe { std::mem::zeroed() });
        p.buffer_size = size_of::<Props>() as u32;
        p.flags = 0x20000; // WNODE_FLAG_TRACED_GUID
        p.cfg[4] = 0x100; // real-time mode
        p.cfg[5] = 1; // flush every second
        p.name_offset = 120;
        p
    }

    unsafe extern "system" fn on_event(r: *const Record) {
        let r = &*r;
        let hit = (r.provider.a == DXGI.a && (r.id == 42 || r.id == 55)) || (r.provider.a == D3D9.a && r.id == 1);
        if hit { super::frame(r.pid, r.ts); }
    }

    pub fn stop() {
        let n = name();
        let mut p = props();
        unsafe { ControlTraceW(0, n.as_ptr(), &mut *p, 1); }
        *super::DATA.lock().unwrap() = None;
    }

    pub fn start() -> Result<(), String> {
        stop();
        let n = name();
        let mut p = props();
        let mut session = 0u64;
        let code = unsafe { StartTraceW(&mut session, n.as_ptr(), &mut *p) };
        if code == 5 { return Err("admin".into()); }
        if code != 0 { return Err(format!("etw {code}")); }
        for g in [DXGI, D3D9] {
            let code = unsafe { EnableTraceEx2(session, &g, 1, 5, 0, 0, 0, null()) };
            if code != 0 { stop(); return Err(format!("etw enable {code}")); }
        }
        *super::DATA.lock().unwrap() = Some(Default::default());
        thread::spawn(|| {
            let n = name();
            let mut log: Logfile = unsafe { std::mem::MaybeUninit::<Logfile>::zeroed().assume_init_read_with(on_event) };
            log.logger_name = n.as_ptr();
            log.mode = 0x100 | 0x10000000;
            let h = unsafe { OpenTraceW(&mut log) };
            if h == u64::MAX { return; }
            unsafe { ProcessTrace(&h, 1, null(), null()); CloseTrace(h); }
        });
        Ok(())
    }

    trait InitWith { unsafe fn assume_init_read_with(self, cb: unsafe extern "system" fn(*const Record)) -> Logfile; }
    impl InitWith for std::mem::MaybeUninit<Logfile> {
        // a fn pointer may not be zero, so it is written before the value is read
        unsafe fn assume_init_read_with(mut self, cb: unsafe extern "system" fn(*const Record)) -> Logfile {
            std::ptr::addr_of_mut!((*self.as_mut_ptr()).callback).write(cb);
            self.assume_init()
        }
    }
}
