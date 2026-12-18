// Thin Win32 bindings: GPU load from PDH counters, fullscreen app detection. No external tools.
use std::{collections::HashMap, ffi::c_void, ptr::null_mut};

#[repr(C)]
#[derive(Clone, Copy)]
struct Value { status: u32, value: f64 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Item { name: *mut u16, value: Value }

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut *mut c_void) -> u32;
    fn PdhAddEnglishCounterW(query: *mut c_void, path: *const u16, user: usize, counter: *mut *mut c_void) -> u32;
    fn PdhCollectQueryData(query: *mut c_void) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: *mut c_void, format: u32, size: *mut u32, count: *mut u32, items: *mut Item) -> u32;
}

pub struct GpuLoad { query: *mut c_void, counter: *mut c_void }

impl GpuLoad {
    pub fn new() -> Option<Self> {
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
        let (mut query, mut counter) = (null_mut(), null_mut());
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 { return None; }
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 { return None; }
            PdhCollectQueryData(query);
        }
        Some(Self { query, counter })
    }

    /// Load of the busiest engine, like Task Manager
    pub fn read(&self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 { return None; }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(self.counter, 0x200, &mut size, &mut count, null_mut()) != 0x800007D2 { return None; }
            let item = std::mem::size_of::<Item>();
            let mut buf: Vec<Item> = vec![Item { name: null_mut(), value: Value { status: 0, value: 0.0 } }; size as usize / item + 1];
            if PdhGetFormattedCounterArrayW(self.counter, 0x200, &mut size, &mut count, buf.as_mut_ptr()) != 0 { return None; }
            let mut engines: HashMap<String, f64> = HashMap::new();
            for it in &buf[..count as usize] {
                if it.value.status > 1 || it.name.is_null() { continue; }
                let mut len = 0;
                while *it.name.add(len) != 0 { len += 1; }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(it.name, len));
                let key = name.find("_luid_").map(|i| name[i..].to_string()).unwrap_or(name);
                *engines.entry(key).or_default() += it.value.value;
            }
            engines.values().copied().reduce(f64::max).map(|v| v.min(100.0) as f32)
        }
    }
}

#[repr(C)]
#[derive(Default, PartialEq)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
#[derive(Default)]
struct MonitorInfo { size: u32, monitor: Rect, work: Rect, flags: u32 }

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
    fn MonitorFromWindow(hwnd: *mut c_void, flags: u32) -> *mut c_void;
    fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
}

/// PID of the foreground window if it covers its whole monitor
pub fn fullscreen_pid() -> Option<u32> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() { return None; }
        let mut r = Rect::default();
        let mut m = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
        if GetWindowRect(hwnd, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut m) == 0 { return None; }
        let s = &m.monitor;
        if r.left > s.left || r.top > s.top || r.right < s.right || r.bottom < s.bottom { return None; }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        (pid != 0).then_some(pid)
    }
}
