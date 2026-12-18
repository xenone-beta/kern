// CPU temperature: own KCPUTemp driver if loaded, otherwise Windows thermal zone counters.
// Returns (degrees C, source); 0 degrees means no data.
#[cfg(windows)]
mod imp {
    use std::{ffi::c_void, ptr::null_mut, sync::Mutex};

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *const c_void, disp: u32, flags: u32, tmpl: *const c_void) -> isize;
        fn DeviceIoControl(h: isize, code: u32, inb: *const c_void, inlen: u32, out: *mut c_void, outlen: u32, ret: *mut u32, ov: *mut c_void) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    const IOCTL_KCPU_TEMP: u32 = 0x0022_6000;
    static DRIVER: Mutex<isize> = Mutex::new(-1);

    fn driver_temp() -> Option<i32> {
        let mut h = DRIVER.lock().ok()?;
        if *h == -1 {
            let name: Vec<u16> = "\\\\.\\KCPUTemp\0".encode_utf16().collect();
            let handle = unsafe { CreateFileW(name.as_ptr(), 0x8000_0000, 3, std::ptr::null(), 3, 0, std::ptr::null()) };
            if handle == -1 { return None; }
            *h = handle;
        }
        let (mut out, mut ret) = (0i32, 0u32);
        let ok = unsafe { DeviceIoControl(*h, IOCTL_KCPU_TEMP, std::ptr::null(), 0, &mut out as *mut i32 as *mut c_void, 4, &mut ret, null_mut()) };
        if ok == 0 { unsafe { CloseHandle(*h) }; *h = -1; return None; }
        (out > 0).then_some(out / 1000)
    }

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

    struct Zones { query: *mut c_void, counter: *mut c_void }
    unsafe impl Send for Zones {}
    static ZONES: Mutex<Option<Option<Zones>>> = Mutex::new(None);

    fn zone_temp() -> Option<i32> {
        let mut g = ZONES.lock().ok()?;
        let z = g.get_or_insert_with(|| {
            let path: Vec<u16> = "\\Thermal Zone Information(*)\\Temperature\0".encode_utf16().collect();
            let (mut q, mut c) = (null_mut(), null_mut());
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 || PdhAddEnglishCounterW(q, path.as_ptr(), 0, &mut c) != 0 { return None; }
                PdhCollectQueryData(q);
            }
            Some(Zones { query: q, counter: c })
        });
        let z = z.as_ref()?;
        unsafe {
            if PdhCollectQueryData(z.query) != 0 { return None; }
            let (mut size, mut count) = (0u32, 0u32);
            if PdhGetFormattedCounterArrayW(z.counter, 0x200, &mut size, &mut count, null_mut()) != 0x800007D2 { return None; }
            let mut buf = vec![Item { name: null_mut(), value: Value { status: 0, value: 0.0 } }; size as usize / std::mem::size_of::<Item>() + 1];
            if PdhGetFormattedCounterArrayW(z.counter, 0x200, &mut size, &mut count, buf.as_mut_ptr()) != 0 { return None; }
            buf[..count as usize].iter()
                .filter(|i| i.value.status <= 1)
                .map(|i| (i.value.value - 273.15) as i32)
                .filter(|c| (15..125).contains(c))
                .max()
        }
    }

    pub fn read() -> (i32, &'static str) {
        if let Some(t) = driver_temp() { return (t, "driver"); }
        if let Some(t) = zone_temp() { return (t, "zone"); }
        (0, "none")
    }

    #[link(name = "shell32")]
    extern "system" { fn IsUserAnAdmin() -> i32; }
    pub fn is_admin() -> bool { unsafe { IsUserAnAdmin() != 0 } }
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> (i32, &'static str) { (0, "none") }
    pub fn is_admin() -> bool { false }
}

pub use imp::{is_admin, read};
