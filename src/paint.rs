//! Where everything in the window sits, and how it is drawn (plain GDI: no graphics device,
//! no toolkit, a few hundred kilobytes).

use crate::rules;
use windows::{
    core::{w, Result, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::{Com::*, Registry::*},
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { None, Tab(usize), CloseTab(usize), Plus, Back, Forward, Reload, Zoom, Star, Memory, Menu, CloseNotice, Item(usize), Min, Max, Close }

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

impl Rect {
    pub fn has(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn win(&self) -> RECT {
        RECT { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
    fn inset(self, d: i32) -> Rect {
        Rect { x: self.x + d, y: self.y + d, w: self.w - 2 * d, h: self.h - 2 * d }
    }
}

/// Positions of the window's parts for one size, one scale and one number of tabs.
#[derive(Default, Clone)]
pub struct Layout {
    pub scale: i32,
    pub width: i32,
    pub strip: i32,
    pub chrome: i32,
    pub tabs: Vec<Rect>,
    pub parts: Vec<(Hit, Rect)>,
    pub field: Rect,
    pub edit: Rect,
    pub notice: Rect,
    pub items: Vec<Rect>,
}

pub fn px(v: i32, scale: i32) -> i32 {
    (v * scale + 48) / 96
}

impl Layout {
    pub fn new(width: i32, scale: i32, tabs: usize, notice: bool, items: usize, zoomed: bool) -> Self {
        let p = |v| px(v, scale);
        let (strip, bar) = (p(38), p(44));
        let mut l = Layout { scale, width, strip, ..Default::default() };
        let caption = p(46);
        // Always some bare strip left to hold the window by.
        let room = (width - 3 * caption - p(38) - p(48)).max(0);
        let tab = if tabs == 0 { 0 } else { (room / tabs as i32).min(p(228)) };
        l.tabs = (0..tabs as i32).map(|i| Rect { x: i * tab, y: 0, w: tab, h: strip }).collect();
        l.parts.push((Hit::Plus, Rect { x: tab * tabs as i32, y: 0, w: p(38), h: strip }));
        for (i, h) in [Hit::Min, Hit::Max, Hit::Close].into_iter().enumerate() {
            l.parts.push((h, Rect { x: width - (3 - i as i32) * caption, y: 0, w: caption, h: strip }));
        }
        let (h, y) = (p(32), strip + p(6));
        let mut x = p(6);
        for hit in [Hit::Back, Hit::Forward, Hit::Reload] {
            l.parts.push((hit, Rect { x, y, w: p(36), h }));
            x += p(36);
        }
        let menu = Rect { x: width - p(42), y, w: p(36), h };
        l.parts.push((Hit::Menu, menu));
        let mut right = menu.x;
        if width >= p(640) {
            right -= p(76);
            l.parts.push((Hit::Memory, Rect { x: right, y, w: p(76), h }));
        }
        x += p(6);
        l.field = Rect { x, y, w: (right - p(6) - x).max(p(80)), h };
        let star = Rect { x: l.field.x + l.field.w - p(34), y: y + 1, w: p(33), h: h - 2 };
        l.parts.push((Hit::Star, star));
        let zoom = if zoomed { p(44) } else { 0 };
        if zoomed {
            l.parts.push((Hit::Zoom, Rect { x: star.x - zoom, w: zoom, ..star }));
        }
        let line = p(20);
        l.edit = Rect { x: x + p(34), y: y + (h - line) / 2, w: (star.x - zoom - x - p(38)).max(0), h: line };
        l.chrome = strip + bar;
        if notice {
            l.notice = Rect { x: 0, y: l.chrome, w: width, h: p(36) };
            l.parts.push((Hit::CloseNotice, Rect { x: width - p(42), y: l.chrome, w: p(36), h: p(36) }));
            l.chrome += p(36);
        }
        // The start page: one column, or two side by side when there is room.
        let w = (width - 2 * p(48)).clamp(p(160), p(560));
        l.items = (0..items as i32).map(|i| Rect { x: l.field.x, y: l.chrome + p(84) + i * p(34), w, h: p(34) }).collect();
        l
    }

    pub fn close_of(&self, i: usize) -> Rect {
        let (t, p) = (self.tabs[i], |v| px(v, self.scale));
        Rect { x: t.x + t.w - p(30), y: p(7), w: p(24), h: p(24) }
    }

    pub fn hit(&self, x: i32, y: i32, active: usize) -> Hit {
        for (i, t) in self.tabs.iter().enumerate() {
            if t.has(x, y) {
                // On a narrow tab only the open one has a cross: no closing by mistake.
                let room = t.w >= px(76, self.scale) || (i == active && t.w >= px(44, self.scale));
                return if room && self.close_of(i).has(x, y) { Hit::CloseTab(i) } else { Hit::Tab(i) };
            }
        }
        if let Some((h, _)) = self.parts.iter().find(|(_, r)| r.has(x, y)) {
            return *h;
        }
        self.items.iter().position(|r| r.has(x, y)).map_or(Hit::None, Hit::Item)
    }
}

const fn rgb(v: u32) -> COLORREF {
    COLORREF((v & 0xff) << 16 | (v & 0xff00) | v >> 16)
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub strip: COLORREF,
    pub bar: COLORREF,
    pub field: COLORREF,
    pub ink: COLORREF,
    pub soft: COLORREF,
    pub line: COLORREF,
    pub hover: COLORREF,
    pub red: COLORREF,
}

const DARK: Theme = Theme { dark: true, strip: rgb(0x0a0a0a), bar: rgb(0x1c1b1a), field: rgb(0x0a0a0a), ink: rgb(0xf2f0eb), soft: rgb(0xa8a399), line: rgb(0x3a3834), hover: rgb(0x2e2c29), red: rgb(0xff5a3d) };
const LIGHT: Theme = Theme { dark: false, strip: rgb(0xd9d5cb), bar: rgb(0xf2f0eb), field: rgb(0xffffff), ink: rgb(0x0a0a0a), soft: rgb(0x57534c), line: rgb(0xbdb7a9), hover: rgb(0xe2ded5), red: rgb(0xd4200a) };
/// A private window is oxblood in both themes, so it is never mistaken for the other kind.
const PRIVATE: Theme = Theme { dark: true, strip: rgb(0x2a0703), bar: rgb(0x4a0d06), field: rgb(0x2a0703), ink: rgb(0xf2f0eb), soft: rgb(0xd9b3ac), line: rgb(0x7a2a20), hover: rgb(0x641609), red: rgb(0xff8a73) };

pub fn theme(private: bool, look: i32) -> Theme {
    match look {
        _ if private => return PRIVATE,
        1 => return LIGHT,
        2 => return DARK,
        _ => {}
    }
    let (mut light, mut size) = (1u32, 4u32);
    let _ = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as *mut _), Some(&mut size))
    };
    if light == 0 { DARK } else { LIGHT }
}

pub struct Fonts { pub text: HFONT, pub bold: HFONT, pub small: HFONT, pub title: HFONT, icon: HFONT, tiny: HFONT }

impl Fonts {
    pub fn new(scale: i32) -> Self {
        let make = |face: PCWSTR, size: i32, weight: i32| unsafe {
            CreateFontW(-px(size, scale), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face)
        };
        // Windows 10 has the same drawings under the older name.
        let icons = if std::path::Path::new("C:\\Windows\\Fonts\\SegoeIcons.ttf").exists() { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") };
        Fonts { text: make(w!("Segoe UI"), 14, 400), bold: make(w!("Segoe UI"), 14, 600), small: make(w!("Segoe UI"), 12, 400), title: make(w!("Segoe UI"), 26, 600), icon: make(icons, 14, 400), tiny: make(icons, 10, 400) }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.text, self.bold, self.small, self.title, self.icon, self.tiny] {
            let _ = unsafe { DeleteObject(f.into()) };
        }
    }
}

pub struct Icon(HBITMAP, i32);

impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

/// A site's picture at the size it is drawn; Windows' own decoders read it.
pub fn icon(png: &IStream, size: i32) -> Result<Icon> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = wic.CreateDecoderFromStream(png, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let scaled = wic.CreateBitmapScaler()?;
        scaled.Initialize(&frame, size as u32, size as u32, WICBitmapInterpolationModeFant)?;
        let bits = wic.CreateFormatConverter()?;
        bits.Initialize(&scaled, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut data = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut data, None, 0)?;
        let made = Icon(bitmap, size);
        bits.CopyPixels(std::ptr::null(), size as u32 * 4, std::slice::from_raw_parts_mut(data as *mut u8, (size * size * 4) as usize))?;
        Ok(made)
    }
}

pub struct TabLook<'a> { pub title: &'a str, pub icon: Option<&'a Icon>, pub resting: bool, pub audio: bool, pub muted: bool }

pub struct Look<'a> {
    pub layout: &'a Layout,
    pub theme: Theme,
    pub fonts: &'a Fonts,
    pub tabs: Vec<TabLook<'a>>,
    pub active: usize,
    pub hover: Hit,
    pub down: Hit,
    pub back: bool,
    pub forward: bool,
    /// 0 idle, 1 asked, 2 arriving.
    pub progress: u8,
    pub url: &'a str,
    /// The address is still on its way: nothing is promised about it.
    pub pending: bool,
    pub warn: bool,
    pub starred: bool,
    /// Percent; shown when it is not 100.
    pub zoom: i32,
    pub editing: bool,
    pub memory: &'a str,
    pub notice: &'a str,
    pub maximised: bool,
    pub focused: bool,
    pub private: bool,
    /// The start page's lines, when it shows: heading, then name and host of each.
    pub start: Option<&'a [(String, String)]>,
}

struct Pen<'a> { dc: HDC, look: &'a Look<'a> }

impl Pen<'_> {
    fn fill(&self, r: Rect, c: COLORREF) {
        unsafe {
            SetDCBrushColor(self.dc, c);
            FillRect(self.dc, &r.win(), HBRUSH(GetStockObject(DC_BRUSH).0));
        }
    }
    fn frame(&self, r: Rect, c: COLORREF, d: i32) {
        self.fill(Rect { h: d, ..r }, c);
        self.fill(Rect { y: r.y + r.h - d, h: d, ..r }, c);
        self.fill(Rect { w: d, ..r }, c);
        self.fill(Rect { x: r.x + r.w - d, w: d, ..r }, c);
    }
    fn text(&self, s: &str, r: Rect, font: HFONT, c: COLORREF, how: DRAW_TEXT_FORMAT) {
        let mut s: Vec<u16> = s.encode_utf16().take(300).collect();
        if s.is_empty() || r.w <= 0 {
            return;
        }
        unsafe {
            SelectObject(self.dc, font.into());
            SetTextColor(self.dc, c);
            DrawTextW(self.dc, &mut s, &mut r.win(), how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        }
    }
    fn glyph(&self, s: &str, r: Rect, c: COLORREF) {
        self.text(s, r, self.look.fonts.icon, c, DT_CENTER | DT_NOCLIP);
    }
    fn picture(&self, i: &Icon, x: i32, y: i32, faded: bool) {
        unsafe {
            let from = CreateCompatibleDC(Some(self.dc));
            let old = SelectObject(from, i.0.into());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: if faded { 110 } else { 255 }, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = AlphaBlend(self.dc, x, y, i.1, i.1, from, 0, 0, i.1, i.1, blend);
            SelectObject(from, old);
            let _ = DeleteDC(from);
        }
    }
}

pub fn draw(dc: HDC, height: i32, look: &Look) {
    unsafe { SetBkMode(dc, TRANSPARENT) };
    let (l, t, f) = (look.layout, look.theme, look.fonts);
    let p = |v| px(v, l.scale);
    let pen = Pen { dc, look };
    let lit = |h: Hit| look.hover == h;
    let starry = !look.url.is_empty() && !look.url.starts_with("haste://");
    let bar = Rect { x: 0, y: l.strip, w: l.width, h: p(44) };
    pen.fill(Rect { x: 0, y: 0, w: l.width, h: l.strip }, t.strip);
    pen.fill(bar, t.bar);

    for (i, (r, tab)) in l.tabs.iter().zip(&look.tabs).enumerate() {
        let on = i == look.active;
        let over = lit(Hit::Tab(i)) || lit(Hit::CloseTab(i));
        if on || over {
            pen.fill(*r, if on { t.bar } else { t.hover });
        } else if i + 1 != look.active {
            pen.fill(Rect { x: r.x + r.w - 1, y: p(11), w: 1, h: l.strip - p(22) }, t.line);
        }
        let ink = if on && look.focused { t.ink } else { t.soft };
        let narrow = r.w < p(76);
        let cross = if narrow { on && r.w >= p(44) } else { on || over };
        let size = p(16);
        let mut x = r.x + if narrow { ((r.w - size) / 2).max(p(2)) } else { p(12) };
        if !(narrow && cross) && r.w >= size {
            match tab.icon {
                Some(icon) => pen.picture(icon, x, (l.strip - size) / 2, tab.resting),
                None => pen.glyph(if tab.title == NEW_TAB { "\u{e710}" } else { "\u{e774}" }, Rect { x, y: 0, w: size, h: l.strip }, t.soft),
            }
        }
        if !narrow {
            x += size + p(8);
            let mut end = r.x + r.w - if cross { p(32) } else { p(8) };
            let mark = if tab.muted { "\u{e74f}" } else if tab.audio { "\u{e767}" } else if tab.resting { "\u{e708}" } else { "" };
            if !mark.is_empty() {
                end -= p(20);
                pen.text(mark, Rect { x: end, y: 0, w: p(20), h: l.strip }, f.tiny, ink, DT_CENTER);
            }
            pen.text(tab.title, Rect { x, y: 0, w: end - x, h: l.strip }, f.text, ink, DT_LEFT);
        }
        if cross {
            let c = l.close_of(i);
            if lit(Hit::CloseTab(i)) {
                pen.fill(c, if on { t.hover } else { t.line });
            }
            pen.text("\u{e711}", c, f.tiny, ink, DT_CENTER);
        }
    }

    for (h, r) in &l.parts {
        let (h, r) = (*h, *r);
        let enabled = match h { Hit::Back => look.back, Hit::Forward => look.forward, Hit::Star => starry, _ => true };
        let red = h == Hit::Close && lit(h);
        if enabled && lit(h) {
            pen.fill(r, if red { rgb(0xc42b1c) } else if look.down == h { t.line } else { t.hover });
        }
        let ink = if red { rgb(0xffffff) } else if !enabled { t.line } else { t.ink };
        let glyph = match h {
            Hit::Plus => "\u{e710}", Hit::Back => "\u{e72b}", Hit::Forward => "\u{e72a}",
            Hit::Reload => if look.progress > 0 { "\u{e711}" } else { "\u{e72c}" },
            Hit::Menu => "\u{e712}",
            _ => "",
        };
        pen.glyph(glyph, r, ink);
        let tiny = match h {
            Hit::Min => "\u{e921}", Hit::Max => if look.maximised { "\u{e923}" } else { "\u{e922}" }, Hit::Close => "\u{e8bb}",
            _ => "",
        };
        pen.text(tiny, r, f.tiny, ink, DT_CENTER);
        if h == Hit::Memory {
            pen.text(look.memory, r, f.small, t.soft, DT_CENTER);
        }
    }

    let field = l.field;
    pen.fill(field, t.field);
    pen.frame(field, if look.editing { t.red } else { t.line }, if look.editing { p(2) } else { 1 });
    let star = l.parts.iter().find(|(h, _)| *h == Hit::Star).map(|(_, r)| r.inset(p(2)));
    if let Some(r) = star.filter(|_| starry) {
        if lit(Hit::Star) {
            pen.fill(r, t.hover);
        }
        pen.glyph(if look.starred { "\u{e735}" } else { "\u{e734}" }, r, if look.starred { t.red } else { t.soft });
    }
    if let Some((_, r)) = l.parts.iter().find(|(h, _)| *h == Hit::Zoom) {
        let r = r.inset(p(2));
        if lit(Hit::Zoom) {
            pen.fill(r, t.hover);
        }
        pen.text(&format!("{}%", look.zoom), r, f.small, t.soft, DT_CENTER);
    }
    let safe = !look.pending && look.url.starts_with("https://") && !look.warn;
    let (glyph, c) = if look.editing || look.url.is_empty() { ("\u{e721}", t.soft) }
        else if look.pending { ("\u{e774}", t.soft) }
        else if safe { ("\u{e72e}", t.soft) }
        else if look.warn || look.url.starts_with("http://") && !matches!(rules::host(look.url), "localhost" | "127.0.0.1" | "::1") { ("\u{e7ba}", t.red) }
        else { ("\u{e7c3}", t.soft) };
    pen.glyph(glyph, Rect { x: field.x, y: field.y, w: p(34), h: field.h }, c);

    if look.progress > 0 {
        let w = if look.progress == 1 { l.width / 4 } else { l.width * 2 / 3 };
        pen.fill(Rect { x: 0, y: bar.y + bar.h - p(2), w, h: p(2) }, t.red);
    } else {
        pen.fill(Rect { x: 0, y: bar.y + bar.h - 1, w: l.width, h: 1 }, t.line);
    }

    if !look.notice.is_empty() {
        pen.fill(l.notice, t.ink);
        pen.text(look.notice, Rect { x: p(16), w: l.notice.w - p(64), ..l.notice }, f.text, t.bar, DT_LEFT);
        let x = Rect { x: l.width - p(42), w: p(36), ..l.notice };
        pen.text("\u{e711}", x, f.tiny, t.bar, DT_CENTER);
    }

    if height > l.chrome {
        pen.fill(Rect { x: 0, y: l.chrome, w: l.width, h: height - l.chrome }, t.bar);
        let Some(lines) = look.start else { return };
        let x = l.field.x;
        let title = if look.private { "Finestra privata" } else if lines.is_empty() { "Dove andiamo?" } else { "Riprendi da qui" };
        pen.text(title, Rect { x, y: l.chrome + p(32), w: l.width - x, h: p(40) }, f.title, t.ink, DT_LEFT);
        if lines.is_empty() {
            let why = if look.private { "Cronologia, cookie e dati dei siti spariscono quando la chiudi. I file scaricati restano." } else { "Scrivi un indirizzo o una ricerca. Con Ctrl+D salvi una pagina e la ritrovi qui." };
            pen.text(why, Rect { x, y: l.chrome + p(76), w: l.width - x - p(16), h: p(28) }, f.text, t.soft, DT_LEFT);
        }
        for (i, (r, (name, host))) in l.items.iter().zip(lines).enumerate() {
            if lit(Hit::Item(i)) {
                pen.fill(Rect { x: r.x - p(10), w: r.w + p(20), ..*r }, t.hover);
            }
            let side = (r.w / 3).min(p(190));
            pen.text(name, Rect { w: r.w - side - p(12), ..*r }, f.text, t.ink, DT_LEFT);
            pen.text(host, Rect { x: r.x + r.w - side, w: side, ..*r }, f.small, t.soft, DT_RIGHT);
        }
    }
}

pub const NEW_TAB: &str = "Nuova scheda";

/// What a tab is called.
pub fn title<'a>(title: &'a str, url: &'a str) -> &'a str {
    if !title.trim().is_empty() { title } else if url.is_empty() { NEW_TAB } else { rules::pretty(url) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_at_any_size() {
        for scale in [96, 120, 144, 192] {
            for width in [480, 700, 1366, 3840] {
                let w = px(width, scale);
                for n in [1, 2, 7, 60, 300] {
                    let l = Layout::new(w, scale, n, true, 4, true);
                    let min = l.parts.iter().find(|p| p.0 == Hit::Min).unwrap().1.x;
                    let plus = l.parts.iter().find(|p| p.0 == Hit::Plus).unwrap().1;
                    assert!(plus.x + plus.w + px(40, scale) <= min, "room to drag the window");
                    assert!(l.edit.w > px(40, scale) && l.field.x + l.field.w < w, "{width} {n}");
                    for (h, r) in &l.parts {
                        assert!(r.x >= 0 && r.x + r.w <= w, "{h:?}");
                        assert_eq!(l.hit(r.x + r.w / 2, r.y + r.h / 2, 0), *h, "{h:?} is under something");
                    }
                }
            }
        }
    }

    #[test]
    fn narrow_tabs_are_not_closed_by_accident() {
        let l = Layout::new(1000, 96, 14, false, 0, false);
        let c = l.close_of(5);
        assert_eq!(l.hit(c.x + 3, c.y + 3, 0), Hit::Tab(5));
        assert_eq!(l.hit(c.x + 3, c.y + 3, 5), Hit::CloseTab(5));
    }

    #[test]
    fn colours() {
        assert_eq!(rgb(0x112233).0, 0x332211);
        let lum = |c: COLORREF| {
            let f = |v: u32| { let v = v as f64 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
            0.2126 * f(c.0 & 255) + 0.7152 * f(c.0 >> 8 & 255) + 0.0722 * f(c.0 >> 16 & 255)
        };
        let ratio = |a, b| { let (a, b) = (lum(a), lum(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) };
        for t in [DARK, LIGHT, PRIVATE] {
            for back in [t.strip, t.bar, t.field, t.hover] {
                assert!(ratio(t.ink, back) >= 7.0);
                assert!(ratio(t.soft, back) >= 4.5, "{:x} on {:x}: {}", t.soft.0, back.0, ratio(t.soft, back));
            }
            assert!(ratio(t.red, t.field) >= 3.0 && ratio(t.red, t.bar) >= 3.0);
        }
    }
}
