//! Wallpaper discovery cache: decode (JPEG / PNG / BMP), scale to cover the window, run the
//! same 3-pass box blur (sigma 42 DIP) as the old C++ wall, then blend one uniform light
//! scrim. Produces a plain non-premultiplied RGBA buffer that `Frame::pixels_scaled` paints.

use cpui::Bitmap;
use std::fs;
use std::path::Path;

#[derive(Clone, PartialEq)]
pub struct BgKey {
    pub w: u32,
    pub h: u32,
    pub path: String,
    pub clear: bool,
}

pub struct BgTheme {
    pub page_rgb: (u8, u8, u8),
    pub overlay_rgb: (u8, u8, u8),
    pub overlay_alpha: u8,
    pub sigma: f32,
}

pub struct Background {
    pub key: BgKey,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

fn radius_for_sigma(sigma: f32) -> i32 {
    let r = ((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) * 0.5;
    (r.round() as i32).max(2)
}

pub fn build_background(key: BgKey, theme: &BgTheme) -> Background {
    let (w, h) = (key.w.max(1), key.h.max(1));
    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    let page = theme.page_rgb;
    for px in rgba.chunks_exact_mut(4) {
        px[0] = page.0;
        px[1] = page.1;
        px[2] = page.2;
        px[3] = 255;
    }

    let mut has_image = false;
    if !key.path.is_empty() {
        if let Some((iw, ih, src)) = load_rgba(&key.path) {
            if iw > 0 && ih > 0 {
                scale_cover(&src, iw, ih, &mut rgba, w, h);
                has_image = true;
            }
        }
    }

    if has_image && !key.clear {
        box_blur_rgb(&mut rgba, w as usize, h as usize, radius_for_sigma(theme.sigma), 3);
    }
    blend_scrim(&mut rgba, theme.overlay_rgb, theme.overlay_alpha);

    Background {
        key,
        w,
        h,
        rgba,
    }
}

fn blend_scrim(rgba: &mut [u8], rgb: (u8, u8, u8), alpha: u8) {
    let a = alpha as u32;
    let ia = 255 - a;
    let (sr, sg, sb) = (rgb.0 as u32, rgb.1 as u32, rgb.2 as u32);
    for px in rgba.chunks_exact_mut(4) {
        px[0] = ((px[0] as u32 * ia + sr * a + 127) / 255) as u8;
        px[1] = ((px[1] as u32 * ia + sg * a + 127) / 255) as u8;
        px[2] = ((px[2] as u32 * ia + sb * a + 127) / 255) as u8;
        px[3] = 255;
    }
}

/// Bilinear centre-crop cover: keeps aspect ratio, fills the whole target.
fn scale_cover(src: &[u8], sw: u32, sh: u32, dst: &mut [u8], dw: u32, dh: u32) {
    let (swf, shf, dwf, dhf) = (sw as f64, sh as f64, dw as f64, dh as f64);
    let scale = (dwf / swf).max(dhf / shf);
    let src_w = dwf / scale;
    let src_h = dhf / scale;
    let off_x = (swf - src_w) * 0.5;
    let off_y = (shf - src_h) * 0.5;
    let max_x = sw as i64 - 1;
    let max_y = sh as i64 - 1;

    for y in 0..dh as usize {
        let v = off_y + ((y as f64 + 0.5) / dhf) * src_h - 0.5;
        let vf = v.floor();
        let y0 = (vf as i64).clamp(0, max_y);
        let y1 = (y0 + 1).min(max_y);
        let fy = (v - vf).clamp(0.0, 1.0);
        for x in 0..dw as usize {
            let u = off_x + ((x as f64 + 0.5) / dwf) * src_w - 0.5;
            let uf = u.floor();
            let x0 = (uf as i64).clamp(0, max_x);
            let x1 = (x0 + 1).min(max_x);
            let fx = (u - uf).clamp(0.0, 1.0);
            let p00 = ((y0 * sw as i64 + x0) * 4) as usize;
            let p10 = ((y0 * sw as i64 + x1) * 4) as usize;
            let p01 = ((y1 * sw as i64 + x0) * 4) as usize;
            let p11 = ((y1 * sw as i64 + x1) * 4) as usize;
            let o = (y * dw as usize + x) * 4;
            for c in 0..3 {
                let top = src[p00 + c] as f64 * (1.0 - fx) + src[p10 + c] as f64 * fx;
                let bot = src[p01 + c] as f64 * (1.0 - fx) + src[p11 + c] as f64 * fx;
                let val = top * (1.0 - fy) + bot * fy;
                dst[o + c] = val.round().clamp(0.0, 255.0) as u8;
            }
            dst[o + 3] = 255;
        }
    }
}

fn box_blur_pass_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: i32) {
    let win = (2 * r + 1) as u64;
    let recip = (1u64 << 24) / win;
    let r = r as i64;
    for y in 0..h {
        let row = y * w * 4;
        let mut sb: u32 = 0;
        let mut sg: u32 = 0;
        let mut sr: u32 = 0;
        for k in -r..=r {
            let cx = if k < 0 {
                0
            } else if k as usize >= w {
                w - 1
            } else {
                k as usize
            };
            let p = row + cx * 4;
            sb += src[p] as u32;
            sg += src[p + 1] as u32;
            sr += src[p + 2] as u32;
        }
        for x in 0..w {
            let o = row + x * 4;
            dst[o] = (((sb as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 1] = (((sg as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 2] = (((sr as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 3] = 255;
            let out_x = (x as i64 - r).max(0) as usize;
            let in_x = ((x as i64 + r + 1).min(w as i64 - 1)) as usize;
            let po = row + out_x * 4;
            let pi = row + in_x * 4;
            sb = sb - src[po] as u32 + src[pi] as u32;
            sg = sg - src[po + 1] as u32 + src[pi + 1] as u32;
            sr = sr - src[po + 2] as u32 + src[pi + 2] as u32;
        }
    }
}

fn box_blur_pass_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: i32) {
    let win = (2 * r + 1) as u64;
    let recip = (1u64 << 24) / win;
    let r = r as i64;
    for x in 0..w {
        let mut sb: u32 = 0;
        let mut sg: u32 = 0;
        let mut sr: u32 = 0;
        for k in -r..=r {
            let cy = if k < 0 {
                0
            } else if k as usize >= h {
                h - 1
            } else {
                k as usize
            };
            let p = (cy * w + x) * 4;
            sb += src[p] as u32;
            sg += src[p + 1] as u32;
            sr += src[p + 2] as u32;
        }
        for y in 0..h {
            let o = (y * w + x) * 4;
            dst[o] = (((sb as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 1] = (((sg as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 2] = (((sr as u64 * recip + (1u64 << 23)) >> 24) as u32).min(255) as u8;
            dst[o + 3] = 255;
            let out_y = (y as i64 - r).max(0) as usize;
            let in_y = ((y as i64 + r + 1).min(h as i64 - 1)) as usize;
            let po = (out_y * w + x) * 4;
            let pi = (in_y * w + x) * 4;
            sb = sb - src[po] as u32 + src[pi] as u32;
            sg = sg - src[po + 1] as u32 + src[pi + 1] as u32;
            sr = sr - src[po + 2] as u32 + src[pi + 2] as u32;
        }
    }
}

fn box_blur_rgb(rgba: &mut [u8], w: usize, h: usize, r: i32, passes: usize) {
    if w <= 1 || h <= 1 {
        return;
    }
    let len = rgba.len();
    let mut a = vec![0u8; len];
    a.copy_from_slice(rgba);
    let mut b = vec![0u8; len];
    for _ in 0..passes {
        box_blur_pass_h(&a, &mut b, w, h, r);
        box_blur_pass_v(&b, &mut a, w, h, r);
    }
    rgba.copy_from_slice(&a);
}

// ---------------------------------------------------------------------------
// Decoders
// ---------------------------------------------------------------------------

fn load_rgba(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let data = fs::read(path).ok()?;
    if data.is_empty() || data.len() > 64 * 1024 * 1024 {
        return None;
    }
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => bitmap_rgba(Bitmap::from_jpeg(&data).ok()?),
        "png" => bitmap_rgba(Bitmap::from_png(&data).ok()?),
        "bmp" => decode_bmp(&data),
        _ => {
            if data.starts_with(&[0xFF, 0xD8]) {
                bitmap_rgba(Bitmap::from_jpeg(&data).ok()?)
            } else if data.starts_with(b"\x89PNG") {
                bitmap_rgba(Bitmap::from_png(&data).ok()?)
            } else if data.starts_with(b"BM") {
                decode_bmp(&data)
            } else {
                None
            }
        }
    }
}

fn bitmap_rgba(bm: Bitmap) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = bm.size();
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h, bm.rgba().to_vec()))
}

fn le_u16(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]))
}

fn le_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *data.get(at)?,
        *data.get(at + 1)?,
        *data.get(at + 2)?,
        *data.get(at + 3)?,
    ]))
}

/// Minimal uncompressed BMP reader (8 / 24 / 32 bpp): covers Windows XP's Bliss.bmp.
fn decode_bmp(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if data.len() < 54 || !data.starts_with(b"BM") {
        return None;
    }
    let pixel_off = le_u32(data, 10)? as usize;
    let dib_size = le_u32(data, 14)?;
    if dib_size < 40 {
        return None;
    }
    let w = le_u32(data, 18)? as i32;
    let h_raw = le_u32(data, 22)? as i32;
    let bpp = le_u16(data, 28)? as u32;
    let comp = le_u32(data, 30)?;
    if w <= 0 || h_raw == 0 || comp != 0 || !(bpp == 24 || bpp == 32 || bpp == 8) {
        return None;
    }
    let top_down = h_raw < 0;
    let h = h_raw.unsigned_abs();
    let (uw, uh) = (w as usize, h as usize);
    let stride = ((uw * bpp as usize + 31) / 32) * 4;
    let palette_off = 14 + dib_size as usize;
    if bpp == 8 && palette_off + 256 * 4 > data.len() {
        return None;
    }
    if pixel_off + stride.checked_mul(uh)? > data.len() {
        return None;
    }
    let mut out = vec![0u8; uw.checked_mul(uh)?.checked_mul(4)?];
    for y in 0..uh {
        let src_y = if top_down { y } else { uh - 1 - y };
        let row = pixel_off + src_y * stride;
        for x in 0..uw {
            let (r, g, b) = match bpp {
                24 => {
                    let p = row + x * 3;
                    (data[p + 2], data[p + 1], data[p])
                }
                32 => {
                    let p = row + x * 4;
                    (data[p + 2], data[p + 1], data[p])
                }
                _ => {
                    let idx = data[row + x] as usize * 4;
                    let p = palette_off + idx;
                    (data[p + 2], data[p + 1], data[p])
                }
            };
            let o = (y * uw + x) * 4;
            out[o] = r;
            out[o + 1] = g;
            out[o + 2] = b;
            out[o + 3] = 255;
        }
    }
    Some((w as u32, h, out))
}
