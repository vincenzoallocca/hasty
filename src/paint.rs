//! Where everything in the window sits, and how it is drawn (plain GDI: no graphics device,
//! no toolkit, a few hundred kilobytes).

use crate::{motion::Motion, rules};
use windows::{
    core::{w, Result, BOOL, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::{Com::*, Registry::*},
        UI::{Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW}, WindowsAndMessaging::*},
    },
};

/// What the line under the bar offers for a page that is no more.
pub const ACT: &str = "Cerca una copia salvata";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { None, Tab(usize), CloseTab(usize), Plus, Back, Forward, Reload, Zoom, Lock, Field, Star, Shield, Memory, Menu, Act, CloseNotice, Item(usize), Min, Max, Close }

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
        right -= p(56);
        l.parts.push((Hit::Shield, Rect { x: right, y, w: p(56), h }));
        x += p(6);
        l.field = Rect { x, y, w: (right - p(6) - x).max(p(80)), h };
        let star = Rect { x: l.field.x + l.field.w - p(34), y: y + 1, w: p(33), h: h - 2 };
        l.parts.push((Hit::Star, star));
        let zoom = if zoomed { p(44) } else { 0 };
        if zoomed {
            l.parts.push((Hit::Zoom, Rect { x: star.x - zoom, w: zoom, ..star }));
        }
        l.parts.push((Hit::Lock, Rect { w: p(34), ..l.field }));
        // After what lies on it: the rest of the frame leads to the text.
        l.parts.push((Hit::Field, l.field));
        let line = p(20);
        l.edit = Rect { x: x + p(34), y: y + (h - line) / 2, w: (star.x - zoom - x - p(38)).max(0), h: line };
        l.chrome = strip + bar;
        if notice {
            l.notice = Rect { x: 0, y: l.chrome, w: width, h: p(36) };
            l.parts.push((Hit::CloseNotice, Rect { x: width - p(42), y: l.chrome, w: p(36), h: p(36) }));
            l.chrome += p(36);
        }
        // The start page: one column, or two side by side when there is room.
        let w = (width - l.field.x - p(16)).clamp(p(160), p(560));
        l.items = (0..items as i32).map(|i| Rect { x: l.field.x, y: l.chrome + p(84) + i * p(34), w, h: p(34) }).collect();
        l
    }

    /// The line under the bar offers something to do, beside its cross.
    pub fn offer(&mut self) {
        let (p, r) = (|v| px(v, self.scale), self.notice);
        let w = p(190).min(r.w / 2);
        self.parts.push((Hit::Act, Rect { x: r.w - p(48) - w, y: r.y + p(4), w, h: r.h - p(8) }));
    }

    pub fn close_of(&self, i: usize) -> Rect {
        let (t, p) = (self.tabs[i], |v| px(v, self.scale));
        Rect { x: t.x + t.w - p(30), y: p(7), w: p(24), h: p(24) }
    }

    /// On a narrow tab only the open one has a cross: no closing by mistake.
    pub fn crossed(&self, i: usize, active: usize) -> bool {
        let w = self.tabs[i].w;
        w >= px(76, self.scale) || (i == active && w >= px(44, self.scale))
    }

    /// The place of a part, if the window has it now.
    pub fn rect(&self, h: Hit) -> Option<Rect> {
        match h {
            Hit::Tab(i) => self.tabs.get(i).copied(),
            Hit::CloseTab(i) => (i < self.tabs.len()).then(|| self.close_of(i)),
            Hit::Item(i) => self.items.get(i).map(|r| Rect { x: r.x - px(10, self.scale), w: r.w + px(20, self.scale), ..*r }),
            _ => self.parts.iter().find(|p| p.0 == h).map(|p| p.1),
        }
    }

    pub fn hit(&self, x: i32, y: i32, active: usize) -> Hit {
        for (i, t) in self.tabs.iter().enumerate() {
            if t.has(x, y) {
                return if self.crossed(i, active) && self.close_of(i).has(x, y) { Hit::CloseTab(i) } else { Hit::Tab(i) };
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

#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// One of Windows' contrast themes: only the system's own colours.
    pub contrast: bool,
    pub strip: COLORREF,
    pub bar: COLORREF,
    pub field: COLORREF,
    pub ink: COLORREF,
    pub soft: COLORREF,
    pub line: COLORREF,
    pub hover: COLORREF,
    /// Behind a part held down, or a cross pointed at.
    pub press: COLORREF,
    /// Text and icons on `hover` and `press`.
    pub over: COLORREF,
    /// The icon of a button that cannot be used now.
    pub off: COLORREF,
    pub red: COLORREF,
}

/// `a` on its way to `b`: 0 is still `a`, 1 is `b`.
fn mix(a: COLORREF, b: COLORREF, part: f32) -> COLORREF {
    let one = |s: u32| { let (a, b) = ((a.0 >> s & 255) as f32, (b.0 >> s & 255) as f32); ((a + (b - a) * part).round() as u32) << s };
    COLORREF(one(0) | one(8) | one(16))
}

const DARK: Theme = Theme { dark: true, contrast: false, strip: rgb(0x0a0a0a), bar: rgb(0x1c1b1a), field: rgb(0x0a0a0a), ink: rgb(0xf2f0eb), soft: rgb(0xa8a399), line: rgb(0x3a3834), hover: rgb(0x2e2c29), press: rgb(0x3a3834), over: rgb(0xf2f0eb), off: rgb(0x3a3834), red: rgb(0xff5a3d) };
const LIGHT: Theme = Theme { dark: false, contrast: false, strip: rgb(0xd9d5cb), bar: rgb(0xf2f0eb), field: rgb(0xffffff), ink: rgb(0x0a0a0a), soft: rgb(0x57534c), line: rgb(0xbdb7a9), hover: rgb(0xe2ded5), press: rgb(0xbdb7a9), over: rgb(0x0a0a0a), off: rgb(0xbdb7a9), red: rgb(0xd4200a) };
/// A private window is oxblood in both themes, so it is never mistaken for the other kind.
const PRIVATE: Theme = Theme { dark: true, contrast: false, strip: rgb(0x2a0703), bar: rgb(0x4a0d06), field: rgb(0x2a0703), ink: rgb(0xf2f0eb), soft: rgb(0xd9b3ac), line: rgb(0x7a2a20), hover: rgb(0x641609), press: rgb(0x7a2a20), over: rgb(0xf2f0eb), off: rgb(0x7a2a20), red: rgb(0xff8a73) };

/// A contrast theme has eight colours chosen by its user, and nothing else may be drawn.
fn system(c: impl Fn(SYS_COLOR_INDEX) -> COLORREF) -> Theme {
    let (back, ink, pick, over) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT));
    Theme { dark: back.0 >> 8 & 255 < 128, contrast: true, strip: back, bar: back, field: back, ink, soft: ink, line: ink, hover: pick, press: pick, over, off: c(COLOR_GRAYTEXT), red: pick }
}

/// How much larger than usual Windows is asked to write, in hundredths.
pub fn text_size() -> i32 {
    let (mut v, mut size) = (100u32, 4u32);
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Accessibility"), w!("TextScaleFactor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut size)) };
    v.clamp(100, 225) as i32
}

/// Windows was asked for no animations.
pub fn still() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), Default::default()) };
    !on.as_bool()
}

pub fn theme(private: bool, look: i32) -> Theme {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let asked = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as *mut _), Default::default()) };
    if asked.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return system(|i| COLORREF(unsafe { GetSysColor(i) }));
    }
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
        let draw = |face: PCWSTR, size: i32, weight: i32, how: FONT_QUALITY| unsafe {
            CreateFontW(-px(size, scale), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, how, 0, face)
        };
        let make = |face, size, weight| draw(face, size, weight, CLEARTYPE_QUALITY);
        // ClearType's coloured edges make a thin cross look red, and red means something here.
        let sign = |face, size| draw(face, size, 400, ANTIALIASED_QUALITY);
        // Windows 10 has the same drawings under the older name.
        let icons = if std::path::Path::new("C:\\Windows\\Fonts\\SegoeIcons.ttf").exists() { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") };
        Fonts { text: make(w!("Segoe UI"), 14, 400), bold: make(w!("Segoe UI"), 14, 600), small: make(w!("Segoe UI"), 12, 400), title: make(w!("Segoe UI"), 26, 600), icon: sign(icons, 14), tiny: sign(icons, 10) }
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

pub struct TabLook<'a> { pub id: u32, pub title: &'a str, pub icon: Option<&'a Icon>, pub resting: bool, pub audio: bool, pub muted: bool }

pub struct Look<'a> {
    pub layout: &'a Layout,
    pub theme: Theme,
    pub fonts: &'a Fonts,
    pub tabs: Vec<TabLook<'a>>,
    pub active: usize,
    pub hover: Hit,
    pub down: Hit,
    /// The part that has the keyboard.
    pub ring: Hit,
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
    /// How many requests of this page were refused; nothing when the blocker is off for it.
    pub refused: Option<u32>,
    pub editing: bool,
    pub memory: &'a str,
    pub notice: &'a str,
    pub maximised: bool,
    pub focused: bool,
    pub private: bool,
    /// The start page's lines, when it shows: heading, then name and host of each.
    pub start: Option<&'a [(String, String)]>,
}

impl Look<'_> {
    /// Whether a button does anything now.
    pub fn enabled(&self, h: Hit) -> bool {
        match h {
            Hit::Back => self.back,
            Hit::Forward => self.forward,
            Hit::Star => !self.url.is_empty() && !self.url.starts_with("hasty://"),
            _ => true,
        }
    }

    /// The start page's heading, and what is under it when there is nothing to list.
    pub fn greeting(&self) -> (&'static str, &'static str) {
        if self.private { ("Finestra privata", "Cronologia, cookie e dati dei siti spariscono quando la chiudi. I file scaricati restano.") }
        else if self.start.is_none_or(|l| l.is_empty()) { ("Dove andiamo?", "Scrivi un indirizzo o una ricerca. Con Ctrl+D salvi una pagina e la ritrovi qui.") }
        else { ("Riprendi da qui", "") }
    }

    /// What can be said of the address: the picture, whether it warns, and the words.
    pub fn lock(&self) -> (&'static str, bool, &'static str) {
        let local = matches!(rules::host(self.url), "localhost" | "127.0.0.1" | "::1");
        if self.editing || self.url.is_empty() { ("\u{e721}", false, "") }
        else if self.warn { ("\u{e7ba}", true, "Attenzione: il sito non riesce a dimostrare chi è") }
        else if self.pending { ("\u{e774}", false, "Pagina non caricata") }
        else if self.url.starts_with("https://") { ("\u{e72e}", false, "Connessione protetta") }
        else if self.url.starts_with("http://") && !local { ("\u{e7ba}", true, "Attenzione: connessione non protetta") }
        else { ("\u{e7c3}", false, "Pagina di questo computer") }
    }
}

struct Pen<'a> { dc: HDC, look: &'a Look<'a>, motion: &'a Motion }

impl Pen<'_> {
    /// Whether any of it is on the sheet being drawn.
    fn seen(&self, r: Rect) -> bool {
        unsafe { RectVisible(self.dc, &r.win()) }.as_bool()
    }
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
    /// On more lines when one is not enough, from the top; gives the height it takes.
    fn lines(&self, s: &str, r: Rect, font: HFONT, c: COLORREF, how: DRAW_TEXT_FORMAT) -> i32 {
        let mut s: Vec<u16> = s.encode_utf16().take(300).collect();
        if s.is_empty() || r.w <= 0 {
            return 0;
        }
        unsafe {
            SelectObject(self.dc, font.into());
            SetTextColor(self.dc, c);
            DrawTextW(self.dc, &mut s, &mut r.win(), how | DT_WORDBREAK | DT_NOPREFIX)
        }
    }
    /// Drawn twice: smoothed, the slanted lines of a small cross are too pale to be seen in one pass.
    fn tiny(&self, sign: &str, r: Rect, ink: COLORREF) {
        for _ in 0..2 {
            self.text(sign, r, self.look.fonts.tiny, ink, DT_CENTER);
        }
    }
    fn glyph(&self, s: &str, r: Rect, c: COLORREF) {
        self.text(s, r, self.look.fonts.icon, c, DT_CENTER | DT_NOCLIP);
    }
    /// `size` differs from the picture's own only until the site sends it again, after a change of screen.
    fn picture(&self, i: &Icon, x: i32, y: i32, size: i32, faded: bool) {
        unsafe {
            let from = CreateCompatibleDC(Some(self.dc));
            let old = SelectObject(from, i.0.into());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: if faded { 110 } else { 255 }, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = AlphaBlend(self.dc, x, y, size, size, from, 0, 0, i.1, i.1, blend);
            SelectObject(from, old);
            let _ = DeleteDC(from);
        }
    }
}

pub fn draw(dc: HDC, height: i32, look: &Look, motion: &Motion) {
    unsafe { SetBkMode(dc, TRANSPARENT) };
    let (l, t, f) = (&motion.seen(look.layout), look.theme, look.fonts);
    let p = |v| px(v, l.scale);
    let pen = Pen { dc, look, motion };
    let lit = |h: Hit| look.hover == h;
    let starry = look.enabled(Hit::Star);
    let bar = Rect { x: 0, y: l.strip, w: l.width, h: p(44) };
    pen.fill(Rect { x: 0, y: 0, w: l.width, h: l.strip }, t.strip);
    pen.fill(bar, t.bar);

    // The open one last: while they move it goes over the others.
    let order = (0..l.tabs.len().min(look.tabs.len())).filter(|i| *i != look.active).chain([look.active]);
    for i in order {
        let (Some(r), Some(tab)) = (l.tabs.get(i), look.tabs.get(i)) else { continue };
        if !pen.seen(*r) {
            continue;
        }
        let on = i == look.active;
        let glow = motion.glow(Hit::Tab(i));
        let back = if !on { if t.contrast { t.strip } else { mix(t.strip, t.hover, glow) } } else if t.contrast { t.hover } else { t.bar };
        pen.fill(*r, back);
        let over = lit(Hit::Tab(i)) || lit(Hit::CloseTab(i));
        if over && !on && t.contrast {
            // Filled, it would look like the open one.
            pen.frame(*r, t.hover, p(2));
        } else if !on && i + 1 != look.active {
            pen.fill(Rect { x: r.x + r.w - 1, y: p(11), w: 1, h: l.strip - p(22) }, mix(t.line, back, glow));
        }
        let ink = if on && t.contrast { t.over } else if on && look.focused { t.ink } else { t.soft };
        let narrow = r.w < p(76);
        let cross = if narrow { on && r.w >= p(44) } else { on || over };
        let size = p(16);
        let mut x = r.x + if narrow { ((r.w - size) / 2).max(p(2)) } else { p(12) };
        if !(narrow && cross) && r.w >= size {
            match tab.icon {
                Some(icon) => pen.picture(icon, x, (l.strip - size) / 2, size, tab.resting),
                None => pen.glyph(if tab.title == NEW_TAB { "\u{e710}" } else { "\u{e774}" }, Rect { x, y: 0, w: size, h: l.strip }, if on && t.contrast { ink } else { t.soft }),
            }
        }
        if !narrow {
            x += size + p(8);
            let mut end = r.x + r.w - if cross { p(32) } else { p(8) };
            let mark = if tab.muted { "\u{e74f}" } else if tab.audio { "\u{e767}" } else if tab.resting { "\u{e708}" } else { "" };
            if !mark.is_empty() {
                end -= p(20);
                pen.tiny(mark, Rect { x: end, y: 0, w: p(20), h: l.strip }, ink);
            }
            pen.text(tab.title, Rect { x, y: 0, w: end - x, h: l.strip }, f.text, ink, DT_LEFT);
        }
        if cross {
            let c = l.close_of(i);
            let hot = lit(Hit::CloseTab(i));
            let to = if t.contrast { t.bar } else if on { t.hover } else { t.press };
            pen.fill(c, mix(back, to, motion.glow(Hit::CloseTab(i))));
            pen.tiny("\u{e711}", c, if hot && t.contrast { t.ink } else if on { ink } else { mix(back, ink, glow) });
        }
    }

    for (h, r) in &l.parts {
        let (h, r) = (*h, *r);
        if matches!(h, Hit::Lock | Hit::Field | Hit::Star | Hit::Zoom | Hit::Act | Hit::CloseNotice) || !pen.seen(r) {
            continue;
        }
        let hot = look.enabled(h) && lit(h);
        let glow = if look.enabled(h) { motion.glow(h) } else { 0.0 };
        let red = h == Hit::Close && !t.contrast;
        if glow > 0.0 {
            let back = if r.y < l.strip { t.strip } else { t.bar };
            pen.fill(r, mix(back, if red { rgb(0xc42b1c) } else if look.down == h { t.press } else { t.hover }, glow));
        }
        let ink = if red { mix(t.ink, rgb(0xffffff), glow) } else if hot { t.over } else if !look.enabled(h) { t.off } else { t.ink };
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
        pen.tiny(tiny, r, ink);
        if h == Hit::Shield {
            let ink = mix(t.soft, t.over, glow);
            let (sign, side) = (Rect { x: r.x + p(4), w: p(22), ..r }, Rect { x: r.x + p(27), w: r.w - p(29), ..r });
            pen.glyph("\u{ea18}", sign, ink);
            match look.refused {
                Some(0) => {}
                Some(n) => pen.text(&if n > 999 { "999".to_string() } else { n.to_string() }, side, f.small, ink, DT_LEFT),
                None => pen.tiny("\u{e711}", Rect { w: p(16), ..side }, ink),
            }
        }
        if h == Hit::Memory {
            pen.text(look.memory, r, f.small, mix(t.soft, t.over, glow), DT_CENTER);
        }
    }

    let field = l.field;
    pen.fill(field, t.field);
    pen.frame(field, mix(t.field, t.red, motion.edge), if motion.edge > 0.0 { p(2) } else { 0 });
    pen.frame(field, mix(t.line, t.red, motion.edge), 1);
    let star = l.parts.iter().find(|(h, _)| *h == Hit::Star).map(|(_, r)| r.inset(p(2)));
    if let Some(r) = star.filter(|_| starry) {
        pen.fill(r, mix(t.field, t.hover, motion.glow(Hit::Star)));
        let c = if lit(Hit::Star) && t.contrast { t.over } else if look.starred { t.red } else { t.soft };
        pen.glyph(if look.starred { "\u{e735}" } else { "\u{e734}" }, r, c);
    }
    if let Some((_, r)) = l.parts.iter().find(|(h, _)| *h == Hit::Zoom) {
        let r = r.inset(p(2));
        pen.fill(r, mix(t.field, t.hover, motion.glow(Hit::Zoom)));
        pen.text(&format!("{}%", look.zoom), r, f.small, t.soft, DT_CENTER);
    }
    let (glyph, warns, _) = look.lock();
    pen.glyph(glyph, Rect { x: field.x, y: field.y, w: p(34), h: field.h }, if warns { t.red } else { t.soft });

    pen.fill(Rect { x: 0, y: bar.y + bar.h - 1, w: l.width, h: 1 }, t.line);
    let (far, strong) = motion.line;
    if strong > 0.0 {
        let w = (l.width as f32 * far).round() as i32;
        pen.fill(Rect { x: 0, y: bar.y + bar.h - p(2), w, h: p(2) }, mix(t.bar, t.red, strong));
        pen.fill(Rect { x: 0, y: bar.y + bar.h - 1, w, h: 1 }, mix(t.line, t.red, strong));
    }

    if !look.notice.is_empty() && pen.seen(l.notice) {
        pen.fill(l.notice, t.ink);
        let act = l.rect(Hit::Act);
        let r = Rect { x: p(16), w: act.map_or(l.notice.w - p(48), |a| a.x) - p(16), ..l.notice };
        if pen.lines(look.notice, r, f.text, t.bar, DT_CALCRECT) <= p(24) {
            pen.text(look.notice, r, f.text, t.bar, DT_LEFT);
        } else {
            // Too long for one line: smaller, on two.
            let h = pen.lines(look.notice, r, f.small, t.bar, DT_CALCRECT).min(r.h);
            pen.lines(look.notice, Rect { y: r.y + (r.h - h) / 2, h, ..r }, f.small, t.bar, DT_END_ELLIPSIS);
        }
        let x = Rect { x: l.width - p(42), w: p(36), ..l.notice };
        pen.tiny("\u{e711}", x, t.bar);
        if let Some(a) = act {
            let hot = lit(Hit::Act);
            pen.fill(a, t.bar);
            pen.fill(a.inset(p(1)), if hot { t.bar } else { t.ink });
            pen.text(ACT, a.inset(p(4)), f.text, if hot { t.ink } else { t.bar }, DT_CENTER);
        }
    }

    if height > l.chrome && pen.seen(Rect { x: 0, y: l.chrome, w: l.width, h: height - l.chrome }) {
        start(&pen, height);
    }
    if let Some(r) = l.rect(look.ring) {
        // Two colours, so that one of them stands out on whatever is under it.
        pen.frame(r, t.red, p(2));
        pen.frame(r.inset(p(2)), t.bar, p(1));
    }
}

/// The start page, or the empty space where a page is about to be.
fn start(pen: &Pen, height: i32) {
    let look = pen.look;
    let (l, t, f) = (look.layout, look.theme, look.fonts);
    let p = |v| px(v, l.scale);
    pen.fill(Rect { x: 0, y: l.chrome, w: l.width, h: height - l.chrome }, t.bar);
    let Some(lines) = look.start else { return };
    let x = l.field.x;
    let (title, why) = look.greeting();
    pen.text(title, Rect { x, y: l.chrome + p(32), w: l.width - x, h: p(40) }, f.title, t.ink, DT_LEFT);
    if lines.is_empty() {
        pen.lines(why, Rect { x, y: l.chrome + p(80), w: (l.width - x - p(16)).min(p(560)), h: p(80) }, f.text, t.soft, DT_LEFT);
    }
    for (i, (r, (name, host))) in l.items.iter().zip(lines).enumerate() {
        if !pen.seen(*r) {
            continue;
        }
        let hot = look.hover == Hit::Item(i);
        let glow = pen.motion.glow(Hit::Item(i));
        if glow > 0.0 {
            pen.fill(Rect { x: r.x - p(10), w: r.w + p(20), ..*r }, mix(t.bar, t.hover, glow));
        }
        let side = (r.w / 3).min(p(190));
        pen.text(name, Rect { w: r.w - side - p(12), ..*r }, f.text, if hot { t.over } else { t.ink }, DT_LEFT);
        pen.text(host, Rect { x: r.x + r.w - side, w: side, ..*r }, f.small, mix(t.soft, t.over, glow), DT_RIGHT);
    }
}

pub const NEW_TAB: &str = "Nuova scheda";

/// What a tab is called.
pub fn title<'a>(title: &'a str, url: &'a str) -> &'a str {
    if !title.trim().is_empty() { title } else if url.is_empty() { NEW_TAB } else { rules::pretty(url) }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const WIDTHS: [i32; 5] = [480, 639, 700, 1366, 3840];
    /// 100% to 200%, then the largest text Windows offers on a 200% screen.
    const SCALES: [i32; 5] = [96, 120, 144, 192, 432];

    /// A window with three tabs, the last one open on the start page, and a notice.
    pub fn sample<R>(width: i32, scale: i32, change: impl FnOnce(&mut Look), f: impl FnOnce(&Look) -> R) -> R {
        let (layout, fonts) = (Layout::new(px(width, scale), scale, 3, true, 1, true), Fonts::new(scale));
        let start = [("HASTE Collective".to_string(), "haste.it".to_string())];
        let tabs = [("Posta in arrivo", 7), ("Una radio dal titolo molto lungo, che non ci sta", 9), (NEW_TAB, 4)];
        let mut look = Look {
            layout: &layout, theme: DARK, fonts: &fonts, tabs: tabs.map(|(title, id)| TabLook { id, title, icon: None, resting: false, audio: false, muted: false }).into(),
            active: 2, hover: Hit::None, down: Hit::None, ring: Hit::None, back: false, forward: true, progress: 0, url: "", pending: false, warn: false, zoom: 110, refused: Some(12), starred: false, editing: false,
            memory: "1234 MB", notice: "Preferiti aggiunti: 3.", maximised: false, focused: true, private: false, start: Some(&start),
        };
        change(&mut look);
        f(&look)
    }

    /// The colours of two of Windows' own contrast themes: hcblack.theme and hcwhite.theme.
    fn contrast(light: bool) -> Theme {
        system(|i| rgb(match (i, light) {
            (COLOR_WINDOW, false) => 0x202020, (COLOR_WINDOWTEXT, false) => 0xffffff, (COLOR_HIGHLIGHT, false) => 0x8ee3f0, (COLOR_HIGHLIGHTTEXT, false) => 0x263b50, (_, false) => 0xa6a6a6,
            (COLOR_WINDOW, _) => 0xfffaef, (COLOR_WINDOWTEXT, _) => 0x3d3d3d, (COLOR_HIGHLIGHT, _) => 0x903909, (COLOR_HIGHLIGHTTEXT, _) => 0xfff5e3, _ => 0x676767,
        }))
    }

    /// Draws the window at each scale and in each theme. With HASTY_PICTURES=<folder> the pictures stay there, to be looked at.
    #[test]
    fn pictures() {
        let save = std::env::var("HASTY_PICTURES").ok();
        let mut shots: Vec<(String, i32, i32, Theme, Hit)> = [96, 120, 144, 192].map(|s| (format!("scala-{}", s * 100 / 96), 700, s, DARK, Hit::Tab(1))).into();
        for (name, theme) in [("chiaro", LIGHT), ("privata", PRIVATE), ("contrasto-scuro", contrast(false)), ("contrasto-chiaro", contrast(true))] {
            for (n, ring) in [Hit::Tab(2), Hit::Tab(0), Hit::Menu, Hit::CloseNotice, Hit::Item(0)].into_iter().enumerate() {
                shots.push((format!("{name}-{n}"), 700, 96, theme, ring));
            }
        }
        shots.push(("testo-225".into(), 700, 216, LIGHT, Hit::Reload));
        for (name, width, scale, theme, ring) in shots {
            let (w, h) = (px(width, scale), px(260, scale));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            unsafe {
                let (dc, mut data) = (CreateCompatibleDC(None), std::ptr::null_mut());
                let sheet = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut data, None, 0).unwrap();
                SelectObject(dc, sheet.into());
                sample(width, scale, |l| {
                    (l.theme, l.ring, l.hover) = (theme, ring, Hit::Tab(1));
                    (l.tabs[0].resting, l.tabs[1].audio) = (true, true);
                }, |look| {
                    let (mut motion, ids) = (Motion::default(), look.tabs.iter().map(|t| t.id).collect::<Vec<_>>());
                    motion.step(0.0, &crate::motion::Goal { layout: look.layout, tabs: &ids, active: look.active, hover: look.hover, progress: 0, editing: false, held: None, still: true });
                    draw(dc, h, look, &motion)
                });
                let _ = GdiFlush();
                let bytes = std::slice::from_raw_parts(data as *const u8, (w * h * 4) as usize);
                let at = sample(width, scale, |_| {}, |l| l.layout.rect(ring)).unwrap();
                let i = ((at.y * w + at.x + 1) * 4) as usize;
                assert_eq!([bytes[i + 2], bytes[i + 1], bytes[i]].map(u32::from), [theme.red.0 & 255, theme.red.0 >> 8 & 255, theme.red.0 >> 16], "{name}: no ring");
                if let Some(dir) = &save {
                    let mut file = [b"BM".as_slice(), &(54 + bytes.len() as u32).to_le_bytes(), &[0; 4], &54u32.to_le_bytes()].concat();
                    file.extend_from_slice(std::slice::from_raw_parts(&info.bmiHeader as *const _ as *const u8, 40));
                    file.extend_from_slice(bytes);
                    std::fs::write(format!("{dir}/{name}.bmp"), file).unwrap();
                }
                let _ = DeleteDC(dc);
                let _ = DeleteObject(sheet.into());
            }
        }
    }

    #[test]
    fn nothing_is_cut_or_covered_at_any_scale() {
        for scale in SCALES {
            let fonts = Fonts::new(scale);
            let tall = |f: HFONT| unsafe {
                let (dc, mut m) = (CreateCompatibleDC(None), TEXTMETRICW::default());
                SelectObject(dc, f.into());
                let _ = GetTextMetricsW(dc, &mut m);
                let _ = DeleteDC(dc);
                m.tmHeight
            };
            for width in WIDTHS {
                let l = Layout::new(px(width, scale), scale, 5, true, 3, true);
                assert!(tall(fonts.text) <= l.edit.h && tall(fonts.text) <= l.strip && tall(fonts.title) <= px(40, scale) && tall(fonts.small) <= l.items[0].h, "{scale}");
                let least = px(24, scale);
                for (h, r) in &l.parts {
                    assert!(r.w >= least && r.h >= least, "{h:?} is {}x{} at {scale}", r.w, r.h);
                }
                assert!(l.tabs.iter().chain(&l.items).all(|r| r.w >= least && r.h >= least) && l.close_of(0).w >= least);
                // The star, the zoom and the lock lie on the field; nothing else may touch.
                let all: Vec<_> = l.parts.iter().filter(|p| !matches!(p.0, Hit::Star | Hit::Zoom | Hit::Lock)).map(|p| p.1).chain(l.tabs.iter().copied()).chain(l.items.iter().copied()).collect();
                for (i, a) in all.iter().enumerate() {
                    for b in &all[i + 1..] {
                        assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?} at {scale}");
                    }
                }
                let [star, zoom, lock] = [Hit::Star, Hit::Zoom, Hit::Lock].map(|h| l.rect(h).unwrap());
                assert!(lock.x + lock.w <= l.edit.x && l.edit.x + l.edit.w <= zoom.x && zoom.x + zoom.w <= star.x && star.x + star.w <= l.field.x + l.field.w);
            }
        }
    }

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
                    assert!(l.items.iter().all(|r| r.x + r.w < w), "the start page's list is cut at {width}");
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
            // The cross of a tab pointed at, and the star of a saved page.
            assert!(ratio(t.soft, t.press) >= 3.0 && ratio(t.over, t.press) >= 4.5 && ratio(t.over, t.hover) >= 4.5 && ratio(t.red, t.hover) >= 3.0);
        }
        // The ring is drawn in two colours: on anything it may lie on, one of them is seen.
        for t in [DARK, LIGHT, PRIVATE, contrast(false), contrast(true)] {
            for back in [t.strip, t.bar, t.field, t.hover, t.ink] {
                assert!(ratio(t.red, back).max(ratio(t.bar, back)) >= 3.0, "{:x}", back.0);
            }
        }
    }
}
