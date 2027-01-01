//! PanDaSys deployment background (Rust + CPUI, CPU-rendered).
//!
//! Replaces the C++/GDI+ wall: all UI is painted by CPUI's software renderer through
//! `Frame` inside a full-screen `custom_area`, with per-area revisions so the animated
//! about card only damages its own rectangle. Win32 compatibility down to Windows XP /
//! Windows 7 / Windows 8.x comes from `YY_Thunks_for_WinXP.obj` (linked by CI) and the
//! 5.01 / 5.02 PE subsystem stamp.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bg;
mod gfx;
mod motion;
mod win;

use cpui::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use cpui::{
    Appearance, AppControl, Color, Font, FontSet, FontSpec, FontWeight, FontWeights, Frame, Options,
    Rect, Theme, Ui, Waker, Window,
};
use motion::{Ease, EASE_TAU};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const FONT_BYTES: &[u8] = include_bytes!("../fonts/MiSans-Medium-Subset.ttf");

const DEFAULT_TITLE: &str = "正在部署系统，请勿操作电脑";
const DEFAULT_STATUS: &str = "正在安装系统与驱动程序，请稍候";

const TAG_BG: u32 = 1;
const TAG_HEAD: u32 = 2;
const TAG_SYS: u32 = 3;
const TAG_ABOUT: u32 = 4;
const TAG_BTN_CLOSE: u32 = 5;
const TAG_BTN_MIN: u32 = 6;
const TAG_MINI: u32 = 10;

const BTN_NONE: u8 = 0;
const BTN_CLOSE: u8 = 1;
const BTN_MIN: u8 = 2;

const MUTEX_NAME: &str = "Local\\PanDaSysOSC.Wall.Singleton.v1";
const EVENT_SHOW: &str = "Local\\PanDaSysOSC.Wall.Show.v1";
const EVENT_HIDE: &str = "Local\\PanDaSysOSC.Wall.Hide.v1";
const EVENT_EXIT: &str = "Local\\PanDaSysOSC.Wall.Exit.v1";

/// Design tokens in DIP (logical pixels at 100%); multiplied by `--ui-scale`.
/// Spacing follows an 8px grid; card padding / radius are shared across every surface.
mod dip {
    pub const PAD_OUTER: f32 = 24.0;
    pub const MODULE_GAP: f32 = 24.0;
    pub const ICON_GAP: f32 = 8.0;
    pub const CHEV_GAP: f32 = 12.0;

    pub const TITLE_TOP: f32 = 48.0;
    pub const TITLE_SUB_GAP: f32 = 8.0;
    pub const HEAD_H: f32 = 104.0;
    pub const HEAD_BADGE: f32 = 40.0;
    pub const HEAD_GAP: f32 = 16.0;
    pub const HEAD_TAG_H: f32 = 22.0;
    pub const HEAD_TAG_PAD_X: f32 = 8.0;
    pub const HEAD_TAG_GAP: f32 = 8.0;

    pub const BTN_SIZE: f32 = 40.0;
    pub const BTN_GAP: f32 = 8.0;

    pub const CARD_W: f32 = 540.0;
    pub const CARD_RADIUS: f32 = 16.0;
    pub const CARD_PAD: f32 = 24.0;
    pub const CHIP: f32 = 40.0;
    pub const CHIP_TEXT_GAP: f32 = 12.0;

    /// Fixed height of one hardware block and of the whole system card, so layout and
    /// painting never drift apart.
    pub const SYS_BLOCK_H: f32 = 52.0;
    pub const SYS_CARD_H: f32 = CARD_PAD * 2.0 + SYS_BLOCK_H * 2.0 + MODULE_GAP;

    // Compact "about" bar in the spirit of the original single-line Wall footer: a 32px
    // pill that unfolds into a tight 400px card, one step below the sysinfo card.
    pub const ABOUT_BOTTOM_MARGIN: f32 = 24.0;
    pub const ABOUT_COLLAPSED_H: f32 = 32.0;
    pub const ABOUT_EXPANDED_W: f32 = 400.0;
    pub const ABOUT_PAD_X: f32 = 16.0;
    pub const ABOUT_HEAD_H: f32 = 32.0;
    pub const ABOUT_BODY_GAP: f32 = 8.0;
    pub const ABOUT_ROW_H: f32 = 20.0;
    pub const ABOUT_ROW_GAP: f32 = 4.0;
    pub const ABOUT_BOTTOM_PAD: f32 = 16.0;
    pub const ABOUT_ICON: f32 = 16.0;
    pub const ABOUT_CHEVRON: f32 = 12.0;
    pub const ABOUT_KEY_W: f32 = 56.0;
    pub const ABOUT_KEY_GAP: f32 = 8.0;
    /// Below this side-space the about card stacks above the system card instead of squeezing.
    pub const ABOUT_MIN_SIDE: f32 = 320.0;

    pub const MINI_W: f32 = 336.0;
    pub const MINI_H: f32 = 64.0;
    pub const MINI_SCREEN_GAP: f32 = 16.0;
    pub const MINI_RADIUS: f32 = 16.0;
}

fn mini_window() -> Window {
    Window::named("mini")
}

fn font_set() -> FontSet {
    let mut fonts = FontSet::default();
    fonts.ui = vec![FontSpec::Bytes(FONT_BYTES)];
    fonts.mono = vec![FontSpec::Name("Consolas".to_string())];
    fonts.weights = FontWeights::uniform(FontWeight::NORMAL);
    fonts.cjk_language = Some("zh-CN".to_string());
    fonts
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn trim_ws(s: &str) -> String {
    s.trim_matches(|c: char| {
        c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == '\u{feff}' || c == '\u{3000}'
    })
    .to_string()
}

fn decode_text(raw: &[u8]) -> Option<String> {
    if raw.is_empty() {
        return Some(String::new());
    }
    if raw.len() >= 2 && raw[0] == 0xFF && raw[1] == 0xFE {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&units));
    }
    let body = if raw.len() >= 3 && raw[0] == 0xEF && raw[1] == 0xBB && raw[2] == 0xBF {
        &raw[3..]
    } else {
        raw
    };
    if let Ok(s) = std::str::from_utf8(body) {
        return Some(s.to_string());
    }
    win::acp_to_string(body)
}

fn read_first_line(path: &Path) -> Option<String> {
    let raw = fs::read(path).ok()?;
    if raw.len() > 128 * 1024 {
        return None;
    }
    let text = decode_text(&raw)?;
    for line in text.split(|c| c == '\n' || c == '\r') {
        let t = trim_ws(line);
        if !t.is_empty() {
            return Some(t);
        }
    }
    Some(String::new())
}

fn file_times(path: &Path) -> (Option<SystemTime>, u64) {
    match fs::metadata(path) {
        Ok(md) => (md.modified().ok(), md.len()),
        Err(_) => (None, 0),
    }
}

fn is_file(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.is_file()).unwrap_or(false)
}

fn mix(h: &mut u64, v: u64) {
    *h ^= v
        .wrapping_add(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(*h << 6)
        .wrapping_add(*h >> 2);
}

fn mix_str(h: &mut u64, s: &str) {
    mix(h, s.len() as u64);
    for b in s.bytes() {
        mix(h, b as u64);
    }
}

fn mix_f32(h: &mut u64, v: f32) {
    mix(h, v.to_bits() as u64);
}

fn hash2(a: u64, b: u64) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    mix(&mut h, a);
    mix(&mut h, b);
    h
}

fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn collapse_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits a deployment status such as `[API] 正在应用万能驱动...` into an optional
/// bracket tag (`API`) and the message body. Leaves other text untouched.
fn split_status_tag(status: &str) -> (Option<&str>, &str) {
    if let Some(rest) = status.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let tag = &rest[..end];
            let msg = rest[end + 1..].trim_start();
            if (1..=6).contains(&tag.len())
                && tag.bytes().all(|b| b.is_ascii_alphanumeric())
                && !msg.is_empty()
            {
                return (Some(tag), msg);
            }
        }
    }
    (None, status)
}

// ---------------------------------------------------------------------------
// Config / shared instance state
// ---------------------------------------------------------------------------

struct Config {
    exe_dir: PathBuf,
    wall_dir: PathBuf,
    wallname_path: PathBuf,
    heading_version_path: PathBuf,
    osc_version_path: PathBuf,
    no_taskbar_hide: bool,
    clear_wallpaper: bool,
    ui_scale: f32,
    start_cmd: u8, // 1 show, 2 hide, 3 exit
}

impl Config {
    fn from_args() -> Config {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let sys_drive = win::env_var("SystemDrive").unwrap_or_else(|| "C:".to_string());
        let mut wall_dir = PathBuf::from(format!("{}\\Windows\\Setup", sys_drive));
        let mut no_taskbar_hide = false;
        let mut clear_wallpaper = false;
        let mut ui_scale = 1.0f32;
        let mut start_cmd = 1u8;

        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0usize;
        while i < args.len() {
            let a = &args[i];
            let low = a.to_ascii_lowercase();
            if low == "/hide" || low == "--hide" {
                start_cmd = 2;
            } else if low == "/exit" || low == "--exit" {
                start_cmd = 3;
            } else if low == "/show" || low == "--show" {
                start_cmd = 1;
            } else if low == "--no-taskbar-hide" {
                no_taskbar_hide = true;
            } else if low == "--clear-wallpaper" {
                clear_wallpaper = true;
            } else if low == "--setup-dir" && i + 1 < args.len() {
                i += 1;
                wall_dir = PathBuf::from(&args[i]);
            } else if low.starts_with("--setup-dir=") {
                wall_dir = PathBuf::from(&a[12..]);
            } else if let Some(rest) = low.strip_prefix("--ui-scale=") {
                if let Ok(v) = rest.parse::<f32>() {
                    if (0.5..=4.0).contains(&v) {
                        ui_scale = v;
                    }
                }
            }
            i += 1;
        }
        let trimmed = trim_ws(&wall_dir.to_string_lossy());
        let wall_dir = if trimmed.len() <= 3 {
            PathBuf::from(trimmed)
        } else {
            PathBuf::from(trimmed.trim_end_matches(|c: char| c == '\\' || c == '/'))
        };
        let wallname_path = wall_dir.join("wallname.txt");
        let heading_version_path = wall_dir
            .parent()
            .map(|p| p.join("Version.txt"))
            .unwrap_or_else(|| PathBuf::from("\\Version.txt"));
        let osc_version_path = exe_dir.join("Version.txt");
        Config {
            exe_dir,
            wall_dir,
            wallname_path,
            heading_version_path,
            osc_version_path,
            no_taskbar_hide,
            clear_wallpaper,
            ui_scale,
            start_cmd,
        }
    }
}

struct SharedCmd {
    cmd: AtomicU8,
    waker: Mutex<Option<Waker>>,
}

impl SharedCmd {
    fn new() -> SharedCmd {
        SharedCmd {
            cmd: AtomicU8::new(0),
            waker: Mutex::new(None),
        }
    }
    fn push(&self, cmd: u8) {
        self.cmd.store(cmd, Ordering::SeqCst);
        if let Ok(guard) = self.waker.lock() {
            if let Some(w) = guard.as_ref() {
                w.wake();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

struct WallApp {
    cfg: Config,
    pal: gfx::Palette,
    shared: Arc<SharedCmd>,
    _mutex: win::HANDLE,
    thread_started: bool,
    cleaned: bool,
    exit_requested: bool,
    delete_wallname_on_exit: bool,
    pending_show: Option<bool>,

    cpu_name: String,
    product_short: String,
    build_full: String,
    mirror_ver: String,
    osc_ver: String,
    heading: String,
    status: String,
    about_rows: Vec<(String, String)>,

    mem_total_gb: f64,
    mem_used_gb: f64,
    mem_percent: i32,
    cpu_percent: i32,
    cpu_valid: bool,
    cpu_last: Option<win::CpuTimes>,

    show_min_btn: bool,
    show_close_btn: bool,
    wall_visible: bool,

    last_frame: Instant,
    last_status_poll: Instant,
    last_perf_poll: Instant,
    last_meta_poll: Instant,
    last_place_poll: Instant,

    wallpaper_path: String,
    wallpaper_mtime: Option<SystemTime>,
    wallpaper_size: u64,
    bg: Option<bg::Background>,
    bg_version: u64,
    bg_src_mtime: Option<SystemTime>,
    bg_src_size: u64,
    heading_ver_mtime: Option<SystemTime>,
    heading_ver_size: u64,
    osc_ver_mtime: Option<SystemTime>,
    osc_ver_size: u64,

    ease: Ease,
    hover_about: bool,
    pinned: bool,
    progress: f32,
    about_name_w: f32,
    about_ver_w: f32,
    about_measured: bool,
    hover_btn: u8, // BTN_CLOSE / BTN_MIN
    down_btn: u8,
    close_hover: Ease,
    close_press: Ease,
    min_hover: Ease,
    min_press: Ease,
    mini_hover: Ease,

    main_hwnd: isize,
    mini_hwnd: isize,
    mini_placed: Option<(i32, i32, i32, i32)>,
    force_rev: u64,
}

impl WallApp {
    fn new(cfg: Config, shared: Arc<SharedCmd>, mutex: win::HANDLE) -> WallApp {
        let pal = gfx::palette();
        let now = Instant::now();
        let past = now - Duration::from_secs(3600);
        let start_hidden = cfg.start_cmd == 2;

        let (cpu_name, product_short, build_full) = collect_static_info();
        let mut app = WallApp {
            cfg,
            pal,
            shared,
            _mutex: mutex,
            thread_started: false,
            cleaned: false,
            exit_requested: false,
            delete_wallname_on_exit: false,
            pending_show: None,
            cpu_name,
            product_short,
            build_full,
            mirror_ver: String::new(),
            osc_ver: String::new(),
            heading: DEFAULT_TITLE.to_string(),
            status: DEFAULT_STATUS.to_string(),
            about_rows: Vec::new(),
            mem_total_gb: 0.0,
            mem_used_gb: 0.0,
            mem_percent: 0,
            cpu_percent: 0,
            cpu_valid: false,
            cpu_last: win::system_times(),
            show_min_btn: false,
            show_close_btn: false,
            wall_visible: !start_hidden,
            last_frame: now,
            last_status_poll: past,
            last_perf_poll: past,
            last_meta_poll: past,
            last_place_poll: past,
            wallpaper_path: String::new(),
            wallpaper_mtime: None,
            wallpaper_size: 0,
            bg: None,
            bg_version: 0,
            bg_src_mtime: None,
            bg_src_size: 0,
            heading_ver_mtime: None,
            heading_ver_size: 0,
            osc_ver_mtime: None,
            osc_ver_size: 0,
            ease: Ease::new(0.0, EASE_TAU, 0.004),
            hover_about: false,
            pinned: false,
            progress: 0.0,
            about_name_w: 0.0,
            about_ver_w: 0.0,
            about_measured: false,
            hover_btn: BTN_NONE,
            down_btn: BTN_NONE,
            close_hover: Ease::new(0.0, EASE_TAU, 0.004),
            close_press: Ease::new(0.0, EASE_TAU, 0.004),
            min_hover: Ease::new(0.0, EASE_TAU, 0.004),
            min_press: Ease::new(0.0, EASE_TAU, 0.004),
            mini_hover: Ease::new(0.0, EASE_TAU, 0.004),
            main_hwnd: 0,
            mini_hwnd: 0,
            mini_placed: None,
            force_rev: 0,
        };
        app.refresh_memory();
        app.refresh_cpu();
        app.refresh_buttons_visibility();
        app.refresh_heading_from_disk();
        app.refresh_osc_ver();
        app.refresh_wallpaper_source(true);
        if let Some(v) = read_first_line(&app.cfg.wallname_path) {
            if !v.is_empty() && !v.eq_ignore_ascii_case("exit") {
                app.status = v;
            }
        }
        app
    }

    fn wake(&self) {
        if let Ok(guard) = self.shared.waker.lock() {
            if let Some(w) = guard.as_ref() {
                w.wake();
            }
        }
    }

    fn options_main(&self, visible: bool) -> Options {
        Options::new("PanDaSys 部署背景")
            .size(1024.0, 768.0)
            .fullscreen(true)
            .decorations(false)
            .always_on_top(true)
            .focused(false)
            .skip_taskbar(true)
            .resizable(false)
            .visible(visible)
            .fonts(font_set())
            .appearance(Appearance::Light)
            .themes(Theme::light(), Theme::light())
    }

    fn options_mini(&self) -> Options {
        let k = self.cfg.ui_scale;
        Options::new("PanDaSys 部署中")
            .size(dip::MINI_W * k, dip::MINI_H * k)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .focused(false)
            .skip_taskbar(true)
            .resizable(false)
            .visible(true)
            .fonts(font_set())
            .appearance(Appearance::Light)
            .themes(Theme::light(), Theme::light())
    }

    // -- data refreshes ----------------------------------------------------

    fn rebuild_about_rows(&mut self) {
        self.about_rows.clear();
        self.about_rows
            .push(("系统版本".to_string(), self.product_short.clone()));
        self.about_rows
            .push(("内部版本".to_string(), self.build_full.clone()));
        if !self.mirror_ver.is_empty() {
            self.about_rows
                .push(("镜像版本".to_string(), self.mirror_ver.clone()));
        }
        if !self.osc_ver.is_empty() {
            self.about_rows
                .push(("OSC 版本".to_string(), self.osc_ver.clone()));
        }
    }

    fn refresh_heading_from_disk(&mut self) {
        let v = read_first_line(&self.cfg.heading_version_path).unwrap_or_default();
        if !v.is_empty() {
            self.heading = v.clone();
            self.mirror_ver = v;
        } else {
            self.heading = DEFAULT_TITLE.to_string();
            self.mirror_ver.clear();
        }
        self.rebuild_about_rows();
    }

    fn refresh_osc_ver(&mut self) {
        if let Some(v) = read_first_line(&self.cfg.osc_version_path) {
            if !v.is_empty() && self.osc_ver != v {
                self.osc_ver = v;
                self.rebuild_about_rows();
            }
        }
    }

    fn refresh_status_from_disk(&mut self) {
        if let Some(v) = read_first_line(&self.cfg.wallname_path) {
            if v.eq_ignore_ascii_case("exit") {
                if !self.exit_requested {
                    self.exit_requested = true;
                    self.delete_wallname_on_exit = true;
                    self.wake();
                }
                return;
            }
            let next = if v.is_empty() { DEFAULT_STATUS.to_string() } else { v };
            self.status = next;
        }
    }

    fn refresh_memory(&mut self) {
        if let Some(m) = win::memory_status() {
            self.mem_total_gb = m.total_gb;
            self.mem_used_gb = m.used_gb;
            self.mem_percent = m.percent;
        }
    }

    fn refresh_cpu(&mut self) {
        let Some(now) = win::system_times() else { return };
        if let Some(prev) = self.cpu_last {
            if now.idle > prev.idle && now.kernel >= prev.kernel && now.user >= prev.user {
                let d_idle = now.idle - prev.idle;
                let d_kernel = now.kernel - prev.kernel;
                let d_user = now.user - prev.user;
                let total = d_kernel + d_user;
                if total > 0 && total >= d_idle {
                    let busy = total - d_idle;
                    self.cpu_percent =
                        (((busy * 100 + total / 2) / total) as i32).clamp(0, 100);
                    self.cpu_valid = true;
                }
            }
        }
        self.cpu_last = Some(now);
    }

    fn refresh_buttons_visibility(&mut self) {
        let wow = if win::is_64bit_os() { win::KEY_WOW64_64KEY } else { 0 };
        let mut show = false;
        if let Some(state) = win::read_reg_string(
            win::hk_local_machine(),
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Setup\\State",
            "ImageState",
            wow,
        ) {
            if state.eq_ignore_ascii_case("IMAGE_STATE_COMPLETE") {
                show = true;
            }
        }
        if !show && win::is_explorer_running() {
            show = true;
        }
        if !show && is_file(Path::new("X:\\Windows\\PanDaPE\\Icon\\X.ico")) {
            show = true;
        }
        let show_close = show && !self.cfg.wall_dir.join("Set").is_dir();
        self.show_min_btn = show;
        self.show_close_btn = show_close;
    }

    fn refresh_version_files(&mut self) {
        let (mt, sz) = file_times(&self.cfg.heading_version_path);
        if mt != self.heading_ver_mtime || sz != self.heading_ver_size {
            self.heading_ver_mtime = mt;
            self.heading_ver_size = sz;
            self.refresh_heading_from_disk();
        }
        let (mt, sz) = file_times(&self.cfg.osc_version_path);
        if mt != self.osc_ver_mtime || sz != self.osc_ver_size {
            self.osc_ver_mtime = mt;
            self.osc_ver_size = sz;
            self.refresh_osc_ver();
        }
    }

    fn pick_wallpaper_path(&self) -> String {
        let custom = self.cfg.wall_dir.join("Set").join("BG.jpg");
        if is_file(&custom) {
            return custom.to_string_lossy().into_owned();
        }
        let bundled = self.cfg.exe_dir.join("bg.jpg");
        if is_file(&bundled) {
            return bundled.to_string_lossy().into_owned();
        }
        let custom_png = self.cfg.wall_dir.join("Set").join("BG.png");
        if is_file(&custom_png) {
            return custom_png.to_string_lossy().into_owned();
        }
        if let Some(sys) = win::read_reg_string(
            win::hk_current_user(),
            "Control Panel\\Desktop",
            "WallPaper",
            0,
        ) {
            if !sys.is_empty() && is_file(Path::new(&sys)) {
                return sys;
            }
        }
        let win_dir = win::windows_dir();
        let img0 = format!("{}\\Web\\Wallpaper\\Windows\\img0.jpg", win_dir);
        if is_file(Path::new(&img0)) {
            return img0;
        }
        let bliss = format!("{}\\Web\\Wallpaper\\Bliss.bmp", win_dir);
        if is_file(Path::new(&bliss)) {
            return bliss;
        }
        String::new()
    }

    fn refresh_wallpaper_source(&mut self, force: bool) {
        let path = self.pick_wallpaper_path();
        let (mtime, size) = if path.is_empty() {
            (None, 0)
        } else {
            file_times(Path::new(&path))
        };
        if force
            || path != self.wallpaper_path
            || mtime != self.wallpaper_mtime
            || size != self.wallpaper_size
        {
            self.wallpaper_path = path;
            self.wallpaper_mtime = mtime;
            self.wallpaper_size = size;
        }
    }

    fn bg_needs_rebuild(&self, w: f32, h: f32) -> bool {
        match &self.bg {
            None => true,
            Some(b) => {
                let pw = w.round().max(1.0) as u32;
                let ph = h.round().max(1.0) as u32;
                b.key.w != pw
                    || b.key.h != ph
                    || b.key.path != self.wallpaper_path
                    || b.key.clear != self.cfg.clear_wallpaper
                    || self.bg_src_mtime != self.wallpaper_mtime
                    || self.bg_src_size != self.wallpaper_size
            }
        }
    }

    fn rebuild_bg(&mut self, w: f32, h: f32) {
        let pw = w.round().max(1.0) as u32;
        let ph = h.round().max(1.0) as u32;
        let key = bg::BgKey {
            w: pw,
            h: ph,
            path: self.wallpaper_path.clone(),
            clear: self.cfg.clear_wallpaper,
        };
        let theme = bg::BgTheme {
            page_rgb: gfx::rgb8(self.pal.page_bg),
            overlay_rgb: (250, 250, 250),
            overlay_alpha: if self.cfg.clear_wallpaper { 162 } else { 190 },
            sigma: gfx::BLUR_SIGMA,
        };
        self.bg = Some(bg::build_background(key, &theme));
        self.bg_src_mtime = self.wallpaper_mtime;
        self.bg_src_size = self.wallpaper_size;
        self.bg_version = self.bg_version.wrapping_add(1);
    }

    // -- polling -----------------------------------------------------------

    fn poll(&mut self, now: Instant) {
        let cmd = self.shared.cmd.swap(0, Ordering::SeqCst);
        if cmd != 0 {
            self.handle_cmd(cmd);
        }
        if now.duration_since(self.last_status_poll) >= Duration::from_millis(280) {
            self.last_status_poll = now;
            self.refresh_status_from_disk();
        }
        if now.duration_since(self.last_perf_poll) >= Duration::from_millis(900) {
            self.last_perf_poll = now;
            self.refresh_memory();
            self.refresh_cpu();
        }
        if now.duration_since(self.last_meta_poll) >= Duration::from_millis(3000) {
            self.last_meta_poll = now;
            self.refresh_buttons_visibility();
            self.refresh_version_files();
            self.refresh_wallpaper_source(false);
            if self.wall_visible && !self.cfg.no_taskbar_hide {
                win::set_taskbar_visible(false);
            }
        }
    }

    fn handle_cmd(&mut self, cmd: u8) {
        match cmd {
            1 => {
                self.pending_show = Some(true);
                self.wake();
            }
            2 => {
                self.pending_show = Some(false);
                self.wake();
            }
            3 => {
                self.exit_requested = true;
                self.delete_wallname_on_exit = false;
                self.wake();
            }
            _ => {}
        }
    }

    // -- window show / hide -------------------------------------------------

    fn apply_visibility(&mut self, app: &mut AppControl<'_>, show_wall: bool) {
        let mini = mini_window();
        if show_wall {
            self.wall_visible = true;
            if !self.cfg.no_taskbar_hide {
                win::set_taskbar_visible(false);
            }
            if app.windows().contains(&Window::MAIN) {
                app.show_window(Window::MAIN);
            } else {
                app.open_window(Window::MAIN, self.options_main(true));
            }
            if app.windows().contains(&mini) {
                app.hide_window(mini);
            }
            self.force_rev = self.force_rev.wrapping_add(1);
        } else {
            self.wall_visible = false;
            if !self.cfg.no_taskbar_hide {
                win::set_taskbar_visible(true);
            }
            if app.windows().contains(&Window::MAIN) {
                app.hide_window(Window::MAIN);
            }
            if app.windows().contains(&mini) {
                app.show_window(mini);
            } else {
                app.open_window(mini, self.options_mini());
            }
        }
    }

    fn finish_exit(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        if self.delete_wallname_on_exit {
            let _ = fs::remove_file(&self.cfg.wallname_path);
        }
        win::set_taskbar_visible(true);
    }

    // -- layout ------------------------------------------------------------

    fn about_rect(&self, w: f32, h: f32) -> Rect {
        let k = self.cfg.ui_scale;
        let s = |v: f32| v * k;
        let pad = s(dip::PAD_OUTER);
        let collapsed_h = s(dip::ABOUT_COLLAPSED_H);
        let n = self.about_rows.len().max(1) as f32;
        let expanded_h = s(dip::ABOUT_HEAD_H
            + dip::ABOUT_BODY_GAP
            + n * dip::ABOUT_ROW_H
            + (n - 1.0) * dip::ABOUT_ROW_GAP
            + dip::ABOUT_BOTTOM_PAD);

        // Responsive: side-by-side while there is room for the expanded card; otherwise the
        // about card stacks above the system card so the two never overlap.
        let sys_w = s(dip::CARD_W).min(w - 2.0 * pad).max(0.0);
        let side = w - sys_w - 2.0 * pad - s(dip::MODULE_GAP);
        let stacked = side < s(dip::ABOUT_MIN_SIDE);
        let max_w = (if stacked { w - 2.0 * pad } else { side }).max(1.0);
        let expanded_w = s(dip::ABOUT_EXPANDED_W).min(max_w).max(1.0);

        let (name_w, ver_w) = if self.about_measured {
            (self.about_name_w, self.about_ver_w)
        } else {
            (
                s(80.0),
                if self.osc_ver.is_empty() { 0.0 } else { s(32.0) },
            )
        };
        let ver_gap = if self.osc_ver.is_empty() {
            0.0
        } else {
            s(dip::ICON_GAP)
        };
        let collapsed_w = s(dip::ABOUT_PAD_X) * 2.0
            + s(dip::ABOUT_ICON)
            + s(dip::ICON_GAP)
            + name_w
            + ver_gap
            + ver_w
            + s(dip::CHEV_GAP)
            + s(dip::ABOUT_CHEVRON);

        let e = self.progress.clamp(0.0, 1.0);
        let cw = lerp_f(collapsed_w, expanded_w, e).max(1.0);
        let ch = lerp_f(collapsed_h, expanded_h, e).max(1.0);
        let right = w - pad;
        let bottom = h
            - s(dip::ABOUT_BOTTOM_MARGIN)
            - if stacked {
                s(dip::SYS_CARD_H) + s(dip::MODULE_GAP)
            } else {
                0.0
            };
        Rect::new(right - cw, bottom - ch, cw, ch)
    }

    fn heading_rev(&self, w: f32) -> u64 {
        let mut h = 0x1111_2222_3333_4444u64;
        mix_str(&mut h, &self.heading);
        mix_str(&mut h, &self.status);
        mix_f32(&mut h, w);
        mix_f32(&mut h, self.cfg.ui_scale);
        h
    }

    fn sysinfo_rev(&self, w: f32, k: f32) -> u64 {
        let mut h = 0x5555_6666_7777_8888u64;
        mix(&mut h, self.cpu_percent as u64);
        mix(&mut h, self.cpu_valid as u64);
        mix(&mut h, self.mem_percent as u64);
        mix(&mut h, self.mem_used_gb.to_bits());
        mix(&mut h, self.mem_total_gb.to_bits());
        mix_str(&mut h, &self.cpu_name);
        mix_f32(&mut h, w);
        mix_f32(&mut h, k);
        mix(&mut h, self.force_rev);
        h
    }

    // -- UI ------------------------------------------------------------------

    fn ui_main(&mut self, ui: &mut Ui<'_>, dt: f32) {
        let (w, h) = ui.window_size();
        if w <= 1.0 || h <= 1.0 {
            return;
        }
        if let Ok(handle) = ui.window_handle() {
            if let RawWindowHandle::Win32(w32) = handle.as_raw() {
                let hwnd = w32.hwnd.get() as isize;
                if hwnd != self.main_hwnd {
                    self.main_hwnd = hwnd;
                    win::make_no_activate_topmost(hwnd);
                }
            }
        }

        // Advance the animation from the hover/pin state read last frame so the area
        // geometry declared below and the card painted later in the frame agree.
        let target = if self.hover_about || self.pinned { 1.0 } else { 0.0 };
        self.ease.set_target(target);
        self.ease.step(dt);
        self.progress = self.ease.current.clamp(0.0, 1.0);
        let mut animating = self.ease.running();

        if self.bg_needs_rebuild(w, h) {
            self.rebuild_bg(w, h);
        }

        let k = self.cfg.ui_scale;
        let pad = dip::PAD_OUTER * k;
        let head_w = (w - 2.0 * pad).max(0.0);
        let head_h = dip::HEAD_H * k;
        let sys_w = (dip::CARD_W * k).min(w - 2.0 * pad).max(0.0);
        let sys_h = dip::SYS_CARD_H * k;
        let about = self.about_rect(w, h);
        let btn = dip::BTN_SIZE * k;
        let btn_gap = dip::BTN_GAP * k;
        let bottom = dip::ABOUT_BOTTOM_MARGIN * k;
        let side = w - sys_w - 2.0 * pad - dip::MODULE_GAP * k;
        let about_bottom = bottom
            + if side < dip::ABOUT_MIN_SIDE * k {
                sys_h + dip::MODULE_GAP * k
            } else {
                0.0
            };

        let bg_rev = hash2(self.bg_version, self.force_rev);
        let head_rev = self.heading_rev(w);
        let sys_rev = self.sysinfo_rev(w, k);
        let show_min = self.show_min_btn;
        let show_close = self.show_close_btn;

        let mut hover_about = false;
        let mut toggle_pin = false;
        let mut hover_btn: u8 = BTN_NONE;
        let mut down_btn: u8 = BTN_NONE;
        let mut act_min = false;
        let mut act_close = false;
        let mut want_pointer = false;

        ui.stack().w_fill().h_fill().children(|ui| {
            ui.custom_area(TAG_BG, w, h)
                .absolute()
                .left(0.0)
                .top(0.0)
                .opaque()
                .revision(bg_rev)
                .pointer_events_none();
            ui.custom_area(TAG_HEAD, head_w, head_h)
                .absolute()
                .left(pad)
                .top(dip::TITLE_TOP * k)
                .revision(head_rev)
                .pointer_events_none();
            ui.custom_area(TAG_SYS, sys_w, sys_h)
                .absolute()
                .left(pad)
                .bottom(bottom)
                .revision(sys_rev)
                .pointer_events_none();

            let about_resp = ui
                .custom_area(TAG_ABOUT, about.w, about.h)
                .absolute()
                .right(pad)
                .bottom(about_bottom)
                .track_pointer()
                .response();
            if about_resp.hovered() {
                hover_about = true;
                want_pointer = true;
            }
            if about_resp.clicked() {
                toggle_pin = true;
            }

            if show_min {
                let r = ui
                    .custom_area(TAG_BTN_MIN, btn, btn)
                    .absolute()
                    .right(pad + btn + btn_gap)
                    .top(dip::PAD_OUTER * k)
                    .response();
                if r.hovered() {
                    hover_btn = BTN_MIN;
                    want_pointer = true;
                }
                if r.pressed() {
                    down_btn = BTN_MIN;
                }
                if r.clicked() {
                    act_min = true;
                }
            }
            if show_close {
                let r = ui
                    .custom_area(TAG_BTN_CLOSE, btn, btn)
                    .absolute()
                    .right(pad)
                    .top(dip::PAD_OUTER * k)
                    .response();
                if r.hovered() {
                    hover_btn = BTN_CLOSE;
                    want_pointer = true;
                }
                if r.pressed() {
                    down_btn = BTN_CLOSE;
                }
                if r.clicked() {
                    act_close = true;
                }
            }
        });

        self.hover_about = hover_about;
        self.hover_btn = hover_btn;
        self.down_btn = down_btn;

        // Control hover/press fades share the same exponential curve as the about card.
        self.close_hover.set_target(if hover_btn == BTN_CLOSE { 1.0 } else { 0.0 });
        self.close_press.set_target(if down_btn == BTN_CLOSE { 1.0 } else { 0.0 });
        self.min_hover.set_target(if hover_btn == BTN_MIN { 1.0 } else { 0.0 });
        self.min_press.set_target(if down_btn == BTN_MIN { 1.0 } else { 0.0 });
        animating |= self.close_hover.step(dt)
            | self.close_press.step(dt)
            | self.min_hover.step(dt)
            | self.min_press.step(dt);

        if want_pointer {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        if toggle_pin {
            self.pinned = !self.pinned;
            ui.request_repaint();
        }
        if act_min {
            self.pending_show = Some(false);
            self.wake();
        }
        if act_close {
            self.exit_requested = true;
            self.delete_wallname_on_exit = false;
            self.wake();
        }

        if animating || !self.about_measured {
            ui.request_repaint();
        }
        ui.request_repaint_after(Duration::from_millis(if animating { 32 } else { 110 }));
    }

    fn ui_mini(&mut self, ui: &mut Ui<'_>, now: Instant, dt: f32) {
        let (w, h) = ui.window_size();
        if w <= 1.0 || h <= 1.0 {
            return;
        }
        if let Ok(handle) = ui.window_handle() {
            if let RawWindowHandle::Win32(w32) = handle.as_raw() {
                self.mini_hwnd = w32.hwnd.get() as isize;
            }
        }
        if now.duration_since(self.last_place_poll) >= Duration::from_millis(900) {
            self.last_place_poll = now;
            self.place_mini();
        }
        let mut resp: Option<cpui::Response> = None;
        ui.stack().w_fill().h_fill().children(|ui| {
            resp = Some(
                ui.custom_area(TAG_MINI, w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .response(),
            );
        });
        let (hovered, clicked) = match resp {
            Some(r) => (r.hovered(), r.clicked()),
            None => (false, false),
        };
        if hovered {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        if clicked {
            self.pending_show = Some(true);
            self.wake();
        }
        self.mini_hover.set_target(if hovered { 1.0 } else { 0.0 });
        let animating = self.mini_hover.step(dt);
        if animating {
            ui.request_repaint();
        }
        ui.request_repaint_after(Duration::from_millis(if animating { 32 } else { 200 }));
    }

    fn place_mini(&mut self) {
        if self.mini_hwnd == 0 {
            return;
        }
        let p = win::mini_placement(
            self.cfg.ui_scale,
            dip::MINI_W,
            dip::MINI_H,
            dip::MINI_SCREEN_GAP,
        );
        let key = (p.x, p.y, p.w, p.h);
        if self.mini_placed != Some(key) {
            self.mini_placed = Some(key);
            win::place_topmost(self.mini_hwnd, &p);
        }
    }

    // -- painting ------------------------------------------------------------

    fn paint_bg(&mut self, frame: &mut Frame<'_>, rect: Rect) {
        frame.rect(rect, self.pal.page_bg);
        if let Some(bg) = self.bg.as_ref() {
            if bg.w > 0 && bg.h > 0 {
                let clip = frame.bounds();
                frame.pixels_scaled(rect, bg.w, bg.h, &bg.rgba, clip);
            }
        }
    }

    fn paint_head(&mut self, frame: &mut Frame<'_>, rect: Rect, k: f32) {
        let s = |v: f32| v * k;
        let clip = rect;
        let pal = self.pal;

        // PanDaPE-style header: status ring badge on the left, heading + status stack on the
        // right, vertically centred as one row (de-ai: 26/14 hierarchy, tag pill for [API]).
        let badge = s(dip::HEAD_BADGE);
        let gap = s(dip::HEAD_GAP);
        let text_x = rect.x + badge + gap;
        let text_w = (rect.w - badge - gap).max(0.0);

        let f_head = Font::ui(s(26.0));
        let f_sub = Font::ui(s(14.0));
        let f_tag = gfx::tab(s(11.0));
        let heading = gfx::fit_text(frame, f_head, &self.heading, text_w);
        let title_ink = gfx::ink_h(frame, f_head);
        let (tag, msg) = split_status_tag(&self.status);
        let has_sub = !self.status.is_empty() && self.status != self.heading;
        let gap_sub = s(dip::TITLE_SUB_GAP);
        let sub_ink = if has_sub { gfx::ink_h(frame, f_sub) } else { 0.0 };
        let block_h = title_ink + if has_sub { gap_sub + sub_ink } else { 0.0 };
        let row_h = badge.max(block_h);
        let block_top = rect.y + (row_h - block_h) * 0.5;
        let cy = rect.y + row_h * 0.5;

        frame.rounded(
            Rect::new(rect.x, cy - badge * 0.5, badge, badge),
            badge * 0.5,
            pal.chip_bg,
        );
        gfx::draw_progress_ring(
            frame,
            rect.x + badge * 0.5,
            cy,
            s(8.5),
            (2.0 * k).max(1.8),
            100.0,
            270.0,
            pal.bar_track,
            pal.primary,
            clip,
        );

        gfx::text_ink_top(frame, f_head, text_x, block_top, &heading, pal.title, clip);

        if has_sub {
            let sub_cy = block_top + title_ink + gap_sub + sub_ink * 0.5;
            let mut mx = text_x;
            if let Some(tag) = tag {
                let pad_x = s(dip::HEAD_TAG_PAD_X);
                let pill_w = gfx::measure(frame, f_tag, tag) + pad_x * 2.0;
                let pill_h = s(dip::HEAD_TAG_H);
                frame.rounded(
                    Rect::new(mx, sub_cy - pill_h * 0.5, pill_w, pill_h),
                    s(6.0),
                    pal.primary_soft,
                );
                gfx::text_ink_center(
                    frame,
                    f_tag,
                    sub_cy,
                    mx + pad_x,
                    tag,
                    pal.primary,
                    clip,
                );
                mx += pill_w + s(dip::HEAD_TAG_GAP);
            }
            let rem = (text_x + text_w - mx).max(0.0);
            let sub = gfx::fit_text(frame, f_sub, msg, rem);
            gfx::text_ink_center(frame, f_sub, sub_cy, mx, &sub, pal.detail, clip);
        }
    }

    fn paint_sys(&mut self, frame: &mut Frame<'_>, rect: Rect, k: f32) {
        let s = |v: f32| v * k;
        let pal = self.pal;
        let clip = rect;
        // The area rect is exactly the card (fixed token height, bottom-left anchored).
        let card = rect;
        gfx::surface(frame, card, s(dip::CARD_RADIUS), pal.card_bg, pal.border, clip);

        let pad = s(dip::CARD_PAD);
        let inner_x = card.x + pad;
        let inner_w = card.w - 2.0 * pad;
        let chip = s(dip::CHIP);
        let chip_gap = s(dip::CHIP_TEXT_GAP);
        let geo = gfx::SysBlockLayout {
            inner_x,
            text_x: inner_x + chip + chip_gap,
            text_w: inner_w - chip - chip_gap,
            chip,
        };
        let metrics = gfx::HwMetrics::new(frame, k);

        let cpu_pct_text = if self.cpu_valid {
            format!("{}%", self.cpu_percent.clamp(0, 100))
        } else {
            "--%".to_string()
        };
        let cpu_pct = if self.cpu_valid { self.cpu_percent } else { 0 };
        let block1 = card.y + pad;
        gfx::draw_hw_block(
            frame,
            k,
            &pal,
            &metrics,
            &geo,
            block1,
            &gfx::HwBlockText {
                icon_kind: 0,
                label: "处理器",
                value: self.cpu_name.as_str(),
                pct_text: cpu_pct_text.as_str(),
                pct_value: cpu_pct,
            },
            clip,
        );

        let block2 = block1 + s(dip::SYS_BLOCK_H + dip::MODULE_GAP);
        let ram_text = format!("已用 {:.2} / {:.2} GB", self.mem_used_gb, self.mem_total_gb);
        let ram_pct_text = format!("{}%", self.mem_percent.clamp(0, 100));
        gfx::draw_hw_block(
            frame,
            k,
            &pal,
            &metrics,
            &geo,
            block2,
            &gfx::HwBlockText {
                icon_kind: 1,
                label: "内存",
                value: ram_text.as_str(),
                pct_text: ram_pct_text.as_str(),
                pct_value: self.mem_percent,
            },
            clip,
        );
    }

    fn paint_about(&mut self, frame: &mut Frame<'_>, rect: Rect, k: f32) {
        let s = |v: f32| v * k;
        let pal = self.pal;
        let p = self.progress.clamp(0.0, 1.0);
        let (l, tp, w, h) = (rect.x, rect.y, rect.w, rect.h);
        let r = rect.x + rect.w;
        let collapsed_h = s(dip::ABOUT_COLLAPSED_H);
        let rad = lerp_f(collapsed_h * 0.5, s(dip::CARD_RADIUS), p);
        let active = self.hover_about || self.pinned;
        let bg = if active { pal.card_bg_hover } else { pal.card_bg };
        gfx::surface(frame, rect, rad, bg, pal.border, rect);

        let clip = rect;
        let stroke_w = gfx::icon_stroke(k);
        let pad_x = s(dip::ABOUT_PAD_X);
        let icon_d = s(dip::ABOUT_ICON);
        let head_cy = tp + collapsed_h * 0.5;
        let icon_cx = l + pad_x + icon_d * 0.5;
        gfx::draw_info_glyph(frame, icon_cx, head_cy, icon_d, stroke_w, pal.chip_fg, clip);

        let text_x = icon_cx + icon_d * 0.5 + s(dip::ICON_GAP);
        let chev_w = s(dip::ABOUT_CHEVRON);
        let chev_cx = r - pad_x - chev_w * 0.5;
        let avail = ((chev_cx - chev_w * 0.5 - s(dip::CHEV_GAP)) - text_x).max(0.0);
        let f_name = Font::ui(s(12.0));
        let f_ver = gfx::tab(s(12.0));
        let name = "PanDaSys-OSC";
        let ver: &str = self.osc_ver.as_str();
        let name_w = gfx::measure(frame, f_name, name);
        let ver_w = if ver.is_empty() {
            0.0
        } else {
            gfx::measure(frame, f_ver, ver)
        };
        self.about_name_w = name_w;
        self.about_ver_w = ver_w;
        self.about_measured = true;

        let gap_v = if ver.is_empty() {
            0.0
        } else {
            s(dip::ICON_GAP)
        };
        if !ver.is_empty() && name_w + gap_v + ver_w <= avail + 1.0 {
            gfx::text_ink_center(frame, f_name, head_cy, text_x, name, pal.title, clip);
            gfx::text_ink_center(
                frame,
                f_ver,
                head_cy,
                text_x + name_w + gap_v,
                ver,
                pal.detail,
                clip,
            );
        } else {
            let combined = if ver.is_empty() {
                name.to_string()
            } else {
                format!("{} {}", name, ver)
            };
            let fitted = gfx::fit_text(frame, f_name, &combined, avail);
            gfx::text_ink_center(frame, f_name, head_cy, text_x, &fitted, pal.title, clip);
        }

        gfx::draw_chevron(
            frame,
            chev_cx,
            head_cy,
            chev_w,
            p * 180.0,
            stroke_w,
            pal.detail,
            clip,
        );

        let alpha = ((p - 0.30) / 0.70).clamp(0.0, 1.0);
        if alpha > 0.01 {
            let rise = (1.0 - alpha) * s(4.0);
            let body_top = tp + s(dip::ABOUT_HEAD_H) + s(dip::ABOUT_BODY_GAP) + rise;
            let row_h = s(dip::ABOUT_ROW_H);
            let row_gap = s(dip::ABOUT_ROW_GAP);
            let key_w = s(dip::ABOUT_KEY_W);
            let body_pad = s(dip::ABOUT_PAD_X);
            let f_key = Font::ui(s(11.0));
            let f_val = gfx::tab(s(12.0));
            let key_col = gfx::with_alpha(pal.detail, alpha);
            let val_col = gfx::with_alpha(pal.title, alpha);
            for (i, (key, value)) in self.about_rows.iter().enumerate() {
                let ry = body_top + i as f32 * (row_h + row_gap);
                if ry + row_h > tp + h - s(dip::ABOUT_BOTTOM_PAD) + row_gap {
                    break;
                }
                let cy = ry + row_h * 0.5;
                gfx::text_ink_center(frame, f_key, cy, l + body_pad, key, key_col, clip);
                let vx = l + body_pad + key_w + s(dip::ABOUT_KEY_GAP);
                let vw = (w - body_pad - (vx - l)).max(0.0);
                let fitted = gfx::fit_text(frame, f_val, value, vw);
                gfx::text_ink_center(frame, f_val, cy, vx, &fitted, val_col, clip);
            }
        }
    }

    fn paint_mini(&mut self, frame: &mut Frame<'_>, rect: Rect, k: f32) {
        let s = |v: f32| v * k;
        let pal = self.pal;
        let hover = self.mini_hover.current.clamp(0.0, 1.0);
        let (ox, oy, w, h) = (rect.x, rect.y, rect.w, rect.h);
        let inset = s(2.0);
        let card = Rect::new(
            ox + inset,
            oy + inset,
            w - 2.0 * inset,
            h - inset - s(3.0),
        );
        frame.shadow(
            card,
            s(14.0),
            s(6.0),
            s(2.0),
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: lerp_f(0.085, 0.12, hover),
            },
            None,
        );
        let bg = gfx::mix(pal.card_bg, pal.card_bg_hover, hover);
        gfx::surface(frame, card, s(dip::MINI_RADIUS), bg, pal.border, rect);

        let clip = rect;
        let f_title = Font::ui(s(13.0));
        let f_sub = Font::ui(s(12.0));
        let title_ink = gfx::ink_h(frame, f_title);
        let sub_ink = gfx::ink_h(frame, f_sub);
        let line_gap = s(4.0);
        let content_top = card.y + (card.h - (title_ink + line_gap + sub_ink)) * 0.5;
        let title_cy = content_top + title_ink * 0.5;
        let pad = s(dip::CARD_PAD);
        let left_pad = card.x + pad;
        let dot = s(8.0);
        let halo = s(14.0);
        frame.rounded(
            Rect::new(left_pad, title_cy - halo * 0.5, halo, halo),
            halo * 0.5,
            pal.primary_soft,
        );
        frame.rounded(
            Rect::new(
                left_pad + (halo - dot) * 0.5,
                title_cy - dot * 0.5,
                dot,
                dot,
            ),
            dot * 0.5,
            pal.primary,
        );
        let text_x = left_pad + halo + s(dip::CHEV_GAP);
        let text_w = (card.x + card.w - pad - text_x).max(0.0);
        let title = "部署进行中 · 点击恢复背景";
        gfx::text_ink_center(frame, f_title, title_cy, text_x, title, pal.title, clip);
        let sub_cy = content_top + title_ink + line_gap + sub_ink * 0.5;
        let sub = gfx::fit_text(frame, f_sub, &self.status, text_w);
        gfx::text_ink_center(frame, f_sub, sub_cy, text_x, &sub, pal.detail, clip);
    }
}

impl cpui::App for WallApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.0, 0.05);
        self.last_frame = now;
        self.poll(now);
        if ui.window() == mini_window() {
            self.ui_mini(ui, now, dt);
        } else {
            self.ui_main(ui, dt);
        }
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        let waker = app.waker();
        if let Ok(mut guard) = self.shared.waker.lock() {
            *guard = Some(waker);
        }
        if self.exit_requested {
            self.finish_exit();
            app.quit();
            return;
        }
        if !self.thread_started {
            self.thread_started = true;
            if !self.cfg.no_taskbar_hide && self.wall_visible {
                win::set_taskbar_visible(false);
            }
            if self.cfg.start_cmd == 2 {
                self.apply_visibility(app, false);
            }
        }
        let cmd = self.shared.cmd.swap(0, Ordering::SeqCst);
        if cmd != 0 {
            self.handle_cmd(cmd);
        }
        if let Some(show) = self.pending_show.take() {
            self.apply_visibility(app, show);
        }
        if !app.windows().contains(&Window::MAIN)
            && !app.windows().contains(&mini_window())
        {
            self.finish_exit();
            app.quit();
        }
    }

    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
        let k = self.cfg.ui_scale;
        match tag {
            TAG_BG => self.paint_bg(frame, rect),
            TAG_HEAD => self.paint_head(frame, rect, k),
            TAG_SYS => self.paint_sys(frame, rect, k),
            TAG_ABOUT => self.paint_about(frame, rect, k),
            TAG_BTN_MIN => gfx::draw_window_button(
                frame,
                rect,
                k,
                self.min_hover.current,
                self.min_press.current,
                gfx::ButtonKind::Minimize,
                &self.pal,
                rect,
            ),
            TAG_BTN_CLOSE => gfx::draw_window_button(
                frame,
                rect,
                k,
                self.close_hover.current,
                self.close_press.current,
                gfx::ButtonKind::Close,
                &self.pal,
                rect,
            ),
            TAG_MINI => self.paint_mini(frame, rect, k),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Static system info
// ---------------------------------------------------------------------------

/// Windows product family name derived from the kernel version, matching the
/// release-health table (10.0.22000+ is Windows 11 even though ProductName still says 10).
fn windows_base_name(major: u32, minor: u32, build: u32, product: &str) -> String {
    if product.starts_with("Windows Server") {
        return product.to_string();
    }
    let by_build = if build >= 22000 {
        Some("Windows 11")
    } else if major == 10 {
        Some("Windows 10")
    } else if major == 6 && minor == 3 {
        Some("Windows 8.1")
    } else if major == 6 && minor == 2 {
        Some("Windows 8")
    } else if major == 6 && minor == 1 {
        Some("Windows 7")
    } else if major == 6 && minor == 0 {
        Some("Windows Vista")
    } else if major == 5 && minor >= 1 {
        Some("Windows XP")
    } else {
        None
    };
    match by_build {
        Some(name) => name.to_string(),
        None if product.is_empty() => "Windows".to_string(),
        None => product.to_string(),
    }
}

/// LTSB releases were 1507 (10240) / 1607 (14393); the same EditionID (`EnterpriseS`)
/// was reused for LTSC from 1809 (17763) onward, so build number plus the product
/// name decide which label applies.
fn is_ltsb(build: u32, product: &str) -> bool {
    build < 17763 || product.to_ascii_lowercase().contains("ltsb")
}

/// Localised edition name from `HKLM\...\CurrentVersion\EditionID`.
/// Win10/11 table follows learn.microsoft.com/windows/release-health/supported-versions-windows-client;
/// Win7 editions use the classic Starter / Home / Professional / Enterprise / Ultimate names.
fn windows_edition_name(
    major: u32,
    minor: u32,
    build: u32,
    edition_id: &str,
    product: &str,
) -> Option<&'static str> {
    let id = edition_id.trim();
    if id.is_empty() {
        return None;
    }
    if major == 10 || build >= 22000 {
        return match id {
            "CoreCountrySpecific" => Some("家庭中文版"),
            "Core" => Some("家庭版"),
            "CoreSingleLanguage" => Some("家庭单语言版"),
            "Professional" => Some("专业版"),
            "ProfessionalWorkstation" => Some("专业工作站版"),
            "Education" => Some("教育版"),
            "Enterprise" => Some("企业版"),
            "IoTEnterprise" => Some("IoT企业版"),
            "EnterpriseG" => Some("企业版G"),
            "EnterpriseS" | "EnterpriseSN" => Some(if is_ltsb(build, product) {
                "企业版 LTSB"
            } else {
                "企业版 LTSC"
            }),
            "IoTEnterpriseS" | "IoTEnterpriseSN" => Some(if is_ltsb(build, product) {
                "IoT企业版 LTSB"
            } else {
                "IoT企业版 LTSC"
            }),
            _ => None,
        };
    }
    if major == 6 && minor == 1 {
        return match id {
            "Starter" => Some("初级版"),
            "HomeBasic" => Some("家庭普通版"),
            "HomePremium" => Some("家庭高级版"),
            "Professional" => Some("专业版"),
            "Enterprise" => Some("企业版"),
            "Ultimate" => Some("旗舰版"),
            _ => None,
        };
    }
    if major == 6 && (minor == 2 || minor == 3) {
        return match id {
            "CoreCountrySpecific" => Some("家庭中文版"),
            "Core" => Some("家庭版"),
            "CoreSingleLanguage" => Some("家庭单语言版"),
            "Professional" => Some("专业版"),
            "Enterprise" => Some("企业版"),
            "Education" => Some("教育版"),
            _ => None,
        };
    }
    None
}

/// Builds the "系统版本" line, e.g. `Windows 11 专业版 25H2` or `Windows 7 旗舰版 Service Pack 1`.
fn compose_os_version(
    major: u32,
    minor: u32,
    build: u32,
    product: &str,
    edition_id: &str,
    display: &str,
) -> String {
    let base = windows_base_name(major, minor, build, product);
    let mut out = match windows_edition_name(major, minor, build, edition_id, product) {
        Some(edition) if !base.starts_with("Windows Server") => format!("{} {}", base, edition),
        _ => {
            // Unknown EditionID: keep the registry ProductName, still fixing the Win11 label.
            if build >= 22000 && product.starts_with("Windows 10") {
                format!("Windows 11{}", &product[10..])
            } else if product.is_empty() {
                base
            } else {
                product.to_string()
            }
        }
    };
    if !display.is_empty() {
        out.push(' ');
        out.push_str(display);
    }
    out
}

fn collect_static_info() -> (String, String, String) {
    let wow = if win::is_64bit_os() { win::KEY_WOW64_64KEY } else { 0 };
    let mut cpu = win::read_reg_string(
        win::hk_local_machine(),
        "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
        "ProcessorNameString",
        wow,
    )
    .unwrap_or_default();
    if cpu.is_empty() {
        cpu = win::env_var("PROCESSOR_IDENTIFIER").unwrap_or_default();
    }
    let cpu = collapse_spaces(&cpu);
    let cpu = if cpu.is_empty() { "CPU".to_string() } else { cpu };

    let (major, minor, build) = win::os_version();
    let cv = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let product = win::read_reg_string(win::hk_local_machine(), cv, "ProductName", wow)
        .unwrap_or_default();
    let edition_id = win::read_reg_string(win::hk_local_machine(), cv, "EditionID", wow)
        .unwrap_or_default();
    let mut disp = win::read_reg_string(win::hk_local_machine(), cv, "DisplayVersion", wow)
        .unwrap_or_default();
    if disp.is_empty() {
        disp = win::read_reg_string(win::hk_local_machine(), cv, "ReleaseId", wow)
            .unwrap_or_default();
    }
    if disp.is_empty() {
        disp = win::read_reg_string(win::hk_local_machine(), cv, "CSDVersion", wow)
            .unwrap_or_default();
    }
    let ubr = win::read_reg_dword(win::hk_local_machine(), cv, "UBR", wow);
    let ver_num = if ubr > 0 {
        format!("{}.{}.{}.{}", major, minor, build, ubr)
    } else {
        format!("{}.{}.{}", major, minor, build)
    };
    let arch = if cfg!(target_arch = "x86_64") { "x64" } else { "x86" };
    let build_full = format!("{} {}", ver_num, arch);
    let product_short = compose_os_version(major, minor, build, &product, &edition_id, &disp);
    (cpu, product_short, build_full)
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let cfg = Config::from_args();
    win::ensure_dpi_aware();

    let (mutex, already) = win::create_mutex(MUTEX_NAME);
    if already {
        let name = if cfg.start_cmd == 2 {
            EVENT_HIDE
        } else if cfg.start_cmd == 3 {
            EVENT_EXIT
        } else {
            EVENT_SHOW
        };
        let ev = win::create_event(name);
        win::signal_event(ev);
        win::close_handle(ev);
        return;
    }
    if cfg.start_cmd == 3 {
        return;
    }
    if let Some(v) = read_first_line(&cfg.wallname_path) {
        if v.eq_ignore_ascii_case("exit") {
            let _ = fs::remove_file(&cfg.wallname_path);
            win::set_taskbar_visible(true);
            return;
        }
    }

    let events = [
        win::create_event(EVENT_SHOW),
        win::create_event(EVENT_HIDE),
        win::create_event(EVENT_EXIT),
    ];
    let shared = Arc::new(SharedCmd::new());
    {
        let s = shared.clone();
        let handles = [
            events[0] as isize,
            events[1] as isize,
            events[2] as isize,
        ];
        std::thread::spawn(move || loop {
            let cmd = win::wait_commands(handles);
            if cmd == 0 {
                break;
            }
            s.push(cmd as u8);
        });
    }

    let app = WallApp::new(cfg, shared, mutex);
    let visible = app.cfg.start_cmd != 2;
    let options = app.options_main(visible);
    let _ = cpui::run(options, app);
    win::set_taskbar_visible(true);
}
