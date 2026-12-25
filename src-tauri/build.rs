use std::fs;
use std::path::Path;

fn crc32(data: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(c & 1)));
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    out
}

fn zlib_store(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + 64);
    out.push(0x78);
    out.push(0x01);
    let mut pos = 0;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(65535);
        let is_final = pos + len >= raw.len();
        out.push(if is_final { 0x01 } else { 0x00 });
        let l16 = len as u16;
        out.extend_from_slice(&l16.to_le_bytes());
        out.extend_from_slice(&(!l16).to_le_bytes());
        out.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn encode_png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (size * 4) as usize;
    let mut raw = Vec::with_capacity((size as usize) * (stride + 1));
    for y in 0..size as usize {
        raw.push(0); // filter type None
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);

    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&png_chunk(b"IDAT", &zlib_store(&raw)));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    png
}

type Rgba = [u8; 4];

const BLUE: Rgba = [0x17, 0x64, 0xFF, 255];
const BLUE_DEEP: Rgba = [0x0E, 0x45, 0xC9, 255];
const INK: Rgba = [0x11, 0x18, 0x27, 255];
const WHITE: Rgba = [0xFF, 0xFF, 0xFF, 255];
const CYAN: Rgba = [0x67, 0xE8, 0xF9, 255];
const FROST: Rgba = [0xF5, 0xF7, 0xFA, 255];

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    }
    out
}

/// Signed distance to a rounded rectangle centered at (cx, cy).
fn sd_round_rect(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hw - r);
    let qy = (py - cy).abs() - (hh - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn in_circle(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> bool {
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= r * r
}

fn cross(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    ax * by - ay * bx
}

fn in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let d1 = cross(b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
    let d2 = cross(c.0 - b.0, c.1 - b.1, p.0 - b.0, p.1 - b.1);
    let d3 = cross(a.0 - c.0, a.1 - c.1, p.0 - c.0, p.1 - c.1);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

/// Raindrop: round bulb plus a pointed tip above it.
fn in_raindrop(px: f32, py: f32) -> bool {
    let (cx, cy, r) = (0.345, 0.585, 0.168);
    if in_circle(px, py, cx, cy, r) {
        return true;
    }
    let tip = (cx, 0.205);
    let left = (cx - r * 0.93, cy - r * 0.37);
    let right = (cx + r * 0.93, cy - r * 0.37);
    in_triangle((px, py), tip, left, right)
}

/// Three rising diagonal soundwave bars (rounded capsules), slanted up-right.
const BARS: [(f32, f32, f32); 3] = [
    // (center x at mid height, half height, unused)
    (0.585, 0.105, 0.0),
    (0.705, 0.175, 0.0),
    (0.825, 0.245, 0.0),
];
const BAR_HALF_WIDTH: f32 = 0.040;
const BAR_SLANT: f32 = 0.22; // dx per unit dy
const BAR_MID_Y: f32 = 0.535;

fn in_bar(px: f32, py: f32, bar: usize) -> bool {
    let (cx, hh, _) = BARS[bar];
    // Slant: shift x depending on vertical offset from the middle.
    let sx = px + (py - BAR_MID_Y) * BAR_SLANT;
    sd_round_rect(sx, py, cx, BAR_MID_Y, BAR_HALF_WIDTH, hh, BAR_HALF_WIDTH) <= 0.0
}

/// Colour of the icon at normalized coordinates (0..1), premultiplied later.
fn sample(px: f32, py: f32) -> Rgba {
    // Outer rounded square with a subtle deep-ink rim.
    let d_outer = sd_round_rect(px, py, 0.5, 0.5, 0.47, 0.47, 0.215);
    if d_outer > 0.0 {
        return [0, 0, 0, 0];
    }
    let mut col = if d_outer > -0.028 {
        mix(INK, BLUE, 0.35)
    } else {
        // Gentle vertical gradient from bright blue to deeper blue.
        mix(BLUE, BLUE_DEEP, ((py - 0.1) / 0.85).clamp(0.0, 1.0) * 0.55)
    };

    if in_raindrop(px, py) {
        col = WHITE;
        // Small frosted highlight inside the bulb.
        if in_circle(px, py, 0.29, 0.60, 0.045) {
            col = mix(FROST, CYAN, 0.55);
        }
    }
    for (i, colour) in [WHITE, mix(WHITE, CYAN, 0.6), CYAN].iter().enumerate() {
        if in_bar(px, py, i) {
            col = *colour;
        }
    }
    col
}

/// Render the RAINY STUDIO icon at the given size with 4x4 supersampling.
fn render_icon(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let mut out = vec![0u8; (size * size * 4) as usize];
    let n = (SS * SS) as f32;
    for y in 0..size {
        for x in 0..size {
            let (mut r, mut g, mut b, mut a) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    let c = sample(px, py);
                    let alpha = c[3] as f32 / 255.0;
                    r += c[0] as f32 * alpha;
                    g += c[1] as f32 * alpha;
                    b += c[2] as f32 * alpha;
                    a += alpha;
                }
            }
            let idx = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                out[idx] = (r / a).round() as u8;
                out[idx + 1] = (g / a).round() as u8;
                out[idx + 2] = (b / a).round() as u8;
                out[idx + 3] = (a / n * 255.0).round() as u8;
            }
        }
    }
    out
}

/// Build a Vista+ PNG-compressed multi-resolution ICO container.
fn encode_ico(frames: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * frames.len() as u32;
    for (size, png) in frames {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0); // palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in frames {
        out.extend_from_slice(png);
    }
    out
}

fn write_if_changed(path: &Path, data: &[u8]) {
    if fs::read(path).map(|old| old == data).unwrap_or(false) {
        return;
    }
    fs::write(path, data).unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
}

/// Deterministically generate the branded RAINY STUDIO icons before tauri-build runs.
fn ensure_icons() {
    let dir = Path::new("icons");
    fs::create_dir_all(dir).expect("failed to create src-tauri/icons");
    println!("cargo:rerun-if-changed=build.rs");
    for name in ["32x32.png", "128x128.png", "128x128@2x.png", "icon.png", "icon.ico"] {
        println!("cargo:rerun-if-changed=icons/{name}");
    }

    let png16 = encode_png(16, &render_icon(16));
    let png32 = encode_png(32, &render_icon(32));
    let png48 = encode_png(48, &render_icon(48));
    let png128 = encode_png(128, &render_icon(128));
    let png256 = encode_png(256, &render_icon(256));

    write_if_changed(&dir.join("32x32.png"), &png32);
    write_if_changed(&dir.join("128x128.png"), &png128);
    write_if_changed(&dir.join("128x128@2x.png"), &png256);
    write_if_changed(&dir.join("icon.png"), &png256);
    let ico = encode_ico(&[(16, png16), (32, png32), (48, png48), (256, png256)]);
    write_if_changed(&dir.join("icon.ico"), &ico);
}

fn main() {
    ensure_icons();
    tauri_build::build()
}
