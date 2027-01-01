//! Small Win32 surface for the Wall app, declared directly like PanDaPE-Maker's core:
//! no extra crate features to guess, and every entry point is covered by
//! `YY_Thunks_for_WinXP.obj` when it is newer than Windows XP.
#![allow(dead_code, non_snake_case)]

use core::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HKEY = *mut c_void;
pub type HDC = *mut c_void;
pub type HMODULE = *mut c_void;

pub fn hk_local_machine() -> HKEY {
    0x8000_0002usize as HKEY
}
pub fn hk_current_user() -> HKEY {
    0x8000_0001usize as HKEY
}
pub const KEY_READ: u32 = 0x2001_9;
pub const KEY_WOW64_64KEY: u32 = 0x0100;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
const CP_ACP: u32 = 0;
const LOGPIXELSX: i32 = 88;

const GWL_EXSTYLE: i32 = -20;
const WS_EX_NOACTIVATE: isize = 0x0800_0000;
const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
const WS_EX_APPWINDOW: isize = 0x0004_0000;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOACTIVATE: u32 = 0x0010;
const SW_HIDE: i32 = 0;
const SW_SHOW: i32 = 5;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn as_u64(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[repr(C)]
struct MemoryStatusEx {
    dwLength: u32,
    dwMemoryLoad: u32,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[repr(C)]
struct ProcessEntry32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; 260],
}

#[repr(C)]
struct OsVersionInfoW {
    dwOSVersionInfoSize: u32,
    dwMajorVersion: u32,
    dwMinorVersion: u32,
    dwBuildNumber: u32,
    dwPlatformId: u32,
    szCSDVersion: [u16; 128],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attrs: *mut c_void, initial_owner: i32, name: *const u16) -> HANDLE;
    fn CreateEventW(attrs: *mut c_void, manual_reset: i32, initial_state: i32, name: *const u16) -> HANDLE;
    fn SetEvent(event: HANDLE) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const HANDLE, wait_all: i32, millis: u32) -> u32;
    fn CloseHandle(object: HANDLE) -> i32;
    fn GetLastError() -> u32;
    fn LoadLibraryW(name: *const u16) -> HMODULE;
    fn GetProcAddress(module: HMODULE, name: *const u8) -> *mut c_void;
    fn GetModuleHandleW(name: *const u16) -> HMODULE;
    fn GetCurrentProcess() -> HANDLE;
    fn GetEnvironmentVariableW(name: *const u16, buffer: *mut u16, size: u32) -> u32;
    fn GetWindowsDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> HANDLE;
    fn Process32FirstW(snapshot: HANDLE, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: HANDLE, entry: *mut ProcessEntry32W) -> i32;
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(callback: extern "system" fn(HWND, isize) -> i32, lparam: isize) -> i32;
    fn GetClassNameW(hwnd: HWND, buffer: *mut u16, max: i32) -> i32;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: HWND) -> i32;
    fn FindWindowW(class_name: *const u16, title: *const u16) -> HWND;
    fn GetWindowRect(hwnd: HWND, rect: *mut Rect) -> i32;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
}

#[cfg(target_pointer_width = "64")]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
}

#[cfg(target_pointer_width = "32")]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
    fn SetWindowLongW(hwnd: HWND, index: i32, value: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn GetDeviceCaps(dc: HDC, index: i32) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: HKEY, subkey: *const u16, options: u32, sam: u32, result: *mut HKEY) -> i32;
    fn RegQueryValueExW(key: HKEY, value: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
    fn RegCloseKey(key: HKEY) -> i32;
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

fn hwnd_topmost() -> HWND {
    (-1isize) as HWND
}

fn get_window_long(hwnd: HWND, index: i32) -> isize {
    #[cfg(target_pointer_width = "64")]
    unsafe {
        GetWindowLongPtrW(hwnd, index)
    }
    #[cfg(target_pointer_width = "32")]
    unsafe {
        GetWindowLongW(hwnd, index) as isize
    }
}

fn set_window_long(hwnd: HWND, index: i32, value: isize) {
    #[cfg(target_pointer_width = "64")]
    unsafe {
        SetWindowLongPtrW(hwnd, index, value);
    }
    #[cfg(target_pointer_width = "32")]
    unsafe {
        SetWindowLongW(hwnd, index, value as i32);
    }
}

// ---------------------------------------------------------------------------
// DPI awareness (resolved dynamically: the entry points are newer than XP)
// ---------------------------------------------------------------------------

fn proc_in(dll: &str, name: &[u8]) -> *mut c_void {
    let w = wide(dll);
    unsafe {
        let module = LoadLibraryW(w.as_ptr());
        if module.is_null() {
            return core::ptr::null_mut();
        }
        GetProcAddress(module, name.as_ptr())
    }
}

pub fn ensure_dpi_aware() {
    unsafe {
        let p = proc_in("user32.dll", b"SetProcessDpiAwarenessContext\0");
        if !p.is_null() {
            let f: unsafe extern "system" fn(isize) -> i32 = core::mem::transmute(p);
            if f(-4) != 0 {
                return;
            }
        }
        let p = proc_in("shcore.dll", b"SetProcessDpiAwareness\0");
        if !p.is_null() {
            let f: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(p);
            let hr = f(2);
            if hr == 0 || hr == 0x8007_0005u32 as i32 {
                return;
            }
        }
        let p = proc_in("user32.dll", b"SetProcessDPIAware\0");
        if !p.is_null() {
            let f: unsafe extern "system" fn() -> i32 = core::mem::transmute(p);
            f();
        }
    }
}

// ---------------------------------------------------------------------------
// Environment, versions, registry
// ---------------------------------------------------------------------------

pub fn env_var(name: &str) -> Option<String> {
    let key = wide(name);
    let mut buf = [0u16; 1024];
    let n = unsafe { GetEnvironmentVariableW(key.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 || n as usize >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..n as usize]))
}

pub fn windows_dir() -> String {
    let mut buf = [0u16; 260];
    let n = unsafe { GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if n > 0 && (n as usize) <= buf.len() {
        String::from_utf16_lossy(&buf[..n as usize])
    } else {
        "C:\\Windows".to_string()
    }
}

pub fn is_64bit_os() -> bool {
    #[cfg(target_pointer_width = "64")]
    {
        true
    }
    #[cfg(target_pointer_width = "32")]
    {
        unsafe {
            let k = wide("kernel32.dll");
            let module = GetModuleHandleW(k.as_ptr());
            if module.is_null() {
                return false;
            }
            let p = GetProcAddress(module, b"IsWow64Process\0".as_ptr());
            if p.is_null() {
                return false;
            }
            let f: unsafe extern "system" fn(HANDLE, *mut i32) -> i32 = core::mem::transmute(p);
            let mut wow: i32 = 0;
            f(GetCurrentProcess(), &mut wow) != 0 && wow != 0
        }
    }
}

/// (major, minor, build) of the running kernel; RtlGetVersion does not lie about
/// manifest-less processes the way GetVersion does.
pub fn os_version() -> (u32, u32, u32) {
    unsafe {
        let n = wide("ntdll.dll");
        let module = GetModuleHandleW(n.as_ptr());
        if !module.is_null() {
            let p = GetProcAddress(module, b"RtlGetVersion\0".as_ptr());
            if !p.is_null() {
                let f: unsafe extern "system" fn(*mut OsVersionInfoW) -> i32 = core::mem::transmute(p);
                let mut vi: OsVersionInfoW = core::mem::zeroed();
                vi.dwOSVersionInfoSize = core::mem::size_of::<OsVersionInfoW>() as u32;
                if f(&mut vi) == 0 {
                    return (vi.dwMajorVersion, vi.dwMinorVersion, vi.dwBuildNumber);
                }
            }
        }
        (6, 1, 7601)
    }
}

pub fn read_reg_string(root: HKEY, subkey: &str, value: &str, sam: u32) -> Option<String> {
    let sk = wide(subkey);
    let vn = wide(value);
    let mut key: HKEY = core::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ | sam, &mut key) };
    if rc != 0 {
        return None;
    }
    let mut buf = [0u16; 512];
    let mut cb: u32 = ((buf.len() - 1) * 2) as u32;
    let mut kind: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            vn.as_ptr(),
            core::ptr::null_mut(),
            &mut kind,
            buf.as_mut_ptr() as *mut u8,
            &mut cb,
        )
    };
    unsafe { RegCloseKey(key) };
    if rc != 0 || (kind != REG_SZ && kind != REG_EXPAND_SZ) {
        return None;
    }
    let mut chars = (cb as usize / 2).min(buf.len());
    if chars > 0 && buf[chars - 1] == 0 {
        chars -= 1;
    }
    Some(String::from_utf16_lossy(&buf[..chars]))
}

pub fn read_reg_dword(root: HKEY, subkey: &str, value: &str, sam: u32) -> u32 {
    let sk = wide(subkey);
    let vn = wide(value);
    let mut key: HKEY = core::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ | sam, &mut key) };
    if rc != 0 {
        return 0;
    }
    let mut data: u32 = 0;
    let mut cb: u32 = 4;
    let mut kind: u32 = 0;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            vn.as_ptr(),
            core::ptr::null_mut(),
            &mut kind,
            &mut data as *mut u32 as *mut u8,
            &mut cb,
        )
    };
    unsafe { RegCloseKey(key) };
    if rc != 0 || kind != REG_DWORD {
        0
    } else {
        data
    }
}

// ---------------------------------------------------------------------------
// ANSI code page fallback for batch `echo` output on Chinese systems
// ---------------------------------------------------------------------------

pub fn acp_to_string(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    let len = bytes.len() as i32;
    let n = unsafe { MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, core::ptr::null_mut(), 0) };
    if n <= 0 {
        return None;
    }
    let mut buf = vec![0u16; n as usize];
    let got = unsafe { MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, buf.as_mut_ptr(), n) };
    if got <= 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..got as usize]))
}

// ---------------------------------------------------------------------------
// Taskbar visibility
// ---------------------------------------------------------------------------

extern "system" fn enum_taskbar(hwnd: HWND, lparam: isize) -> i32 {
    let mut cls = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, cls.as_mut_ptr(), 127) };
    if n > 0 {
        let name = String::from_utf16_lossy(&cls[..n as usize]);
        if name == "Shell_TrayWnd" || name == "FirstUXWndClass" || name == "Shell_SecondaryTrayWnd" {
            unsafe { ShowWindow(hwnd, lparam as i32) };
        }
    }
    1
}

pub fn set_taskbar_visible(visible: bool) {
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    unsafe { EnumWindows(enum_taskbar, cmd as isize) };
}

// ---------------------------------------------------------------------------
// Window extras
// ---------------------------------------------------------------------------

pub fn make_no_activate_topmost(hwnd: isize) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    let ex = get_window_long(h, GWL_EXSTYLE);
    let next = (ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
    if next != ex {
        set_window_long(h, GWL_EXSTYLE, next);
    }
    unsafe {
        SetWindowPos(h, hwnd_topmost(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn system_dpi() -> i32 {
    unsafe {
        let dc = GetDC(core::ptr::null_mut());
        if dc.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(dc, LOGPIXELSX);
        ReleaseDC(core::ptr::null_mut(), dc);
        if (48..=960).contains(&dpi) {
            dpi
        } else {
            96
        }
    }
}

/// Physical rectangle for the mini toast: bottom-right, `gap` above the real taskbar top.
pub fn mini_placement(ui_scale: f32, mini_w: f32, mini_h: f32, gap_dip: f32) -> Placement {
    let mon_w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
    let mon_h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
    let scale = (system_dpi() as f32 / 96.0) * ui_scale;
    let w = (mini_w * scale).round().max(1.0) as i32;
    let h = (mini_h * scale).round().max(1.0) as i32;
    let gap = (gap_dip * scale).round().max(0.0) as i32;

    let mut bottom_limit = mon_h;
    let tray_cls = wide("Shell_TrayWnd");
    let tray = unsafe { FindWindowW(tray_cls.as_ptr(), core::ptr::null()) };
    if !tray.is_null() && unsafe { IsWindowVisible(tray) } != 0 {
        let mut trc = Rect::default();
        if unsafe { GetWindowRect(tray, &mut trc) } != 0 {
            let span = trc.right - trc.left;
            if trc.top >= mon_h * 2 / 3 && trc.right > trc.left && span >= mon_w / 2 {
                bottom_limit = trc.top;
            }
        }
    }
    let mut y = bottom_limit - h - gap;
    if y < gap {
        y = gap;
    }
    Placement {
        x: mon_w - w - gap,
        y,
        w,
        h,
    }
}

pub fn place_topmost(hwnd: isize, p: &Placement) {
    let h = hwnd as HWND;
    if h.is_null() {
        return;
    }
    unsafe {
        SetWindowPos(h, hwnd_topmost(), p.x, p.y, p.w, p.h, SWP_NOACTIVATE);
    }
}

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

pub fn is_explorer_running() -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == (-1isize) as HANDLE {
            return false;
        }
        let mut entry: ProcessEntry32W = core::mem::zeroed();
        entry.dwSize = core::mem::size_of::<ProcessEntry32W>() as u32;
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let mut len = 0usize;
                while len < entry.szExeFile.len() && entry.szExeFile[len] != 0 {
                    len += 1;
                }
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case("explorer.exe") {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

// ---------------------------------------------------------------------------
// Memory / CPU
// ---------------------------------------------------------------------------

pub struct MemStatus {
    pub total_gb: f64,
    pub used_gb: f64,
    pub percent: i32,
}

pub fn memory_status() -> Option<MemStatus> {
    let mut ms: MemoryStatusEx = unsafe { core::mem::zeroed() };
    ms.dwLength = core::mem::size_of::<MemoryStatusEx>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut ms) };
    if ok == 0 || ms.ullTotalPhys == 0 {
        return None;
    }
    let gib = 1024.0 * 1024.0 * 1024.0;
    let total = ms.ullTotalPhys as f64 / gib;
    let used = if ms.ullTotalPhys > ms.ullAvailPhys {
        (ms.ullTotalPhys - ms.ullAvailPhys) as f64 / gib
    } else {
        0.0
    };
    let raw = 100.0 - (ms.ullAvailPhys as f64) * 100.0 / (ms.ullTotalPhys as f64) + 0.5;
    let percent = (raw as i32).clamp(0, 100);
    Some(MemStatus {
        total_gb: total,
        used_gb: used,
        percent,
    })
}

#[derive(Clone, Copy)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

pub fn system_times() -> Option<CpuTimes> {
    let mut idle = FileTime::default();
    let mut kernel = FileTime::default();
    let mut user = FileTime::default();
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    Some(CpuTimes {
        idle: idle.as_u64(),
        kernel: kernel.as_u64(),
        user: user.as_u64(),
    })
}

// ---------------------------------------------------------------------------
// Single instance + command events
// ---------------------------------------------------------------------------

pub fn create_mutex(name: &str) -> (HANDLE, bool) {
    let w = wide(name);
    let handle = unsafe { CreateMutexW(core::ptr::null_mut(), 1, w.as_ptr()) };
    let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    (handle, already)
}

pub fn create_event(name: &str) -> HANDLE {
    let w = wide(name);
    unsafe { CreateEventW(core::ptr::null_mut(), 0, 0, w.as_ptr()) }
}

pub fn signal_event(handle: HANDLE) {
    if !handle.is_null() {
        unsafe {
            SetEvent(handle);
        }
    }
}

/// Blocks on the three command events (show, hide, exit) and returns 1, 2 or 3.
/// Never returns on failure (the thread simply ends: `0`).
pub fn wait_commands(handles: [isize; 3]) -> u32 {
    let hs = [handles[0] as HANDLE, handles[1] as HANDLE, handles[2] as HANDLE];
    loop {
        let r = unsafe { WaitForMultipleObjects(3, hs.as_ptr(), 0, 0xFFFF_FFFF) };
        if (0..3).contains(&r) {
            return r + 1;
        }
        return 0;
    }
}

pub fn close_handle(handle: HANDLE) {
    if !handle.is_null() {
        unsafe {
            CloseHandle(handle);
        }
    }
}
