//! The colours of everything, from the one hue that stands out on the desktop: the browser sits beside
//! Solis, whose bar takes its own the same way, and the two look like one thing.
//! `now` is what every surface draws with: the window (paint.rs) and the own pages (pages.rs).

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use windows::{
    core::{w, Result, BOOL, PCWSTR},
    Win32::{Foundation::*, Graphics::{Gdi::*, Imaging::*}, System::Com::*, UI::WindowsAndMessaging::*},
};

/// The desktop's hue in degrees, and how vivid; a desktop without colours has none.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Tone { pub hue: u16, pub vivid: u8 }

/// 0xRRGGBB, for one tone, dark or light.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Colours {
    /// Behind the islands.
    pub board: u32,
    /// An island, a card.
    pub panel: u32,
    /// A field or a row on an island.
    pub pill: u32,
    pub hover: u32,
    pub press: u32,
    pub line: u32,
    /// The island's upper edge, where the light falls.
    pub rim: u32,
    pub ink: u32,
    pub soft: u32,
    pub off: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub warn: u32,
}

static NOW: AtomicU32 = AtomicU32::new(0);

pub fn now() -> Tone {
    let v = NOW.load(Ordering::Relaxed);
    Tone { hue: (v >> 8) as u16, vivid: v as u8 }
}

/// Gives whether it is another one.
pub fn set(t: Tone) -> bool {
    let v = (t.hue as u32 % 360) << 8 | t.vivid.min(100) as u32;
    NOW.swap(v, Ordering::Relaxed) != v
}

/// What the desktop shows now; nothing when it cannot be seen. Takes tens of milliseconds: never on the window's thread.
pub fn desktop() -> Option<Tone> {
    unsafe {
        painted().or_else(|| {
            let mut path = [0u16; 260];
            SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(path.as_mut_ptr() as _), Default::default()).ok()?;
            // No picture and nothing painted: a plain black desktop, which has no colour to give.
            if path[0] == 0 {
                return Some(Vec::new());
            }
            let com = CoInitializeEx(None, COINIT_MULTITHREADED);
            let dots = picture(PCWSTR(path.as_ptr())).ok();
            if com.is_ok() {
                CoUninitialize();
            }
            dots
        })
    }.map(|dots| dominant(&dots))
}

// By hand: the crate has it under printing, one more feature for one function.
#[link(name = "user32")]
extern "system" { fn PrintWindow(window: HWND, to: HDC, how: u32) -> BOOL; }

/// The desktop as it is painted, live wallpapers too, one dot in sixteen each way.
unsafe fn painted() -> Option<Vec<[u8; 4]>> {
    let desk = FindWindowW(w!("Progman"), None).ok()?;
    let desk = FindWindowExW(Some(desk), None, w!("WorkerW"), None).unwrap_or(desk);
    let mut r = RECT::default();
    GetClientRect(desk, &mut r).ok()?;
    let (w, h) = (r.right, r.bottom);
    if w <= 0 || h <= 0 {
        return None;
    }
    let screen = GetDC(None);
    let (dc, whole) = (CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, w, h));
    let old = SelectObject(dc, whole.into());
    // 2 is PW_RENDERFULLCONTENT: what the graphics card draws as well. Whatever the scale, it comes whole.
    let drawn = PrintWindow(desk, dc, 2).as_bool();
    SelectObject(dc, old);
    // A row at a time, so that the whole is never copied here. They count from the bottom.
    let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let (mut row, mut dots) = (vec![[0u8; 4]; w as usize], Vec::<[u8; 4]>::new());
    let read = drawn && (0..h).step_by(16).all(|y| {
        let got = GetDIBits(screen, whole, (h - 1 - y) as u32, 1, Some(row.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS) == 1;
        dots.extend(row.iter().step_by(16));
        got
    });
    let _ = (DeleteDC(dc), DeleteObject(whole.into()), ReleaseDC(None, screen));
    // All black is a window that did not paint.
    (read && dots.iter().any(|d| d[..3] != [0; 3])).then_some(dots)
}

/// A picture's dots, scaled down.
unsafe fn picture(path: PCWSTR) -> Result<Vec<[u8; 4]>> {
    const SIDE: u32 = 96;
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let frame = wic.CreateDecoderFromFilename(path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let scaled = wic.CreateBitmapScaler()?;
    scaled.Initialize(&frame, SIDE, SIDE, WICBitmapInterpolationModeFant)?;
    let bits = wic.CreateFormatConverter()?;
    bits.Initialize(&scaled, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut dots = vec![[0u8; 4]; (SIDE * SIDE) as usize];
    bits.CopyPixels(std::ptr::null(), SIDE * 4, dots.as_flattened_mut())?;
    Ok(dots)
}

/// The hue that catches the eye among blue, green, red dots.
fn dominant(dots: &[[u8; 4]]) -> Tone {
    // For each degree: how much it is seen, and how pure it is there.
    let mut seen = [(0f32, 0f32); 360];
    for [b, g, r, _] in dots {
        let [r, g, b] = [r, g, b].map(|c| *c as f32 / 255.0);
        let (top, low) = (r.max(g).max(b), r.min(g).min(b));
        // Small near black, near white and in the greys, where no eye sees a hue.
        let depth = top - low;
        if depth < 0.04 {
            continue;
        }
        let sixth = if top == r { (g - b) / depth } else if top == g { 2.0 + (b - r) / depth } else { 4.0 + (r - g) / depth };
        let at = &mut seen[(sixth * 60.0).rem_euclid(360.0) as usize % 360];
        // Squared: a small vivid light says more than a wide dull ground.
        at.0 += depth * depth;
        at.1 += depth * depth * depth / (1.0 - (top + low - 1.0).abs());
    }
    let near = |hue: i32, reach: i32| (-reach..=reach).map(move |o| (o as f32, (hue + o).rem_euclid(360) as usize));
    let pull = |hue: i32| near(hue, 30).map(|(o, i)| seen[i].0 * (1.0 - o.abs() / 31.0)).sum::<f32>();
    let best = (0..360).map(|h| (h, pull(h))).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a }).0;
    let (weight, lean, pure) = near(best, 10).fold((0.0, 0.0, 0.0), |s, (o, i)| (s.0 + seen[i].0, s.1 + seen[i].0 * o, s.2 + seen[i].1));
    if weight <= dots.len() as f32 * 0.0002 {
        return Tone::default();
    }
    Tone { hue: (best + (lean / weight).round() as i32).rem_euclid(360) as u16, vivid: (pure / weight * 100.0).clamp(45.0, 85.0) as u8 }
}

fn hsl(h: f32, s: f32, l: f32) -> u32 {
    let one = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u32
    };
    one(0.0) << 16 | one(8.0) << 8 | one(4.0)
}

/// `a` with `part` of `b` over it.
pub fn over(a: u32, b: u32, part: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |v, s| { let (a, b) = ((a >> s & 255) as f32, (b >> s & 255) as f32); v | ((a + (b - a) * part).round() as u32) << s })
}

/// How far apart two colours are for who reads, 1 to 21.
pub fn contrast(a: u32, b: u32) -> f32 {
    let lum = |c: u32| [(16, 0.2126), (8, 0.7152), (0, 0.0722)].iter().map(|(s, w)| { let v = (c >> s & 255) as f32 / 255.0; w * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f32>();
    let (a, b) = (lum(a) + 0.05, lum(b) + 0.05);
    a.max(b) / a.min(b)
}

impl Tone {
    pub fn colours(self, dark: bool) -> Colours {
        let (h, vivid) = if self.vivid == 0 { (223.0, 0.0) } else { (self.hue as f32, self.vivid as f32 / 100.0) };
        // Surfaces only hint at the hue; without one they lean to blue by a trace.
        let ground = if self.vivid == 0 { 0.06 } else { 0.16 };
        if dark {
            let (panel, white) = (hsl(h, ground, 0.09), 0xffffff);
            let hover = over(panel, white, 0.12);
            // A blue as pale as a yellow is still dark: it goes up until it can be read.
            let accent = (0..20).map(|i| hsl(h, vivid, if vivid == 0.0 { 0.92 } else { 0.74 } + i as f32 * 0.01)).find(|a| contrast(*a, hover) > 4.6).unwrap_or(0xebebeb);
            Colours {
                board: hsl(h, ground, 0.055), panel, pill: over(panel, white, 0.06), hover, press: over(panel, white, 0.18), line: over(panel, white, 0.1), rim: over(panel, white, 0.19),
                ink: 0xf2f3f7, soft: over(panel, white, 0.64), off: over(panel, white, 0.28), accent, on_accent: hsl(h, ground, 0.08), warn: 0xff9d7a,
            }
        } else {
            let (panel, black) = (hsl(h, ground * 3.0, 0.972), 0x0b0d14);
            let hover = over(panel, black, 0.1);
            // A yellow as dark as a blue is still pale: it goes down until it can be read.
            let accent = (0..36).map(|i| hsl(h, vivid, 0.44 - i as f32 * 0.01)).find(|a| contrast(*a, hover) > 4.6).unwrap_or(0x282a32);
            Colours {
                board: hsl(h, ground * 2.0, 0.92), panel, pill: over(panel, black, 0.05), hover, press: over(panel, black, 0.17), line: over(panel, black, 0.12), rim: over(panel, black, 0.08),
                ink: 0x1a1b20, soft: over(panel, 0x1a1b20, 0.76), off: over(panel, 0x1a1b20, 0.36), accent, on_accent: 0xffffff, warn: 0xa83c12,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_read_whatever_the_desktop() {
        for tone in (0..360).step_by(10).flat_map(|hue| [45, 85].map(|vivid| Tone { hue, vivid })).chain([Tone::default()]) {
            for dark in [true, false] {
                let c = tone.colours(dark);
                for back in [c.board, c.panel, c.pill, c.hover] {
                    assert!(contrast(c.ink, back) >= 7.0, "{tone:?} {dark} ink on {back:06x}");
                    assert!(contrast(c.soft, back) >= 4.5, "{tone:?} {dark} soft on {back:06x}: {}", contrast(c.soft, back));
                    assert!(contrast(c.accent, back) >= 4.5, "{tone:?} {dark} accent on {back:06x}: {}", contrast(c.accent, back));
                    assert!(contrast(c.warn, back) >= 4.5, "{tone:?} {dark} warn on {back:06x}: {}", contrast(c.warn, back));
                }
                assert!(contrast(c.accent, c.on_accent) >= 4.5 && contrast(c.ink, c.press) >= 4.5);
            }
        }
    }

    #[test]
    fn the_hue_that_stands_out_is_found() {
        let of = |parts: &[([u8; 3], usize)]| dominant(&parts.iter().flat_map(|([r, g, b], n)| std::iter::repeat_n([*b, *g, *r, 0], *n)).collect::<Vec<_>>());
        assert_eq!(of(&[([60, 66, 74], 950), ([255, 140, 0], 50)]), Tone { hue: 32, vivid: 85 }, "a small light on a wide dull ground");
        assert_eq!(of(&[([30, 90, 160], 500), ([255, 30, 30], 10)]).hue, 212, "but not a few dots");
        assert!([354..360, 0..6].iter().any(|r| r.contains(&of(&[([200, 20, 30], 50), ([200, 30, 20], 50)]).hue)), "red is on both ends");
        for none in [&[][..], &[([120; 3], 90)], &[([4, 0, 0], 50), ([255, 255, 248], 50)]] {
            assert_eq!(of(none), Tone::default());
        }
    }

    #[test]
    fn a_tone_is_kept_and_a_change_is_told() {
        assert_eq!((hsl(0.0, 1.0, 0.5), hsl(120.0, 1.0, 0.5), hsl(240.0, 1.0, 0.5), over(0, 0xffffff, 0.5)), (0xff0000, 0x00ff00, 0x0000ff, 0x808080));
        let t = Tone { hue: 300, vivid: 70 };
        set(t); assert!(now() == t && !set(t)); set(Tone::default());
    }
}
