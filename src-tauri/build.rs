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
const WHITE: Rgba = [0xFF, 0xFF, 0xFF, 255];
const FROST: Rgba = [0xF5, 0xF7, 0xFA, 255];
const RIM: Rgba = [0xE3, 0xE8, 0xEF, 255];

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

type Pt = (f32, f32);

fn cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, out: &mut Vec<Pt>) {
    const N: usize = 40;
    for i in 0..N {
        let t = i as f32 / N as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
}

/// Raindrop outline copied from `RainyLogo` variant "blue-circle" (viewBox 0 0 36 36):
/// M18 7.5 C18 7.5 10.8 15.6 10.8 20.6 C10.8 24.65 14.02 27.8 18 27.8
/// C21.98 27.8 25.2 24.65 25.2 20.6 C25.2 15.6 18 7.5 18 7.5 Z
fn drop_polygon() -> Vec<Pt> {
    let mut p = Vec::new();
    cubic((18.0, 7.5), (18.0, 7.5), (10.8, 15.6), (10.8, 20.6), &mut p);
    cubic((10.8, 20.6), (10.8, 24.65), (14.02, 27.8), (18.0, 27.8), &mut p);
    cubic((18.0, 27.8), (21.98, 27.8), (25.2, 24.65), (25.2, 20.6), &mut p);
    cubic((25.2, 20.6), (25.2, 15.6), (18.0, 7.5), (18.0, 7.5), &mut p);
    p
}

/// Three rising diagonal bars inside the drop, same coordinates and 1.9 stroke as the UI logo.
const BARS: [(Pt, Pt); 3] = [
    ((14.2, 22.1), (16.4, 19.1)),
    ((17.0, 23.3), (20.2, 17.8)),
    ((20.3, 22.6), (22.2, 19.4)),
];
const BAR_HALF_WIDTH: f32 = 1.9 / 2.0;

fn in_polygon(x: f32, y: f32, poly: &[Pt]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) {
            let xint = (xj - xi) * (y - yi) / (yj - yi) + xi;
            if x < xint {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Distance to a segment; with a radius this is a round-capped stroke.
fn dist_segment(px: f32, py: f32, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    let qx = px - (a.0 + t * dx);
    let qy = py - (a.1 + t * dy);
    (qx * qx + qy * qy).sqrt()
}

/// Logo diameter relative to the icon canvas.
const LOGO_DIAMETER: f32 = 0.74;

/// Colour of the icon at normalized coordinates (0..1).
fn sample(px: f32, py: f32, drop: &[Pt]) -> Rgba {
    // Frosted-white rounded-square app tile.
    let d_outer = sd_round_rect(px, py, 0.5, 0.5, 0.468, 0.468, 0.205);
    if d_outer > 0.0 {
        return [0, 0, 0, 0];
    }
    let mut col = mix(WHITE, FROST, py);
    if d_outer > -0.012 {
        col = RIM;
    }

    // Exact interface logo: blue circle, white raindrop, three blue diagonal bars.
    let scale = LOGO_DIAMETER / 36.0;
    let lx = (px - 0.5) / scale + 18.0;
    let ly = (py - 0.5) / scale + 18.0;
    let dx = lx - 18.0;
    let dy = ly - 18.0;
    if dx * dx + dy * dy <= 18.0 * 18.0 {
        col = BLUE;
        if in_polygon(lx, ly, drop) {
            col = WHITE;
            for (a, b) in BARS {
                if dist_segment(lx, ly, a, b) <= BAR_HALF_WIDTH {
                    col = BLUE;
                    break;
                }
            }
        }
    }
    col
}

/// Render the RAINY STUDIO icon at the given size with 4x4 supersampling.
fn render_icon(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let drop = drop_polygon();
    let mut out = vec![0u8; (size * size * 4) as usize];
    let n = (SS * SS) as f32;
    for y in 0..size {
        for x in 0..size {
            let (mut r, mut g, mut b, mut a) = (0f32, 0f32, 0f32, 0f32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = (x as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    let c = sample(px, py, &drop);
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
    for name in [
        "32x32.png",
        "128x128.png",
        "128x128@2x.png",
        "icon.png",
        "icon.ico",
        "nsis-sidebar.bmp",
        "nsis-header.bmp",
        "wix-dialog.bmp",
        "wix-banner.bmp",
    ] {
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

    // RAINY STUDIO branded Windows installer artwork (24-bit uncompressed BMP)
    write_if_changed(&dir.join("nsis-sidebar.bmp"), &render_sidebar_bmp(164, 314, 164));
    write_if_changed(&dir.join("nsis-header.bmp"), &render_header_bmp(150, 57));
    write_if_changed(&dir.join("wix-dialog.bmp"), &render_sidebar_bmp(493, 312, 164));
    write_if_changed(&dir.join("wix-banner.bmp"), &render_header_bmp(493, 58));
}

/// Blend foreground RGBA over opaque RGB background.
fn blend_over(bg: [u8; 3], fg: Rgba) -> [u8; 3] {
    let a = fg[3] as f32 / 255.0;
    let inv = 1.0 - a;
    [
        (fg[0] as f32 * a + bg[0] as f32 * inv).round() as u8,
        (fg[1] as f32 * a + bg[1] as f32 * inv).round() as u8,
        (fg[2] as f32 * a + bg[2] as f32 * inv).round() as u8,
    ]
}

/// Sample the RainyLogo emblem centered at (cx, cy) with given pixel diameter.
fn sample_emblem(x: f32, y: f32, cx: f32, cy: f32, diameter: f32, drop: &[Pt], on_dark: bool) -> Rgba {
    let scale = diameter / 36.0;
    let lx = (x - cx) / scale + 18.0;
    let ly = (y - cy) / scale + 18.0;
    let dx = lx - 18.0;
    let dy = ly - 18.0;
    let r2 = dx * dx + dy * dy;
    if r2 > 18.0 * 18.0 {
        return [0, 0, 0, 0];
    }
    let circle_col = if on_dark { [23, 100, 255, 255] } else { BLUE };
    let mut col = circle_col;
    if in_polygon(lx, ly, drop) {
        col = WHITE;
        for (a, b) in BARS {
            if dist_segment(lx, ly, a, b) <= BAR_HALF_WIDTH {
                col = circle_col;
                break;
            }
        }
    }
    col
}

/// Encode an uncompressed 24-bit Windows BMP (bottom-up DIB, 4-byte row padding).
fn encode_bmp_24(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row_stride = (width * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride * height;
    let file_size = 54 + pixel_bytes;
    let mut out = Vec::with_capacity(file_size as usize);

    // BITMAPFILEHEADER (14 bytes)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());

    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes()); // positive = bottom-up
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bpp
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&pixel_bytes.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes()); // 72 DPI
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let pad = (row_stride - width * 3) as usize;
    for y in (0..height).rev() {
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            out.push(rgb[idx + 2]); // B
            out.push(rgb[idx + 1]); // G
            out.push(rgb[idx]);     // R
        }
        out.resize(out.len() + pad, 0);
    }
    out
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

/// Render a sleek RAINY STUDIO sidebar (164x314) or left portion of WiX dialog (493x312).
fn render_sidebar_bmp(width: u32, height: u32, panel_w: u32) -> Vec<u8> {
    let drop = drop_polygon();
    let mut rgb = vec![255u8; (width * height * 3) as usize];
    let top_col = [23, 100, 255];   // #1764FF
    let bot_col = [15, 23, 42];     // #0F172A (deep ink)
    let cx = panel_w as f32 * 0.5;
    let cy = height as f32 * 0.42;

    for y in 0..height {
        let ty = y as f32 / height as f32;
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            if x >= panel_w {
                // Clean white WiX dialog text area with 1px subtle divider
                let col = if x == panel_w { [226, 232, 240] } else { [255, 255, 255] };
                rgb[idx..idx + 3].copy_from_slice(&col);
                continue;
            }
            let mut col = lerp_rgb(top_col, bot_col, ty.powf(0.85));

            // Subtle frosted ambient ring accents
            let d1 = (((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() - 56.0).abs();
            if d1 < 1.2 {
                col = blend_over(col, [255, 255, 255, 36]);
            }
            let d2 = ((x as f32 - 22.0).powi(2) + (y as f32 - (height as f32 - 36.0)).powi(2)).sqrt();
            if d2 < 52.0 {
                let a = ((1.0 - d2 / 52.0) * 28.0) as u8;
                col = blend_over(col, [56, 189, 248, a]);
            }

            // Crisp white halo badge behind centered RainyLogo
            let dist_c = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if dist_c <= 42.0 {
                col = blend_over(col, [255, 255, 255, 240]);
            }
            let emblem = sample_emblem(x as f32 + 0.5, y as f32 + 0.5, cx, cy, 68.0, &drop, false);
            if emblem[3] > 0 {
                col = blend_over(col, emblem);
            }

            // Subtle horizontal accent bar near bottom
            if y >= height - 28 && y <= height - 25 && x >= 36 && x <= panel_w - 36 {
                col = blend_over(col, [96, 165, 250, 180]);
            }

            rgb[idx..idx + 3].copy_from_slice(&col);
        }
    }
    encode_bmp_24(width, height, &rgb)
}

/// Render a clean RAINY STUDIO header/banner BMP (NSIS 150x57 or WiX 493x58).
fn render_header_bmp(width: u32, height: u32) -> Vec<u8> {
    let drop = drop_polygon();
    let mut rgb = vec![0u8; (width * height * 3) as usize];
    let bg_left = [245, 247, 250];  // #F5F7FA
    let bg_right = [235, 242, 255]; // soft blue tint
    let logo_d = (height as f32) * 0.72;
    let cx = (width as f32) - (height as f32) * 0.62;
    let cy = (height as f32) * 0.5;

    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            let tx = x as f32 / width as f32;
            let mut col = lerp_rgb(bg_left, bg_right, tx);

            // Left RAINY STUDIO #1764FF accent strip
            if x < 5 {
                col = [23, 100, 255];
            }
            // Crisp bottom hairline
            if y == height - 1 {
                col = [23, 100, 255];
            } else if y == height - 2 {
                col = [219, 234, 254];
            }

            let emblem = sample_emblem(x as f32 + 0.5, y as f32 + 0.5, cx, cy, logo_d, &drop, false);
            if emblem[3] > 0 {
                col = blend_over(col, emblem);
            }
            rgb[idx..idx + 3].copy_from_slice(&col);
        }
    }
    encode_bmp_24(width, height, &rgb)
}


fn main() {
    ensure_icons();
    tauri_build::build()
}
