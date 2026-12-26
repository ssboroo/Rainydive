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

/// Generates a crisp RAINY STUDIO #1764FF blue circular icon as a valid RGBA PNG.
fn make_rainy_png(size: u32) -> Vec<u8> {
    let mut raw = Vec::with_capacity((size * (size * 4 + 1)) as usize);
    let cx = (size as f32 - 1.0) / 2.0;
    let cy = (size as f32 - 1.0) / 2.0;
    let r_outer = size as f32 * 0.46;
    let r_drop = size as f32 * 0.19;

    for y in 0..size {
        raw.push(0); // filter type None
        for x in 0..size {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= r_outer {
                // Inner white raindrop silhouette centered slightly lower
                let ddy = y as f32 - (cy + size as f32 * 0.05);
                let drop_d = (dx * dx + ddy * ddy).sqrt();
                let in_tip = dy < size as f32 * 0.05
                    && dy > -(size as f32) * 0.28
                    && dx.abs() < (dy + size as f32 * 0.28) * 0.56;
                let is_white = drop_d <= r_drop || in_tip;

                let alpha = if d > r_outer - 1.5 {
                    (((r_outer - d) / 1.5).clamp(0.0, 1.0) * 255.0) as u8
                } else {
                    255
                };
                if is_white {
                    raw.extend_from_slice(&[255, 255, 255, alpha]);
                } else {
                    raw.extend_from_slice(&[0x17, 0x64, 0xFF, alpha]);
                }
            } else {
                raw.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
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

fn ensure_icons() {
    let dir = Path::new("icons");
    fs::create_dir_all(dir).expect("failed to create src-tauri/icons");
    for (name, size) in [("32x32.png", 32), ("128x128.png", 128), ("icon.png", 128)] {
        let path = dir.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        if !path.exists() {
            fs::write(&path, make_rainy_png(size))
                .unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
        }
    }

    // tauri-build embeds the ICO in the Windows executable, even during cargo test.
    let ico = dir.join("icon.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    if !ico.exists() {
        let frames = [16, 32, 48, 128, 256].map(|size| (size, make_rainy_png(size)));
        fs::write(ico, encode_ico(&frames)).expect("failed to write icons/icon.ico");
    }
}

fn main() {
    ensure_icons();
    tauri_build::build()
}
