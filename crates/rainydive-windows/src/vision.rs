//! Screen capture with privacy redaction.
//!
//! On Windows the active monitor is captured through Win32 GDI. When the
//! foreground window title looks sensitive (password managers, banking,
//! sign-in dialogs, private browsing) and the caller did not explicitly allow
//! sensitive capture, no pixels are read at all and a redacted snapshot with a
//! Mongolian reason is returned. On other platforms a deterministic headless
//! mock is returned so the redaction logic can be unit-tested anywhere.

use base64::Engine as _;
use serde::{Deserialize, Serialize};

/// Maximum width of the encoded snapshot (keeps the PNG compact).
pub const MAX_SNAPSHOT_WIDTH: u32 = 960;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenSnapshot {
    pub width: u32,
    pub height: u32,
    pub active_window_title: String,
    pub redacted: bool,
    pub redaction_reason: Option<String>,
    pub png_base64: Option<String>,
    pub captured_at_ms: u64,
}

/// Sensitive window-title needles (lowercase) with a Mongolian category label.
const SENSITIVE_TITLES: &[(&str, &str)] = &[
    ("password", "Нууц үгийн цонх"),
    ("нууц үг", "Нууц үгийн цонх"),
    ("нууц үгээ", "Нууц үгийн цонх"),
    ("passwd", "Нууц үгийн цонх"),
    ("1password", "Нууц үг хадгалагч"),
    ("keepass", "Нууц үг хадгалагч"),
    ("bitwarden", "Нууц үг хадгалагч"),
    ("lastpass", "Нууц үг хадгалагч"),
    ("khan bank", "Банкны цонх"),
    ("khanbank", "Банкны цонх"),
    ("хаан банк", "Банкны цонх"),
    ("golomt", "Банкны цонх"),
    ("голомт", "Банкны цонх"),
    ("tdb", "Банкны цонх"),
    ("ххб", "Банкны цонх"),
    ("xacbank", "Банкны цонх"),
    ("хас банк", "Банкны цонх"),
    ("state bank", "Банкны цонх"),
    ("төрийн банк", "Банкны цонх"),
    ("banking", "Банкны цонх"),
    ("банк", "Банкны цонх"),
    ("интернет банк", "Банкны цонх"),
    ("sign in", "Нэвтрэх цонх"),
    ("sign-in", "Нэвтрэх цонх"),
    ("signin", "Нэвтрэх цонх"),
    ("log in", "Нэвтрэх цонх"),
    ("login", "Нэвтрэх цонх"),
    ("нэвтрэх", "Нэвтрэх цонх"),
    ("credit card", "Төлбөрийн картын цонх"),
    ("card number", "Төлбөрийн картын цонх"),
    ("картын дугаар", "Төлбөрийн картын цонх"),
    ("payment", "Төлбөрийн цонх"),
    ("төлбөр", "Төлбөрийн цонх"),
    ("incognito", "Нууц (Incognito) цонх"),
    ("inprivate", "Нууц (InPrivate) цонх"),
    ("нууц цонх", "Нууц (Incognito) цонх"),
    ("private browsing", "Нууц (Incognito) цонх"),
];

/// Short needles that must match as a whole word to avoid false positives
/// (e.g. "tdb" inside an unrelated word).
const WHOLE_WORD_NEEDLES: &[&str] = &["tdb", "ххб"];

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

fn contains_whole_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let begin = start + pos;
        let end = begin + needle.len();
        let before_ok = haystack[..begin]
            .chars()
            .next_back()
            .map(|c| !is_word_char(c))
            .unwrap_or(true);
        let after_ok = haystack[end..]
            .chars()
            .next()
            .map(|c| !is_word_char(c))
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = begin + needle.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        if start >= haystack.len() {
            break;
        }
    }
    false
}

/// Returns a Mongolian category label when the window title looks sensitive.
pub fn is_sensitive_window(title: &str) -> Option<&'static str> {
    let lower = title.to_lowercase();
    for (needle, label) in SENSITIVE_TITLES {
        let hit = if WHOLE_WORD_NEEDLES.contains(needle) {
            contains_whole_word(&lower, needle)
        } else {
            lower.contains(needle)
        };
        if hit {
            return Some(label);
        }
    }
    // Standalone "card"/"карт" (payment card dialogs) as whole words only.
    if contains_whole_word(&lower, "card") || contains_whole_word(&lower, "карт") {
        return Some("Төлбөрийн картын цонх");
    }
    None
}

/// Mongolian redaction reason for a sensitive category.
pub fn redaction_reason_mn(category: &str) -> String {
    format!(
        "Нууцлал хамгаалагдсан: {} ({}) тул дэлгэцийн зургийг аваагүй.",
        category, "мэдрэмтгий агуулга"
    )
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Build a redacted snapshot (no pixels).
pub fn redacted_snapshot(title: &str, width: u32, height: u32, category: &str) -> ScreenSnapshot {
    ScreenSnapshot {
        width,
        height,
        active_window_title: title.to_string(),
        redacted: true,
        redaction_reason: Some(redaction_reason_mn(category)),
        png_base64: None,
        captured_at_ms: now_ms(),
    }
}

/// Decide whether a capture must be redacted.
pub fn redaction_for(title: &str, allow_sensitive: bool) -> Option<&'static str> {
    if allow_sensitive {
        None
    } else {
        is_sensitive_window(title)
    }
}

/// Capture the active monitor (Windows) or return a deterministic mock.
pub fn capture_screen(allow_sensitive: bool) -> ScreenSnapshot {
    #[cfg(windows)]
    {
        windows_capture::capture(allow_sensitive)
    }
    #[cfg(not(windows))]
    {
        mock_capture(allow_sensitive, &mock_active_title())
    }
}

#[cfg(not(windows))]
fn mock_active_title() -> String {
    // Tests and previews may override the simulated foreground title.
    std::env::var("RAINYDIVE_MOCK_WINDOW_TITLE")
        .unwrap_or_else(|_| "Тооны машин".to_string())
}

/// Deterministic headless snapshot used on non-Windows platforms.
pub fn mock_capture(allow_sensitive: bool, title: &str) -> ScreenSnapshot {
    let (width, height) = (1280u32, 720u32);
    if let Some(category) = redaction_for(title, allow_sensitive) {
        return redacted_snapshot(title, width, height, category);
    }
    let (tw, th) = downscale_dims(width, height, MAX_SNAPSHOT_WIDTH);
    let mut rgb = Vec::with_capacity((tw * th * 3) as usize);
    for y in 0..th {
        for x in 0..tw {
            // Soft RAINY STUDIO light surface with a subtle blue accent band.
            let band = y < th / 12;
            if band {
                rgb.extend_from_slice(&[0x17, 0x64, 0xFF]);
            } else {
                let shade = 0xF5u8.saturating_sub(((x + y) % 7) as u8);
                rgb.extend_from_slice(&[shade, shade.saturating_add(2), 0xFA]);
            }
        }
    }
    let png = encode_png_rgb(tw, th, &rgb);
    ScreenSnapshot {
        width,
        height,
        active_window_title: title.to_string(),
        redacted: false,
        redaction_reason: None,
        png_base64: Some(base64::engine::general_purpose::STANDARD.encode(png)),
        captured_at_ms: now_ms(),
    }
}

/// Compute downscaled dimensions preserving aspect ratio.
pub fn downscale_dims(width: u32, height: u32, max_width: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (1, 1);
    }
    if width <= max_width {
        return (width, height);
    }
    let h = ((height as u64 * max_width as u64) / width as u64).max(1) as u32;
    (max_width, h)
}

/// Nearest-neighbour downscale of an RGB buffer.
pub fn downscale_rgb(rgb: &[u8], width: u32, height: u32, max_width: u32) -> (u32, u32, Vec<u8>) {
    let (tw, th) = downscale_dims(width, height, max_width);
    if (tw, th) == (width, height) {
        return (tw, th, rgb.to_vec());
    }
    let mut out = Vec::with_capacity((tw * th * 3) as usize);
    for y in 0..th {
        let sy = (y as u64 * height as u64 / th as u64) as u32;
        for x in 0..tw {
            let sx = (x as u64 * width as u64 / tw as u64) as u32;
            let idx = ((sy * width + sx) * 3) as usize;
            if idx + 2 < rgb.len() {
                out.extend_from_slice(&rgb[idx..idx + 3]);
            } else {
                out.extend_from_slice(&[0, 0, 0]);
            }
        }
    }
    (tw, th, out)
}

// ---------------------------------------------------------------------------
// Minimal pure-Rust PNG encoder (RGB8, stored/uncompressed deflate blocks).
// ---------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc_input);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Encode an RGB8 buffer as PNG bytes.
pub fn encode_png_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = (width * 3) as usize;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for y in 0..height as usize {
        raw.push(0); // filter: none
        let start = y * stride;
        let end = (start + stride).min(rgb.len());
        if start < rgb.len() {
            raw.extend_from_slice(&rgb[start..end]);
        }
        let written = end.saturating_sub(start);
        raw.extend(std::iter::repeat_n(0u8, stride.saturating_sub(written)));
    }

    // zlib stream with stored deflate blocks.
    let mut z = vec![0x78, 0x01];
    let mut offset = 0;
    if raw.is_empty() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let last = offset + len >= raw.len();
        z.push(if last { 1 } else { 0 });
        z.extend_from_slice(&(len as u16).to_le_bytes());
        z.extend_from_slice(&(!(len as u16)).to_le_bytes());
        z.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 64);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit, truecolour RGB
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &z);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

// ---------------------------------------------------------------------------
// Windows GDI capture
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod windows_capture {
    use super::*;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, COLORONCOLOR, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetSystemMetrics, GetWindowTextW, SM_CXSCREEN, SM_CYSCREEN,
    };

    pub fn foreground_title() -> String {
        unsafe {
            let hwnd: HWND = GetForegroundWindow();
            if hwnd.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            }
        }
    }

    /// RAII guard releasing GDI resources on every exit path.
    struct GdiCapture {
        screen_dc: HDC,
        mem_dc: HDC,
        bitmap: HBITMAP,
        old_obj: windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
    }

    impl Drop for GdiCapture {
        fn drop(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() && !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                }
                if !self.bitmap.is_null() {
                    DeleteObject(self.bitmap as _);
                }
                if !self.mem_dc.is_null() {
                    DeleteDC(self.mem_dc);
                }
                if !self.screen_dc.is_null() {
                    ReleaseDC(std::ptr::null_mut(), self.screen_dc);
                }
            }
        }
    }

    fn capture_rgb(src_w: i32, src_h: i32, dst_w: i32, dst_h: i32) -> Option<Vec<u8>> {
        unsafe {
            let screen_dc = GetDC(std::ptr::null_mut());
            if screen_dc.is_null() {
                return None;
            }
            let mut guard = GdiCapture {
                screen_dc,
                mem_dc: std::ptr::null_mut(),
                bitmap: std::ptr::null_mut(),
                old_obj: std::ptr::null_mut(),
            };
            guard.mem_dc = CreateCompatibleDC(screen_dc);
            if guard.mem_dc.is_null() {
                return None;
            }
            guard.bitmap = CreateCompatibleBitmap(screen_dc, dst_w, dst_h);
            if guard.bitmap.is_null() {
                return None;
            }
            guard.old_obj = SelectObject(guard.mem_dc, guard.bitmap as _);

            let ok = if (src_w, src_h) == (dst_w, dst_h) {
                BitBlt(guard.mem_dc, 0, 0, dst_w, dst_h, screen_dc, 0, 0, SRCCOPY)
            } else {
                SetStretchBltMode(guard.mem_dc, COLORONCOLOR);
                StretchBlt(
                    guard.mem_dc, 0, 0, dst_w, dst_h, screen_dc, 0, 0, src_w, src_h, SRCCOPY,
                )
            };
            if ok == 0 {
                return None;
            }

            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: dst_w,
                biHeight: -dst_h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let mut bgra = vec![0u8; (dst_w * dst_h * 4) as usize];
            let lines = GetDIBits(
                guard.mem_dc,
                guard.bitmap,
                0,
                dst_h as u32,
                bgra.as_mut_ptr() as *mut core::ffi::c_void,
                &mut info,
                DIB_RGB_COLORS,
            );
            if lines == 0 {
                return None;
            }
            let mut rgb = Vec::with_capacity((dst_w * dst_h * 3) as usize);
            for px in bgra.as_chunks::<4>().0 {
                rgb.push(px[2]);
                rgb.push(px[1]);
                rgb.push(px[0]);
            }
            Some(rgb)
        }
    }

    pub fn capture(allow_sensitive: bool) -> ScreenSnapshot {
        let title = foreground_title();
        let (width, height) = unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
                GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
            )
        };

        // Privacy gate BEFORE any pixel is read.
        if let Some(category) = redaction_for(&title, allow_sensitive) {
            return redacted_snapshot(&title, width, height, category);
        }

        let (tw, th) = downscale_dims(width, height, MAX_SNAPSHOT_WIDTH);
        match capture_rgb(width as i32, height as i32, tw as i32, th as i32) {
            Some(rgb) => {
                let png = encode_png_rgb(tw, th, &rgb);
                ScreenSnapshot {
                    width,
                    height,
                    active_window_title: title,
                    redacted: false,
                    redaction_reason: None,
                    png_base64: Some(base64::engine::general_purpose::STANDARD.encode(png)),
                    captured_at_ms: now_ms(),
                }
            }
            None => ScreenSnapshot {
                width,
                height,
                active_window_title: title,
                redacted: false,
                redaction_reason: Some("Дэлгэцийн зургийг авч чадсангүй.".into()),
                png_base64: None,
                captured_at_ms: now_ms(),
            },
        }
    }
}

/// Title of the current foreground window (empty when unknown).
pub fn active_window_title() -> String {
    #[cfg(windows)]
    {
        windows_capture::foreground_title()
    }
    #[cfg(not(windows))]
    {
        mock_active_title()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sensitive_mongolian_and_english_titles() {
        for title in [
            "Enter password",
            "Нууц үг оруулах",
            "1Password",
            "KeePassXC",
            "Bitwarden - Mozilla Firefox",
            "Khan Bank - Internet banking",
            "Хаан банк",
            "Golomt Bank",
            "Голомт банк",
            "TDB online",
            "ХХБ",
            "Sign in - Google Accounts",
            "Login",
            "Нэвтрэх",
            "Add card",
            "Карт нэмэх",
            "Online Banking",
            "New Incognito Tab",
            "Нууц цонх",
        ] {
            assert!(is_sensitive_window(title).is_some(), "should flag: {title}");
        }
    }

    #[test]
    fn ignores_normal_titles_and_short_token_substrings() {
        for title in ["Тооны машин", "Notepad", "Rainydive v2", "Tdbridge editor", "Discard changes?"] {
            assert!(is_sensitive_window(title).is_none(), "should not flag: {title}");
        }
    }

    #[test]
    fn mock_capture_honours_redaction_and_allow_override() {
        let normal = mock_capture(false, "Тооны машин");
        assert!(!normal.redacted);
        assert!(normal.png_base64.is_some());
        assert_eq!((normal.width, normal.height), (1280, 720));

        let red = mock_capture(false, "Хаан банк — Нэвтрэх");
        assert!(red.redacted);
        assert!(red.png_base64.is_none());
        let reason = red.redaction_reason.expect("reason");
        assert!(reason.contains("Нууцлал хамгаалагдсан"));

        let allowed = mock_capture(true, "Хаан банк — Нэвтрэх");
        assert!(!allowed.redacted);
        assert!(allowed.png_base64.is_some());
    }

    #[test]
    fn png_encoder_produces_valid_signature_and_chunks() {
        let rgb = vec![0x17u8, 0x64, 0xFF, 0xF5, 0xF7, 0xFA];
        let png = encode_png_rgb(2, 1, &rgb);
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        // Known CRC32 of the IEND chunk type.
        let iend_crc = u32::from_be_bytes(png[png.len() - 4..].try_into().unwrap());
        assert_eq!(iend_crc, crc32(b"IEND"));
    }

    #[test]
    fn downscale_preserves_aspect_ratio() {
        assert_eq!(downscale_dims(1920, 1080, 960), (960, 540));
        assert_eq!(downscale_dims(800, 600, 960), (800, 600));
        let rgb = vec![255u8; 4 * 2 * 3];
        let (w, h, out) = downscale_rgb(&rgb, 4, 2, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out.len(), 2 * 3);
    }
}
