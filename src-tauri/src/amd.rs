// AMD GPU temperature through ADL, the library that ships with the AMD driver
use std::{ffi::c_void, mem::transmute};

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Sensor { supported: i32, value: i32 }
#[repr(C)]
struct Output { size: i32, sensors: [Sensor; 256] }

type Alloc = unsafe extern "system" fn(i32) -> *mut c_void;
type Create = unsafe extern "C" fn(Alloc, i32, *mut *mut c_void) -> i32;
type Query = unsafe extern "C" fn(*mut c_void, i32, *mut Output) -> i32;

unsafe extern "system" fn alloc(size: i32) -> *mut c_void {
    let v: Vec<u64> = vec![0; size.max(0) as usize / 8 + 1];
    Box::leak(v.into_boxed_slice()).as_mut_ptr().cast()
}

pub struct Amd { ctx: *mut c_void, query: Query }

impl Amd {
    pub fn new() -> Option<Self> {
        let name: Vec<u16> = "atiadlxx.dll\0".encode_utf16().collect();
        unsafe {
            // 0x800 = search System32 only
            let lib = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), 0x800);
            if lib.is_null() { return None; }
            let create = GetProcAddress(lib, b"ADL2_Main_Control_Create\0".as_ptr());
            let query = GetProcAddress(lib, b"ADL2_New_QueryPMLogData_Get\0".as_ptr());
            if create.is_null() || query.is_null() { return None; }
            let create: Create = transmute(create);
            let mut ctx = std::ptr::null_mut();
            if create(alloc, 1, &mut ctx) != 0 { return None; }
            Some(Self { ctx, query: transmute::<*mut c_void, Query>(query) })
        }
    }

    pub fn temp(&self) -> Option<f32> {
        for adapter in 0..16 {
            let mut out: Box<Output> = Box::new(unsafe { std::mem::zeroed() });
            if unsafe { (self.query)(self.ctx, adapter, &mut *out) } != 0 { continue; }
            let s = out.sensors[8]; // ADL_PMLOG_TEMPERATURE_EDGE
            if s.supported != 0 && (1..130).contains(&s.value) { return Some(s.value as f32); }
        }
        None
    }
}
