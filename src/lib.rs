//! ds4-xinput-shim
//!
//! A drop-in `xinput1_4.dll` proxy that exposes a DualShock 4 / DualSense
//! (and other Sony HID gamepads) as a virtual Xbox 360 controller.
//!
//! Why: Jotunnslayer (Unity 6 / IL2CPP) only reacts to XInput pads when it is
//! launched from the Epic Games Launcher. Adding the same .exe to Steam as a
//! non-Steam game "fixes" the gamepad because Steam Input converts the DS4 into
//! an emulated XInput device. This DLL does the same thing without Steam.
//!
//! How it works:
//!   * The game directory is searched before System32 when it loads
//!     "xinput1_4.dll", so Unity gets this module instead of the system one.
//!   * Every call is forwarded to the real system xinput1_4.dll, except for the
//!     virtual slot that we fill from the Sony pad.
//!   * The Sony pad is read with the Raw Input API (works even if the device is
//!     already opened by another process, no driver required).
//!
//! No drivers, no services, no admin rights.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, Once};

// ---------------------------------------------------------------- win32 types

type HANDLE = *mut c_void;
type HWND = *mut c_void;
type HINSTANCE = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HBRUSH = *mut c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;

const ERROR_SUCCESS: u32 = 0;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
const ERROR_BAD_ARGUMENTS: u32 = 160;

const WM_INPUT: u32 = 0x00FF;
const WM_INPUT_DEVICE_CHANGE: u32 = 0x00FE;

const RID_INPUT: u32 = 0x10000003;
const RIDI_DEVICENAME: u32 = 0x20000007;
const RIM_TYPEHID: u32 = 2;

const RIDEV_INPUTSINK: u32 = 0x0000_0100;
const RIDEV_DEVNOTIFY: u32 = 0x0000_2000;

const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_EXISTING: u32 = 3;

const GET_MODULE_HANDLE_EX_FLAG_PIN: u32 = 0x0000_0001;
const GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS: u32 = 0x0000_0004;

// -------------------------------------------------------------- xinput types

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_GAMEPAD {
    pub wButtons: u16,
    pub bLeftTrigger: u8,
    pub bRightTrigger: u8,
    pub sThumbLX: i16,
    pub sThumbLY: i16,
    pub sThumbRX: i16,
    pub sThumbRY: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_STATE {
    pub dwPacketNumber: u32,
    pub Gamepad: XINPUT_GAMEPAD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_VIBRATION {
    pub wLeftMotorSpeed: u16,
    pub wRightMotorSpeed: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_CAPABILITIES {
    pub Type: u8,
    pub SubType: u8,
    pub Flags: u16,
    pub Gamepad: XINPUT_GAMEPAD,
    pub Vibration: XINPUT_VIBRATION,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_BATTERY_INFORMATION {
    pub BatteryType: u8,
    pub BatteryLevel: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XINPUT_KEYSTROKE {
    pub VirtualKey: u16,
    pub Unicode: u16,
    pub Flags: u16,
    pub UserIndex: u8,
    pub HidCode: u8,
}

const DPAD_UP: u16 = 0x0001;
const DPAD_DOWN: u16 = 0x0002;
const DPAD_LEFT: u16 = 0x0004;
const DPAD_RIGHT: u16 = 0x0008;
const BTN_START: u16 = 0x0010;
const BTN_BACK: u16 = 0x0020;
const BTN_LEFT_THUMB: u16 = 0x0040;
const BTN_RIGHT_THUMB: u16 = 0x0080;
const BTN_LEFT_SHOULDER: u16 = 0x0100;
const BTN_RIGHT_SHOULDER: u16 = 0x0200;
const BTN_GUIDE: u16 = 0x0400;
const BTN_A: u16 = 0x1000;
const BTN_B: u16 = 0x2000;
const BTN_X: u16 = 0x4000;
const BTN_Y: u16 = 0x8000;

// ------------------------------------------------------------ win32 structs

#[repr(C)]
struct WNDCLASSW {
    style: UINT,
    lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
}

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
}

#[repr(C)]
struct RAWINPUTDEVICE {
    usUsagePage: u16,
    usUsage: u16,
    dwFlags: DWORD,
    hwndTarget: HWND,
}

#[repr(C)]
struct RAWINPUTHEADER {
    dwType: DWORD,
    dwSize: DWORD,
    hDevice: HANDLE,
    wParam: WPARAM,
}

#[repr(C)]
struct RAWINPUT_HID {
    dwSizeHid: DWORD,
    dwCount: DWORD,
    bRawData: [u8; 1],
}

// ------------------------------------------------------------- win32 imports

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
    fn GetModuleHandleExW(flags: u32, name: *const u16, out: *mut HINSTANCE) -> BOOL;
    fn GetModuleFileNameW(module: HINSTANCE, buf: *mut u16, size: u32) -> u32;
    fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    fn LoadLibraryW(name: *const u16) -> HINSTANCE;
    fn GetProcAddress(module: HINSTANCE, name: *const u8) -> *mut c_void;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *mut c_void,
        disposition: u32,
        flags: u32,
        template: HANDLE,
    ) -> HANDLE;
    fn WriteFile(h: HANDLE, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> BOOL;
    fn GetTickCount64() -> u64;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HANDLE,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn GetRawInputData(h: HANDLE, cmd: UINT, data: *mut c_void, size: *mut UINT, hdr: UINT) -> UINT;
    fn RegisterRawInputDevices(devs: *const RAWINPUTDEVICE, n: UINT, size: UINT) -> BOOL;
    fn GetRawInputDeviceInfoW(dev: HANDLE, cmd: UINT, data: *mut c_void, size: *mut UINT) -> UINT;
}

// -------------------------------------------------------------- shared state

/// LX | LY<<8 | RX<<16 | RY<<24 | L2<<32 | R2<<40   (all 0..255 raw values)
static AXES: AtomicU64 = AtomicU64::new(0x0000_8080_8080_8080);
static BUTTONS: AtomicU32 = AtomicU32::new(0);
static PACKET: AtomicU32 = AtomicU32::new(0);
static LAST_SEEN: AtomicU64 = AtomicU64::new(0);

static VIRTUAL_INDEX: AtomicU32 = AtomicU32::new(0);
static RUMBLE_HANDLE: AtomicUsize = AtomicUsize::new(0);

static P_GET_STATE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_SET_STATE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_GET_CAPS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_GET_BATTERY: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_GET_KEYSTROKE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_ENABLE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_GET_AUDIO_IDS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static P_GET_DSOUND_GUIDS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

static DEV_CACHE: Mutex<Vec<(isize, bool)>> = Mutex::new(Vec::new());
static DEV_PATH: Mutex<Vec<u16>> = Mutex::new(Vec::new());
static REPORT_COUNT: AtomicU32 = AtomicU32::new(0);
static DEBUG_LOG: AtomicU32 = AtomicU32::new(0);

const SEEN_TIMEOUT_MS: u64 = 3000;

// -------------------------------------------------------------------- helpers

fn connected() -> bool {
    let seen = LAST_SEEN.load(Ordering::Relaxed);
    if seen == 0 {
        return false;
    }
    let now = unsafe { GetTickCount64() };
    now.saturating_sub(seen) < SEEN_TIMEOUT_MS
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn module_dir() -> Option<std::path::PathBuf> {
    let mut buf = [0u16; 1024];
    let mut h: HINSTANCE = std::ptr::null_mut();
    unsafe {
        let me: usize = log as *const () as usize;
        if GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            me as *const u16,
            &mut h,
        ) == 0
        {
            return None;
        }
        let n = GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32);
        if n == 0 {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..n as usize]);
        std::path::Path::new(&s).parent().map(|p| p.to_path_buf())
    }
}

fn log(msg: &str) {
    let dir = match module_dir() {
        Some(d) => d,
        None => std::env::temp_dir(),
    };
    let path = dir.join("jotun_xinput_shim.log");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{:>10}] {}", unsafe { GetTickCount64() } / 1000, msg);
    }
}

// -------------------------------------------------------------- real xinput

unsafe fn resolve_real() {
    let names = ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"];
    let mut dir = [0u16; 260];
    let n = GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32);
    if n == 0 {
        log("GetSystemDirectory failed");
        return;
    }
    let base = String::from_utf16_lossy(&dir[..n as usize]);
    for name in names {
        let full = format!("{}\\{}", base, name);
        let h = LoadLibraryW(wide(&full).as_ptr());
        if h.is_null() {
            continue;
        }
        log(&format!("real xinput loaded: {}", full));
        let f = |n: &str| GetProcAddress(h, wide(n).as_ptr() as *const u8);
        P_GET_STATE.store(f("XInputGetState"), Ordering::Relaxed);
        P_SET_STATE.store(f("XInputSetState"), Ordering::Relaxed);
        P_GET_CAPS.store(f("XInputGetCapabilities"), Ordering::Relaxed);
        P_GET_BATTERY.store(f("XInputGetBatteryInformation"), Ordering::Relaxed);
        P_GET_KEYSTROKE.store(f("XInputGetKeystroke"), Ordering::Relaxed);
        P_ENABLE.store(f("XInputEnable"), Ordering::Relaxed);
        P_GET_AUDIO_IDS.store(f("XInputGetAudioDeviceIds"), Ordering::Relaxed);
        P_GET_DSOUND_GUIDS.store(f("XInputGetDSoundAudioDeviceGuids"), Ordering::Relaxed);
        return;
    }
    log("no real xinput dll found (shim will work standalone)");
}

fn real_get_state(index: u32, state: *mut XINPUT_STATE) -> u32 {
    let p = P_GET_STATE.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, *mut XINPUT_STATE) -> u32 = unsafe { std::mem::transmute(p) };
    f(index, state)
}

/// Pick the XInput slot the DS4 will occupy. Prefer slot 0, but do not steal a
/// slot that a real XInput pad is already using.
unsafe fn choose_virtual_index() {
    let mut idx = 0u32;
    for i in 0..4u32 {
        let mut st = std::mem::zeroed::<XINPUT_STATE>();
        if real_get_state(i, &mut st) != ERROR_SUCCESS {
            idx = i;
            break;
        }
        idx = 3;
    }
    VIRTUAL_INDEX.store(idx, Ordering::Relaxed);
    log(&format!("virtual XInput slot = {}", idx));
}

fn ensure_init() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        log("ds4-xinput-shim init");
        if std::env::var("JOTUN_SHIM_DEBUG").map(|v| v == "1").unwrap_or(false) {
            DEBUG_LOG.store(1, Ordering::Relaxed);
            log("debug logging enabled");
        }
        unsafe {
            resolve_real();
            choose_virtual_index();
        }
        let _ = std::thread::Builder::new()
            .name("ds4-rawinput".into())
            .spawn(|| unsafe { reader_thread() });
    });
}

// ------------------------------------------------------------- raw input side

unsafe fn reader_thread() {
    let class = wide("JotunDs4ShimWindow");
    let hinst = GetModuleHandleW(std::ptr::null());
    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class.as_ptr(),
    };
    RegisterClassW(&wc);

    // A hidden top-level window: RIDEV_INPUTSINK is reliable with those
    // (message-only windows are not on every Windows build).
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        class.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        hinst,
        std::ptr::null_mut(),
    );
    if hwnd.is_null() {
        log("CreateWindowExW failed - no raw input");
        return;
    }

    let devs = [
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x05, // game pad
            dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x04, // joystick
            dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
            hwndTarget: hwnd,
        },
    ];
    if RegisterRawInputDevices(
        devs.as_ptr(),
        2,
        std::mem::size_of::<RAWINPUTDEVICE>() as u32,
    ) == 0
    {
        log("RegisterRawInputDevices failed");
    } else {
        log("raw input registered, waiting for a Sony pad");
    }

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_INPUT => {
            handle_raw(lp as HANDLE);
            0
        }
        WM_INPUT_DEVICE_CHANGE => {
            DEV_CACHE.lock().unwrap().clear();
            let dev = lp as HANDLE;
            let what = if wp == 1 { "arrived" } else { "removed" };
            let name = device_name(dev).unwrap_or_else(|| "<unknown>".to_string());
            log(&format!("HID device {}: {}", what, name));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn handle_raw(raw: HANDLE) {
    let mut size: UINT = 0;
    let hdr_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    GetRawInputData(raw, RID_INPUT, std::ptr::null_mut(), &mut size, hdr_size);
    if size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize];
    let got = GetRawInputData(
        raw,
        RID_INPUT,
        buf.as_mut_ptr() as *mut c_void,
        &mut size,
        hdr_size,
    );
    if got == u32::MAX {
        return;
    }
    let hdr = &*(buf.as_ptr() as *const RAWINPUTHEADER);
    if hdr.dwType != RIM_TYPEHID {
        return;
    }
    if !device_is_sony(hdr.hDevice) {
        return;
    }
    let hid = &*(buf.as_ptr().add(hdr_size as usize) as *const RAWINPUT_HID);
    let len = (hid.dwSizeHid as usize).saturating_mul(hid.dwCount as usize);
    if len == 0 || len > 512 {
        return;
    }
    let data = std::slice::from_raw_parts(hid.bRawData.as_ptr(), len);
    process_report(data);
}

unsafe fn device_name(dev: HANDLE) -> Option<String> {
    let mut size: UINT = 0;
    GetRawInputDeviceInfoW(dev, RIDI_DEVICENAME, std::ptr::null_mut(), &mut size);
    if size == 0 {
        return None;
    }
    let mut name = vec![0u16; size as usize + 1];
    let mut size2 = name.len() as UINT;
    let r = GetRawInputDeviceInfoW(
        dev,
        RIDI_DEVICENAME,
        name.as_mut_ptr() as *mut c_void,
        &mut size2,
    );
    if r == u32::MAX || size2 == 0 {
        return None;
    }
    let chars = (size2 as usize).min(name.len());
    Some(String::from_utf16_lossy(&name[..chars]))
}

unsafe fn device_is_sony(dev: HANDLE) -> bool {
    {
        let cache = DEV_CACHE.lock().unwrap();
        for (k, v) in cache.iter() {
            if *k == dev as isize {
                return *v;
            }
        }
    }

    let mut ok = false;
    if let Some(s) = device_name(dev) {
        let up = s.to_uppercase();
        ok = up.contains("VID_054C&PID_09CC")   // DualShock 4 v2
            || up.contains("VID_054C&PID_05C4") // DualShock 4 v1
            || up.contains("VID_054C&PID_0CE6") // DualSense
            || up.contains("VID_054C&PID_0DF2"); // DualSense Edge
        if ok {
            log(&format!("sony pad seen: {}", s));
            let mut p = DEV_PATH.lock().unwrap();
            if p.is_empty() {
                *p = s.encode_utf16().collect();
            }
        } else {
            log(&format!("ignoring HID device: {}", s));
        }
    }
    DEV_CACHE.lock().unwrap().push((dev as isize, ok));
    ok
}

// ------------------------------------------------------------- report parsing

fn axis(v: u8) -> i16 {
    (((v as i32) - 128) * 257).clamp(-32768, 32767) as i16
}

fn axis_inv(v: u8) -> i16 {
    (-(((v as i32) - 128) * 257)).clamp(-32767, 32767) as i16
}

fn process_report(data: &[u8]) {
    // 0x01 = USB (DS4 / DualSense), 0x11 = DS4 over Bluetooth,
    // 0x31 = DualSense over Bluetooth (2 extra bytes after the report id).
    let shift = match data[0] {
        0x01 => 0usize,
        0x11 | 0x31 => 2usize,
        0x02 => 0usize, // DualSense "simple" report (no touchpad): same offsets
        _ => return,
    };
    let b = 1 + shift;
    if data.len() < b + 9 {
        return;
    }
    let lx = data[b];
    let ly = data[b + 1];
    let rx = data[b + 2];
    let ry = data[b + 3];
    let bt1 = data[b + 4];
    let bt2 = data[b + 5];
    let bt3 = data[b + 6];
    let l2 = data[b + 7];
    let r2 = data[b + 8];

    let mut buttons: u16 = 0;
    match bt1 & 0x0F {
        0 => buttons |= DPAD_UP,
        1 => buttons |= DPAD_UP | DPAD_RIGHT,
        2 => buttons |= DPAD_RIGHT,
        3 => buttons |= DPAD_RIGHT | DPAD_DOWN,
        4 => buttons |= DPAD_DOWN,
        5 => buttons |= DPAD_DOWN | DPAD_LEFT,
        6 => buttons |= DPAD_LEFT,
        7 => buttons |= DPAD_LEFT | DPAD_UP,
        _ => {}
    }
    if bt1 & 0x10 != 0 {
        buttons |= BTN_X; // square
    }
    if bt1 & 0x20 != 0 {
        buttons |= BTN_A; // cross
    }
    if bt1 & 0x40 != 0 {
        buttons |= BTN_B; // circle
    }
    if bt1 & 0x80 != 0 {
        buttons |= BTN_Y; // triangle
    }
    if bt2 & 0x01 != 0 {
        buttons |= BTN_LEFT_SHOULDER;
    }
    if bt2 & 0x02 != 0 {
        buttons |= BTN_RIGHT_SHOULDER;
    }
    if bt2 & 0x10 != 0 {
        buttons |= BTN_BACK; // share / create
    }
    if bt2 & 0x20 != 0 {
        buttons |= BTN_START; // options
    }
    if bt2 & 0x40 != 0 {
        buttons |= BTN_LEFT_THUMB;
    }
    if bt2 & 0x80 != 0 {
        buttons |= BTN_RIGHT_THUMB;
    }
    if bt3 & 0x01 != 0 {
        buttons |= BTN_GUIDE; // PS button
    }

    let mut axes: u64 = 0;
    axes |= lx as u64;
    axes |= (ly as u64) << 8;
    axes |= (rx as u64) << 16;
    axes |= (ry as u64) << 24;
    axes |= (l2 as u64) << 32;
    axes |= (r2 as u64) << 40;

    let first = LAST_SEEN.load(Ordering::Relaxed) == 0;
    let changed = axes != AXES.load(Ordering::Relaxed) || buttons as u32 != BUTTONS.load(Ordering::Relaxed);
    AXES.store(axes, Ordering::Relaxed);
    BUTTONS.store(buttons as u32, Ordering::Relaxed);
    if changed {
        PACKET.fetch_add(1, Ordering::Relaxed);
    }
    LAST_SEEN.store(unsafe { GetTickCount64() }, Ordering::Relaxed);
    if first {
        log("first input report received - pad connected");
    }

    let n = REPORT_COUNT.fetch_add(1, Ordering::Relaxed);
    if n < 3 {
        let hex: Vec<String> = data.iter().take(16).map(|b| format!("{:02x}", b)).collect();
        log(&format!("report[{}] id=0x{:02x} len={} hex={}", n, data[0], data.len(), hex.join(" ")));
    }
    if DEBUG_LOG.load(Ordering::Relaxed) == 1 && changed {
        log(&format!(
            "state btn={:04x} lx={} ly={} rx={} ry={} l2={} r2={}",
            buttons, lx, ly, rx, ry, l2, r2
        ));
    }
}

// ---------------------------------------------------------------- rumble side

unsafe fn send_rumble(left: u16, right: u16) {
    let mut h = RUMBLE_HANDLE.load(Ordering::Relaxed) as HANDLE;
    if h.is_null() {
        let path = DEV_PATH.lock().unwrap().clone();
        if path.is_empty() {
            return;
        }
        let mut with_null = path.clone();
        // raw input gives a device interface path; CreateFileW accepts it as-is
        with_null.push(0);
        h = CreateFileW(
            with_null.as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null_mut(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if h.is_null() || h as isize == -1 {
            return;
        }
        RUMBLE_HANDLE.store(h as usize, Ordering::Relaxed);
        log("rumble handle opened");
    }
    // DualShock 4 USB output report 0x05 (32 bytes).
    let mut report = [0u8; 32];
    report[0] = 0x05;
    report[1] = 0x01; // rumble enable only (leave the light bar alone)
    report[4] = (right >> 8) as u8; // small / right motor
    report[5] = (left >> 8) as u8; // large / left motor
    let mut written: u32 = 0;
    WriteFile(h, report.as_ptr(), report.len() as u32, &mut written, std::ptr::null_mut());
}

// ------------------------------------------------------------------- exports

fn build_gamepad(include_guide: bool) -> XINPUT_GAMEPAD {
    let a = AXES.load(Ordering::Relaxed);
    let b = BUTTONS.load(Ordering::Relaxed) as u16;
    let mut wb = b;
    if !include_guide {
        wb &= !BTN_GUIDE;
    }
    XINPUT_GAMEPAD {
        wButtons: wb,
        bLeftTrigger: ((a >> 32) & 0xFF) as u8,
        bRightTrigger: ((a >> 40) & 0xFF) as u8,
        sThumbLX: axis((a & 0xFF) as u8),
        sThumbLY: axis_inv(((a >> 8) & 0xFF) as u8),
        sThumbRX: axis(((a >> 16) & 0xFF) as u8),
        sThumbRY: axis_inv(((a >> 24) & 0xFF) as u8),
    }
}

#[no_mangle]
pub extern "system" fn XInputGetState(index: u32, state: *mut XINPUT_STATE) -> u32 {
    ensure_init();
    if state.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if index == VIRTUAL_INDEX.load(Ordering::Relaxed) && connected() {
        unsafe {
            let s = &mut *state;
            s.dwPacketNumber = PACKET.load(Ordering::Relaxed) | 1;
            s.Gamepad = build_gamepad(false);
        }
        return ERROR_SUCCESS;
    }
    real_get_state(index, state)
}

#[no_mangle]
pub extern "system" fn XInputGetStateEx(index: u32, state: *mut XINPUT_STATE) -> u32 {
    ensure_init();
    if state.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if index == VIRTUAL_INDEX.load(Ordering::Relaxed) && connected() {
        unsafe {
            let s = &mut *state;
            s.dwPacketNumber = PACKET.load(Ordering::Relaxed) | 1;
            s.Gamepad = build_gamepad(true);
        }
        return ERROR_SUCCESS;
    }
    real_get_state(index, state)
}

#[no_mangle]
pub extern "system" fn XInputSetState(index: u32, vibration: *mut XINPUT_VIBRATION) -> u32 {
    ensure_init();
    if vibration.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if index == VIRTUAL_INDEX.load(Ordering::Relaxed) && connected() {
        let v = unsafe { *vibration };
        unsafe { send_rumble(v.wLeftMotorSpeed, v.wRightMotorSpeed) };
        return ERROR_SUCCESS;
    }
    let p = P_SET_STATE.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, *mut XINPUT_VIBRATION) -> u32 = unsafe { std::mem::transmute(p) };
    f(index, vibration)
}

#[no_mangle]
pub extern "system" fn XInputGetCapabilities(
    index: u32,
    flags: u32,
    caps: *mut XINPUT_CAPABILITIES,
) -> u32 {
    ensure_init();
    if caps.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if index == VIRTUAL_INDEX.load(Ordering::Relaxed) && connected() {
        unsafe {
            let c = &mut *caps;
            *c = std::mem::zeroed();
            c.Type = 1; // XINPUT_DEVTYPE_GAMEPAD
            c.SubType = 1; // XINPUT_DEVSUBTYPE_GAMEPAD
            c.Flags = 1; // XINPUT_CAPS_FFB_SUPPORTED
            c.Gamepad = build_gamepad(true);
            c.Vibration.wLeftMotorSpeed = 0xFFFF;
            c.Vibration.wRightMotorSpeed = 0xFFFF;
        }
        return ERROR_SUCCESS;
    }
    let p = P_GET_CAPS.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, u32, *mut XINPUT_CAPABILITIES) -> u32 =
        unsafe { std::mem::transmute(p) };
    f(index, flags, caps)
}

#[no_mangle]
pub extern "system" fn XInputGetBatteryInformation(
    index: u32,
    dev_type: u8,
    battery: *mut XINPUT_BATTERY_INFORMATION,
) -> u32 {
    ensure_init();
    if battery.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if index == VIRTUAL_INDEX.load(Ordering::Relaxed) && connected() {
        unsafe {
            let b = &mut *battery;
            b.BatteryType = 1; // BATTERY_TYPE_WIRED
            b.BatteryLevel = 3; // BATTERY_LEVEL_FULL
        }
        return ERROR_SUCCESS;
    }
    let p = P_GET_BATTERY.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, u8, *mut XINPUT_BATTERY_INFORMATION) -> u32 =
        unsafe { std::mem::transmute(p) };
    f(index, dev_type, battery)
}

#[no_mangle]
pub extern "system" fn XInputGetKeystroke(
    index: u32,
    flags: u32,
    keystroke: *mut XINPUT_KEYSTROKE,
) -> u32 {
    ensure_init();
    let p = P_GET_KEYSTROKE.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, u32, *mut XINPUT_KEYSTROKE) -> u32 =
        unsafe { std::mem::transmute(p) };
    f(index, flags, keystroke)
}

#[no_mangle]
pub extern "system" fn XInputEnable(enable: BOOL) {
    ensure_init();
    let p = P_ENABLE.load(Ordering::Relaxed);
    if !p.is_null() {
        let f: extern "system" fn(BOOL) = unsafe { std::mem::transmute(p) };
        f(enable);
    }
}

#[no_mangle]
pub extern "system" fn XInputGetAudioDeviceIds(
    index: u32,
    render_id: *mut u16,
    render_count: *mut u32,
    capture_id: *mut u16,
    capture_count: *mut u32,
) -> u32 {
    ensure_init();
    let p = P_GET_AUDIO_IDS.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, *mut u16, *mut u32, *mut u16, *mut u32) -> u32 =
        unsafe { std::mem::transmute(p) };
    f(index, render_id, render_count, capture_id, capture_count)
}

#[no_mangle]
pub extern "system" fn XInputGetDSoundAudioDeviceGuids(
    index: u32,
    render: *mut c_void,
    capture: *mut c_void,
) -> u32 {
    ensure_init();
    let p = P_GET_DSOUND_GUIDS.load(Ordering::Relaxed);
    if p.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let f: extern "system" fn(u32, *mut c_void, *mut c_void) -> u32 =
        unsafe { std::mem::transmute(p) };
    f(index, render, capture)
}
