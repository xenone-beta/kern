// Named-pipe server for kern-core. Replaces the old 127.0.0.1 socket and its shared secret.
//  - the pipe is created with FILE_FLAG_FIRST_PIPE_INSTANCE, so it doubles as the single-instance lock
//  - the DACL lets only SYSTEM and the current user open it, and nobody may create a look-alike instance
//  - remote clients are rejected; one client at a time


#[cfg(windows)]
mod imp {
    use std::{ffi::c_void, io, ptr::null_mut};

    const NAME: &str = r"\\.\pipe\kern-core-v1";
    const PIPE_ACCESS_DUPLEX: u32 = 0x3;
    const FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x8; // byte type, byte read mode, blocking: all zero
    const ERROR_PIPE_CONNECTED: u32 = 535;

    #[repr(C)]
    struct SecAttr { len: u32, desc: *mut c_void, inherit: i32 }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inb: u32, timeout: u32, sa: *const SecAttr) -> isize;
        fn ConnectNamedPipe(h: isize, ov: *mut c_void) -> i32;
        fn DisconnectNamedPipe(h: isize) -> i32;
        fn PeekNamedPipe(h: isize, buf: *mut c_void, len: u32, read: *mut u32, avail: *mut u32, left: *mut u32) -> i32;
        fn ReadFile(h: isize, buf: *mut c_void, len: u32, read: *mut u32, ov: *mut c_void) -> i32;
        fn WriteFile(h: isize, buf: *const c_void, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
        fn GetCurrentProcess() -> isize;
        fn CloseHandle(h: isize) -> i32;
        fn LocalFree(p: *mut c_void) -> *mut c_void;
        fn GetLastError() -> u32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(p: isize, access: u32, tok: *mut isize) -> i32;
        fn GetTokenInformation(tok: isize, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
        fn ConvertSidToStringSidW(sid: *const c_void, out: *mut *mut u16) -> i32;
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s: *const u16, rev: u32, sd: *mut *mut c_void, size: *mut u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

    /// SID of the account kern-core runs as, as an SDDL string (S-1-5-21-...)
    fn user_sid() -> Option<String> {
        unsafe {
            let mut tok = 0isize;
            if OpenProcessToken(GetCurrentProcess(), 0x8, &mut tok) == 0 { return None; } // TOKEN_QUERY
            let mut need = 0u32;
            GetTokenInformation(tok, 1, null_mut(), 0, &mut need); // TokenUser: ask for the size
            let mut buf = vec![0u8; need as usize];
            let ok = need > 0 && GetTokenInformation(tok, 1, buf.as_mut_ptr() as *mut c_void, need, &mut need) != 0;
            CloseHandle(tok);
            if !ok { return None; }
            let sid = std::ptr::read_unaligned(buf.as_ptr() as *const *const c_void); // TOKEN_USER.User.Sid
            let mut s: *mut u16 = null_mut();
            if ConvertSidToStringSidW(sid, &mut s) == 0 { return None; }
            let mut n = 0;
            while *s.add(n) != 0 { n += 1; }
            let out = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
            LocalFree(s as *mut c_void);
            Some(out)
        }
    }

    pub struct Pipe(isize);

    impl Pipe {
        /// None if another core already owns the pipe, or the descriptor could not be built
        pub fn create() -> Option<Pipe> {
            let sid = user_sid()?;
            // SYSTEM: all access. The user: 0x12019b = read/write data and attributes, but not
            // FILE_CREATE_PIPE_INSTANCE, so no other process of the user can start a fake server on this name
            let sddl = wide(&format!("D:P(A;;GA;;;SY)(A;;0x12019b;;;{sid})"));
            let name = wide(NAME);
            unsafe {
                let mut sd: *mut c_void = null_mut();
                if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, null_mut()) == 0 { return None; }
                let sa = SecAttr { len: std::mem::size_of::<SecAttr>() as u32, desc: sd, inherit: 0 };
                let h = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | FIRST_PIPE_INSTANCE, PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, &sa);
                LocalFree(sd);
                (h != -1).then_some(Pipe(h))
            }
        }

        /// Blocks until a client connects
        pub fn accept(&self) -> bool {
            unsafe { ConnectNamedPipe(self.0, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED }
        }

        pub fn disconnect(&self) { unsafe { DisconnectNamedPipe(self.0); } }

        /// Bytes waiting to be read; an error means the client is gone
        pub fn available(&self) -> io::Result<u32> {
            let mut n = 0u32;
            if unsafe { PeekNamedPipe(self.0, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
            Ok(n)
        }

        pub fn read(&self, buf: &mut [u8]) -> io::Result<usize> {
            let mut n = 0u32;
            if unsafe { ReadFile(self.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n, null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
            Ok(n as usize)
        }

        pub fn write_all(&self, mut data: &[u8]) -> io::Result<()> {
            while !data.is_empty() {
                let mut n = 0u32;
                if unsafe { WriteFile(self.0, data.as_ptr() as *const c_void, data.len() as u32, &mut n, null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
                data = &data[n as usize..];
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;
    pub struct Pipe;
    impl Pipe {
        pub fn create() -> Option<Pipe> { None }
        pub fn accept(&self) -> bool { false }
        pub fn disconnect(&self) {}
        pub fn available(&self) -> io::Result<u32> { Err(io::ErrorKind::Unsupported.into()) }
        pub fn read(&self, _: &mut [u8]) -> io::Result<usize> { Err(io::ErrorKind::Unsupported.into()) }
        pub fn write_all(&self, _: &[u8]) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
    }
}

pub use imp::Pipe;
