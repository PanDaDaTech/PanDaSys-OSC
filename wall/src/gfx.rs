//! Palette and Frame drawing primitives for the Wall UI (all coordinates in logical px).
//! Colours follow the PanDa design tokens: strictly achromatic neutrals, one accent hue 295
//! used only on progress fills and the mini-toast status dot.

use cpui::{Color, Font, Frame, Rect, StrokeStyle};

// ---------------------------------------------------------------------------
// Colour
// ---------------------------------------------------------------------------

fn encode_channel(v: f64) -> f32 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    ((s * 255.0 + 0.5).floor() / 255.0).clamp(0.0, 1.0) as f32
}

pub fn oklch_alpha(l: f32, c: f32, hue_deg: f32, a: f32) -> Color {
    let rad = (hue_deg as f64) * std::f64::consts::PI / 180.0;
    let ca = (c as f64) * rad.cos();
    let cb = (c as f64) * rad.sin();
    let lp = l as f64 + 0.3963377774 * ca + 0.2158037573 * cb;
    let mp = l as f64 - 0.1055613458 * ca - 0.0638541728 * cb;
    let sp = l as f64 - 0.0894841775 * ca - 1.2914855480 * cb;
    let (ll, mm, ss) = (lp * lp * lp, mp * mp * mp, sp * sp * sp);
    let r = 4.0767416621 * ll - 3.3077115913 * mm + 0.2309699292 * ss;
    let g = -1.2684380046 * ll + 2.6097574011 * mm - 0.3413193965 * ss;
    let b = -0.0041960863 * ll - 0.7034186147 * mm + 1.7076147010 * ss;
    Color {
        r: encode_channel(r),
        g: encode_channel(g),
        b: encode_channel(b),
        a: a.clamp(0.0, 1.0),
    }
}

pub fn oklch(l: f32, c: f32, hue_deg: f32) -> Color {
    oklch_alpha(l, c, hue_deg, 1.0)
}

pub fn with_alpha(color: Color, factor: f32) -> Color {
    Color {
        a: color.a * factor.clamp(0.0, 1.0),
        ..color
    }
}

pub fn rgb8(color: Color) -> (u8, u8, u8) {
    (
        (color.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (color.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (color.b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub primary: Color,
    pub primary_soft: Color,
    pub chip_bg: Color,
    pub chip_fg: Color,
    pub title: Color,
    pub detail: Color,
    pub page_bg: Color,
    pub card_bg: Color,
    pub card_bg_hover: Color,
    pub border: Color,
    pub border_hover: Color,
    pub bar_track: Color,
    pub mica_overlay: Color,
    pub danger: Color,
    pub danger_pressed: Color,
    pub on_accent: Color,
}

pub const ACCENT_HUE: f32 = 295.0;
pub const BLUR_SIGMA: f32 = 42.0;

pub fn palette() -> Palette {
    let hue = ACCENT_HUE;
    let white = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    Palette {
        primary: oklch(0.56, 0.12, hue),
        primary_soft: oklch_alpha(0.56, 0.12, hue, 44.0 / 255.0),
        chip_bg: oklch(0.955, 0.0, hue),
        chip_fg: oklch(0.38, 0.0, hue),
        title: oklch(0.22, 0.0, hue),
        detail: oklch(0.50, 0.0, hue),
        page_bg: oklch(0.96, 0.0, hue),
        card_bg: Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 242.0 / 255.0,
        },
        card_bg_hover: white,
        border: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 16.0 / 255.0,
        },
        border_hover: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 30.0 / 255.0,
        },
        bar_track: oklch(0.92, 0.0, hue),
        mica_overlay: Color {
            r: 250.0 / 255.0,
            g: 250.0 / 255.0,
            b: 250.0 / 255.0,
            a: 190.0 / 255.0,
        },
        danger: Color {
            r: 196.0 / 255.0,
            g: 43.0 / 255.0,
            b: 28.0 / 255.0,
            a: 1.0,
        },
        danger_pressed: Color {
            r: 170.0 / 255.0,
            g: 34.0 / 255.0,
            b: 22.0 / 255.0,
            a: 1.0,
        },
        on_accent: white,
    }
}

// ---------------------------------------------------------------------------
// Text helpers (ink-centred like the old Wall; CPUI draws from the baseline)
// ---------------------------------------------------------------------------

pub fn tab(size: f32) -> Font {
    Font::ui(size).tabular_nums()
}

/// Ink extent above and below the baseline for a line set in `font`, sampled from '国', 'H', 'g'.
pub fn ink_ab(frame: &mut Frame, font: Font) -> (f32, f32) {
    let mut above = 0.0f32;
    let mut below = 0.0f32;
    for ch in ['国', 'H', 'g'] {
        if let Some((up, down)) = frame.ink(font, ch) {
            above = above.max(up);
            below = below.max(down);
        }
    }
    if above <= 0.0 && below <= 0.0 {
        above = font.size * 0.86;
        below = font.size * 0.10;
    }
    (above, below)
}

pub fn ink_h(frame: &mut Frame, font: Font) -> f32 {
    let (a, b) = ink_ab(frame, font);
    a + b
}

pub fn measure(frame: &mut Frame, font: Font, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    frame.measure(font, text)
}

/// Draws `text` with its ink top at `ink_top`.
pub fn text_ink_top(
    frame: &mut Frame,
    font: Font,
    x: f32,
    ink_top: f32,
    text: &str,
    color: Color,
    clip: Rect,
) -> f32 {
    if text.is_empty() {
        return x;
    }
    let (above, _) = ink_ab(frame, font);
    frame.text(font, (x, ink_top + above), text, color, clip)
}

/// Draws `text` with its visual ink centre on `cy`.
pub fn text_ink_center(
    frame: &mut Frame,
    font: Font,
    cy: f32,
    x: f32,
    text: &str,
    color: Color,
    clip: Rect,
) -> f32 {
    if text.is_empty() {
        return x;
    }
    let (above, below) = ink_ab(frame, font);
    frame.text(font, (x, cy + (above - below) * 0.5), text, color, clip)
}

pub fn fit_text(frame: &mut Frame, font: Font, text: &str, max_w: f32) -> String {
    if text.is_empty() || max_w <= 0.0 {
        return String::new();
    }
    if frame.measure(font, text) <= max_w {
        return text.to_string();
    }
    let ell = "…";
    if frame.measure(font, ell) > max_w {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let (mut lo, mut hi) = (0usize, chars.len() - 1);
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut cand: String = chars[..mid].iter().collect();
        cand.push_str(ell);
        if frame.measure(font, &cand) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push_str(ell);
    out
}

// ---------------------------------------------------------------------------
// Simple vector primitives
// ---------------------------------------------------------------------------

/// Round-capped line segment drawn as a convex quad plus two end dots.
pub fn line_seg(frame: &mut Frame, a: (f32, f32), b: (f32, f32), width: f32, color: Color, clip: Rect) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.0001 {
        return;
    }
    let nx = -dy / len * width * 0.5;
    let ny = dx / len * width * 0.5;
    let pts = [
        (a.0 + nx, a.1 + ny),
        (b.0 + nx, b.1 + ny),
        (b.0 - nx, b.1 - ny),
        (a.0 - nx, a.1 - ny),
    ];
    frame.polygon(&pts, color, clip);
    let r = width * 0.5;
    frame.rounded(Rect::new(a.0 - r, a.1 - r, width, width), r, color);
    frame.rounded(Rect::new(b.0 - r, b.1 - r, width, width), r, color);
}

fn stroke(width: f32) -> StrokeStyle<'static> {
    StrokeStyle::new(width)
}

pub fn draw_cpu_glyph(frame: &mut Frame, x: f32, y: f32, sz: f32, col: Color, clip: Rect) {
    let u = sz / 24.0;
    let w = (sz * 0.072).max(1.5);
    let outer = Rect::new(x + 5.0 * u, y + 5.0 * u, 14.0 * u, 14.0 * u);
    frame.stroke_rounded(outer, 2.0 * u, stroke(w), col, clip);
    let inner = Rect::new(x + 9.5 * u, y + 9.5 * u, 5.0 * u, 5.0 * u);
    frame.stroke_rounded(inner, 0.0, stroke((sz * 0.06).max(1.3)), col, clip);
    for i in 0..3 {
        let t = x + (8.0 + i as f32 * 4.0) * u;
        line_seg(frame, (t, y + 2.0 * u), (t, y + 5.0 * u), w, col, clip);
        line_seg(frame, (t, y + 19.0 * u), (t, y + 22.0 * u), w, col, clip);
        let v = y + (8.0 + i as f32 * 4.0) * u;
        line_seg(frame, (x + 2.0 * u, v), (x + 5.0 * u, v), w, col, clip);
        line_seg(frame, (x + 19.0 * u, v), (x + 22.0 * u, v), w, col, clip);
    }
}

pub fn draw_ram_glyph(frame: &mut Frame, x: f32, y: f32, sz: f32, col: Color, clip: Rect) {
    let u = sz / 24.0;
    let w = (sz * 0.072).max(1.5);
    let outer = Rect::new(x + 2.0 * u, y + 7.0 * u, 20.0 * u, 10.0 * u);
    frame.stroke_rounded(outer, 1.5 * u, stroke(w), col, clip);
    let sw = (sz * 0.055).max(1.2);
    line_seg(frame, (x + 8.5 * u, y + 12.0 * u), (x + 8.5 * u, y + 17.0 * u), sw, col, clip);
    line_seg(frame, (x + 14.5 * u, y + 12.0 * u), (x + 14.5 * u, y + 17.0 * u), sw, col, clip);
    for i in 0..5 {
        let t = x + (4.0 + i as f32 * 4.0) * u;
        line_seg(frame, (t, y + 17.0 * u), (t, y + 19.0 * u), sw, col, clip);
    }
}

pub fn draw_info_glyph(frame: &mut Frame, cx: f32, cy: f32, d: f32, col: Color, clip: Rect) {
    let ring = Rect::new(cx - d * 0.5, cy - d * 0.5, d, d);
    frame.stroke_rounded(ring, d * 0.5, stroke((d * 0.09).max(1.4)), col, clip);
    let w = (d * 0.11).max(1.6);
    line_seg(frame, (cx, cy - d * 0.08), (cx, cy + d * 0.28), w, col, clip);
    let dr = (d * 0.075).max(1.2);
    frame.rounded(Rect::new(cx - dr, cy - d * 0.30 - dr, dr * 2.0, dr * 2.0), dr, col);
}

pub fn draw_chevron(frame: &mut Frame, cx: f32, cy: f32, sz: f32, angle_deg: f32, width: f32, col: Color, clip: Rect) {
    let h = sz * 0.24;
    let w = sz * 0.36;
    let a = angle_deg.to_radians();
    let (s, c) = (a.sin(), a.cos());
    let rot = |px: f32, py: f32| (cx + px * c - py * s, cy + px * s + py * c);
    let p0 = rot(-w, -h);
    let p1 = rot(0.0, h);
    let p2 = rot(w, -h);
    line_seg(frame, p0, p1, width, col, clip);
    line_seg(frame, p1, p2, width, col, clip);
}

pub fn draw_progress(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, percent: i32, pal: &Palette, clip: Rect) {
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let r = h * 0.5;
    frame.rounded(Rect::new(x, y, w, h), r, pal.bar_track);
    if percent <= 0 {
        return;
    }
    let mut fw = w * (percent.clamp(0, 100) as f32 / 100.0);
    if fw < h {
        fw = h;
    }
    if fw > w {
        fw = w;
    }
    frame.rounded(Rect::new(x, y, fw, h), r, pal.primary);
    let _ = clip;
}

pub fn draw_hw_block(
    frame: &mut Frame,
    k: f32,
    pal: &Palette,
    inner_x: f32,
    text_x: f32,
    text_w: f32,
    block_y: f32,
    icon_kind: u8,
    label: &str,
    value: &str,
    pct_text: &str,
    pct_value: i32,
    clip: Rect,
) {
    let s = |v: f32| v * k;
    let f_label = Font::ui(s(13.0));
    let f_value = tab(s(15.0));
    let f_pct = tab(s(14.0));
    let label_ink = ink_h(frame, f_label);
    let value_ink = ink_h(frame, f_value);
    let label_cy = block_y + label_ink * 0.5;
    let val_top = block_y + label_ink + s(8.0);
    let val_cy = val_top + value_ink * 0.5;
    let group_bottom = val_top + value_ink;

    let chip = s(40.0);
    let chip_y = (block_y + group_bottom - chip) * 0.5;
    frame.rounded(Rect::new(inner_x, chip_y, chip, chip), s(10.0), pal.chip_bg);
    let icon_sz = chip * 22.0 / 36.0;
    let gx = inner_x + (chip - icon_sz) * 0.5;
    let gy = chip_y + (chip - icon_sz) * 0.5;
    if icon_kind == 0 {
        draw_cpu_glyph(frame, gx, gy, icon_sz, pal.chip_fg, clip);
    } else {
        draw_ram_glyph(frame, gx, gy, icon_sz, pal.chip_fg, clip);
    }

    text_ink_center(frame, f_label, label_cy, text_x, label, pal.detail, clip);
    let pw = measure(frame, f_pct, pct_text);
    text_ink_center(frame, f_pct, label_cy, text_x + text_w - pw, pct_text, pal.title, clip);

    let fitted = fit_text(frame, f_value, value, text_w);
    text_ink_center(frame, f_value, val_cy, text_x, &fitted, pal.title, clip);

    let bar_y = group_bottom + s(8.0);
    draw_progress(frame, text_x, bar_y, text_w, s(6.0), pct_value, pal, clip);
}

pub fn draw_window_button(
    frame: &mut Frame,
    rect: Rect,
    k: f32,
    hover: bool,
    pressed: bool,
    close_style: bool,
    pal: &Palette,
    clip: Rect,
) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let clear = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    let mut bg = clear;
    let mut icon = pal.detail;
    if close_style {
        if pressed {
            bg = pal.danger_pressed;
            icon = pal.on_accent;
        } else if hover {
            bg = pal.danger;
            icon = pal.on_accent;
        }
    } else if pressed {
        bg = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 30.0 / 255.0,
        };
        icon = pal.title;
    } else if hover {
        bg = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 18.0 / 255.0,
        };
        icon = pal.title;
    }
    if bg.a > 0.0 {
        frame.rounded(rect, 10.0 * k, bg);
    }
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let d = w * 0.14;
    let width = (1.6 * k).max(1.5);
    if close_style {
        line_seg(frame, (cx - d, cy - d), (cx + d, cy + d), width, icon, clip);
        line_seg(frame, (cx + d, cy - d), (cx - d, cy + d), width, icon, clip);
    } else {
        line_seg(frame, (cx - d, cy), (cx + d, cy), width, icon, clip);
    }
}
