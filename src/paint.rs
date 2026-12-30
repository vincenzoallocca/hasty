//! Where everything in the window sits, and how it is drawn (plain GDI: no graphics device,
//! no toolkit, a few hundred kilobytes).

use crate::{motion::Motion, rules, tone::{self, over, Colours, Tone}};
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
    /// The start page's card, as high as what it holds.
    pub start: Rect,
    pub items: Vec<Rect>,
}

/// How round an island is, and how far one stands from the next.
const ROUND: i32 = 13;
const GAP: i32 = 4;

pub fn px(v: i32, scale: i32) -> i32 {
    (v * scale + 48) / 96
}

impl Layout {
    pub fn new(width: i32, scale: i32, tabs: usize, notice: bool, items: usize, zoomed: bool) -> Self {
        let p = |v| px(v, scale);
        let (strip, bar, gap) = (p(40), p(40), p(GAP));
        let mut l = Layout { scale, width, strip, ..Default::default() };
        let caption = p(46);
        // Always some bare strip left to hold the window by.
        let room = (width - 3 * caption - p(40) - p(48)).max(0);
        let tab = if tabs == 0 { 0 } else { (room / tabs as i32).min(p(228)) };
        l.tabs = (0..tabs as i32).map(|i| Rect { x: i * tab, y: 0, w: tab, h: strip }).collect();
        l.parts.push((Hit::Plus, Rect { x: tab * tabs as i32, y: 0, w: p(40), h: strip }));
        for (i, h) in [Hit::Min, Hit::Max, Hit::Close].into_iter().enumerate() {
            l.parts.push((h, Rect { x: width - (3 - i as i32) * caption, y: 0, w: caption, h: strip }));
        }
        let (h, y, side) = (bar - gap, strip, p(36));
        let mut x = gap;
        for hit in [Hit::Back, Hit::Forward, Hit::Reload] {
            l.parts.push((hit, Rect { x, y, w: side, h }));
            x += side;
        }
        let mut right = width - gap;
        for (hit, w) in [(Hit::Menu, side), (Hit::Memory, if width >= p(640) { p(76) } else { 0 }), (Hit::Shield, p(56))] {
            right -= w;
            if w > 0 {
                l.parts.push((hit, Rect { x: right, y, w, h }));
            }
        }
        x += gap;
        l.field = Rect { x, y, w: (right - gap - x).max(p(80)), h };
        let star = Rect { x: l.field.x + l.field.w - side, w: side, ..l.field };
        l.parts.push((Hit::Star, star));
        let zoom = if zoomed { p(48) } else { 0 };
        if zoomed {
            l.parts.push((Hit::Zoom, Rect { x: star.x - zoom, w: zoom, ..star }));
        }
        l.parts.push((Hit::Lock, Rect { w: side, ..l.field }));
        // After what lies on it: the rest of the frame leads to the text.
        l.parts.push((Hit::Field, l.field));
        let line = p(20);
        l.edit = Rect { x: x + side, y: y + (h - line) / 2, w: (star.x - zoom - x - side - gap).max(0), h: line };
        l.chrome = strip + bar;
        if notice {
            l.notice = Rect { x: gap, y: l.chrome, w: width - 2 * gap, h: p(34) };
            l.parts.push((Hit::CloseNotice, Rect { x: width - gap - p(34), y: l.chrome, w: p(34), h: p(34) }));
            l.chrome += p(34) + gap;
        }
        // The start page: the rows of one card, which stands under its heading.
        let w = (width - x - p(16)).clamp(p(160), p(560));
        l.start = Rect { x: x.max((width - w) / 2), y: l.chrome + p(84), w, h: 0 };
        l.items = (0..items as i32).map(|i| Rect { x: l.start.x + p(6), y: l.chrome + p(90) + i * p(40), w: w - p(12), h: p(40) }).collect();
        l
    }

    /// The line under the bar offers something to do, beside its cross.
    pub fn offer(&mut self) {
        let (p, r) = (|v| px(v, self.scale), self.notice);
        let w = p(190).min(r.w / 2);
        self.parts.push((Hit::Act, Rect { x: r.x + r.w - p(34) - w, y: r.y + p(GAP), w, h: r.h - 2 * p(GAP) }));
    }

    pub fn close_of(&self, i: usize) -> Rect {
        let (t, p) = (self.tabs[i], |v| px(v, self.scale));
        Rect { x: t.x + t.w - p(28), y: (self.strip - p(24)) / 2, w: p(24), h: p(24) }
    }

    /// What is drawn of a part, and how round: less than what can be clicked, which leaves no gaps.
    fn shape(&self, h: Hit) -> Option<(Rect, i32)> {
        let (r, p) = (self.rect(h)?, |v| px(v, self.scale));
        Some(match h {
            Hit::Tab(_) => {
                let gap = p(GAP).min(r.w / 4);
                (Rect { x: r.x + gap, y: p(GAP), w: r.w - gap, h: r.h - 2 * p(GAP) }, p(ROUND))
            }
            Hit::Min | Hit::Max | Hit::Close => (r, 0),
            Hit::Field => (r, p(ROUND)),
            Hit::Item(_) => (r, p(12)),
            Hit::CloseTab(_) | Hit::Act => (r, r.h / 2),
            // Clear of the island's own corners.
            _ => { let r = r.inset(p(if h == Hit::Plus { 4 } else { 5 })); (r, r.h / 2) }
        })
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
            Hit::Item(i) => self.items.get(i).copied(),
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
    /// What the islands lie on: the window's ground, and the own pages'.
    pub bar: COLORREF,
    /// An island.
    pub panel: COLORREF,
    /// The address.
    pub field: COLORREF,
    /// What stands on an island.
    pub pill: COLORREF,
    pub ink: COLORREF,
    pub soft: COLORREF,
    /// An island's edge: `rim` above, where the light falls, and `line` below.
    pub rim: COLORREF,
    pub line: COLORREF,
    pub hover: COLORREF,
    /// Behind a part held down, or a cross pointed at.
    pub press: COLORREF,
    /// Text and icons on `hover` and `press`.
    pub over: COLORREF,
    /// The icon of a button that cannot be used now.
    pub off: COLORREF,
    /// What is open, being edited, on its way or kept; `on` is what is written over it.
    pub accent: COLORREF,
    pub on: COLORREF,
    pub warn: COLORREF,
}

/// `a` on its way to `b`: 0 is still `a`, 1 is `b`.
fn mix(a: COLORREF, b: COLORREF, part: f32) -> COLORREF {
    COLORREF(over(a.0, b.0, part))
}

/// The colour of row `y` of `h` between two.
fn shade([above, below]: [COLORREF; 2], y: i32, h: i32) -> COLORREF {
    if above == below { above } else { mix(above, below, y as f32 / (h - 1) as f32) }
}

const fn dress(dark: bool, c: Colours) -> Theme {
    Theme { dark, contrast: false, bar: rgb(c.board), panel: rgb(c.panel), field: rgb(c.pill), pill: rgb(c.pill), ink: rgb(c.ink), soft: rgb(c.soft), rim: rgb(c.rim), line: rgb(c.line), hover: rgb(c.hover), press: rgb(c.press), over: rgb(c.ink), off: rgb(c.off), accent: rgb(c.accent), on: rgb(c.on_accent), warn: rgb(c.warn) }
}

fn common(tone: Tone, dark: bool) -> Theme {
    let t = dress(dark, tone.colours(dark));
    // On a light board a darker field would be lost.
    if dark { t } else { Theme { field: mix(t.panel, rgb(0xffffff), 0.6), ..t } }
}

/// A private window is oxblood in both themes, so it is never mistaken for the other kind.
const PRIVATE: Theme = dress(true, Colours { board: 0x2a0703, panel: 0x430c06, pill: 0x4f1109, hover: 0x641609, press: 0x7a2a20, line: 0x5e2019, rim: 0x7d3f37, ink: 0xf7f0ee, soft: 0xdcb6af, off: 0x7a3a32, accent: 0xff9a85, on_accent: 0x2a0703, warn: 0xffc857 });

/// A contrast theme has eight colours chosen by its user, and nothing else may be drawn.
fn system(c: impl Fn(SYS_COLOR_INDEX) -> COLORREF) -> Theme {
    let (back, ink, pick, over) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT));
    Theme { dark: back.0 >> 8 & 255 < 128, contrast: true, bar: back, panel: back, field: back, pill: back, ink, soft: ink, rim: ink, line: ink, hover: pick, press: pick, over, off: c(COLOR_GRAYTEXT), accent: pick, on: over, warn: ink }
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
        1 | 2 => return common(tone::now(), look == 2),
        _ => {}
    }
    let (mut light, mut size) = (1u32, 4u32);
    let _ = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut light as *mut _ as *mut _), Some(&mut size))
    };
    common(tone::now(), light == 0)
}

pub struct Fonts { pub text: HFONT, pub bold: HFONT, pub small: HFONT, pub title: HFONT, figure: HFONT, icon: HFONT, tiny: HFONT }

impl Fonts {
    pub fn new(scale: i32) -> Self {
        let draw = |face: PCWSTR, size: i32, weight: i32, how: FONT_QUALITY| unsafe {
            CreateFontW(-px(size, scale), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, how, 0, face)
        };
        let make = |face, size, weight| draw(face, size, weight, CLEARTYPE_QUALITY);
        // ClearType's coloured edges make a thin cross look red, and red means something here.
        let sign = |face, size| draw(face, size, 400, ANTIALIASED_QUALITY);
        let there = |file: &str| std::path::Path::new("C:\\Windows\\Fonts").join(file).exists();
        // Windows 10 has the older letters, and the same drawings under another name.
        let icons = if there("SegoeIcons.ttf") { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") };
        let (text, strong, small, title) = if there("SegUIVar.ttf") { (w!("Segoe UI Variable Text"), w!("Segoe UI Variable Text Semibold"), w!("Segoe UI Variable Small"), w!("Segoe UI Variable Display Semib")) } else { (w!("Segoe UI"), w!("Segoe UI"), w!("Segoe UI"), w!("Segoe UI")) };
        Fonts { text: make(text, 14, 400), bold: make(strong, 14, 600), small: make(small, 12, 400), title: make(title, 28, 400), figure: make(strong, 12, 600), icon: sign(icons, 14), tiny: sign(icons, 10) }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.text, self.bold, self.small, self.title, self.figure, self.icon, self.tiny] {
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
    /// The words of its button.
    pub act: &'a str,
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
    /// A rounded shape in layers, from the outside in: how deep each starts, and its colour above and below.
    /// Only the two ends are worked out pixel by pixel, on one small sheet; the rest is filled.
    fn round(&self, r: Rect, radius: i32, behind: COLORREF, layers: &[(i32, [COLORREF; 2])]) {
        if r.w <= 0 || r.h <= 0 || !self.seen(r) {
            return;
        }
        let n = radius.min(r.w / 2).min(r.h / 2);
        // A small one goes whole: one call to Windows costs more than its few pixels.
        let whole = r.w <= r.h.max(2 * n);
        let w = if whole { r.w } else { 2 * n };
        if n > 0 {
            let mut sheet = vec![0u32; (w * r.h) as usize];
            for (y, row) in sheet.chunks_exact_mut(w as usize).enumerate() {
                let from_edge = |at: i32, all: i32| ((n - at.min(all - 1 - at)) as f32 - 0.5).max(0.0);
                let (y, half) = (y as i32, (w as usize).div_ceil(2));
                let up = from_edge(y, r.h);
                for x in 0..half {
                    // How deep in the shape the pixel is: between 0 and 1 the arc goes through it.
                    let deep = n as f32 + 0.5 - from_edge(x as i32, w).hypot(up);
                    let under = layers.iter().rposition(|l| deep >= (l.0 + 1) as f32);
                    let mut c = under.map_or(behind, |i| shade(layers[i].1, y, r.h));
                    for l in layers[under.map_or(0, |i| i + 1)..].iter().take_while(|l| deep > l.0 as f32) {
                        c = mix(c, shade(l.1, y, r.h), deep - l.0 as f32);
                    }
                    // A sheet of bits has red and blue the other way round.
                    row[x] = c.0.swap_bytes() >> 8;
                    row[w as usize - 1 - x] = row[x];
                }
            }
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -r.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let ends = [(r.x, if whole { w } else { n }, 0), (r.x + r.w - n, n, n)];
            for (x, w, from) in &ends[..if whole { 1 } else { 2 }] {
                unsafe { SetDIBitsToDevice(self.dc, *x, r.y, *w as u32, r.h as u32, *from, 0, 0, r.h as u32, sheet.as_ptr() as *const _, &info, DIB_RGB_COLORS) };
            }
            if whole {
                return;
            }
        }
        let mid = Rect { x: r.x + n, w: r.w - 2 * n, ..r };
        for (i, (from, [above, below])) in layers.iter().enumerate() {
            match layers.get(i + 1) {
                Some((to, _)) => {
                    self.fill(Rect { y: r.y + from, h: to - from, ..mid }, *above);
                    self.fill(Rect { y: r.y + r.h - to, h: to - from, ..mid }, *below);
                }
                None => self.fill(Rect { y: r.y + from, h: r.h - 2 * from, ..mid }, *above),
            }
        }
    }
    fn island(&self, r: Rect, radius: i32) {
        let t = self.look.theme;
        self.round(r, radius, t.bar, &[(0, [t.rim, t.line]), (self.p(1), [t.panel; 2])]);
    }
    /// The ground of a part, with the keyboard's ring when it is there. Gives where it is.
    fn part(&self, l: &Layout, h: Hit, behind: COLORREF, edge: Option<(i32, [COLORREF; 2])>, inside: COLORREF) -> Rect {
        let (Some((r, radius)), t) = (l.shape(h), self.look.theme) else { return Rect::default() };
        if self.look.ring == h {
            // Two colours, so that one of them stands out on whatever is under it.
            self.round(r, radius, behind, &[(0, [t.accent; 2]), (self.p(2), [t.bar; 2]), (self.p(3), [inside; 2])]);
        } else if let Some((wide, edge)) = edge {
            self.round(r, radius, behind, &[(0, edge), (wide, [inside; 2])]);
        } else if inside != behind {
            self.round(r, radius, behind, &[(0, [inside; 2])]);
        }
        r
    }
    fn p(&self, v: i32) -> i32 {
        px(v, self.look.layout.scale)
    }
    fn wide(&self, s: &str, font: HFONT) -> i32 {
        let (s, mut size) = (s.encode_utf16().collect::<Vec<_>>(), SIZE::default());
        unsafe {
            SelectObject(self.dc, font.into());
            let _ = GetTextExtentPoint32W(self.dc, &s, &mut size);
        }
        size.cx
    }
    fn text(&self, s: &str, r: Rect, font: HFONT, c: COLORREF, how: DRAW_TEXT_FORMAT) {
        let mut s: Vec<u16> = s.encode_utf16().take(300).collect();
        if s.is_empty() || r.w <= 0 {
            return;
        }
        // The letters stand low in the line's height, and the larger they are the more it shows; signs do not.
        let lift = if font == self.look.fonts.icon || font == self.look.fonts.tiny { 0 } else { (self.look.layout.scale - 96) / 60 };
        let r = Rect { y: r.y - lift, ..r };
        unsafe {
            SelectObject(self.dc, font.into());
            SetTextColor(self.dc, c);
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(self.dc, &s, &mut size);
            // What needs no cut is put down at once: DrawText takes three times as long.
            if size.cx <= r.w && size.cy <= r.h {
                let left = if how.contains(DT_CENTER) { (r.w - size.cx) / 2 } else if how.contains(DT_RIGHT) { r.w - size.cx } else { 0 };
                let _ = ExtTextOutW(self.dc, r.x + left, r.y + (r.h - size.cy) / 2, Default::default(), None, PCWSTR(s.as_ptr()), s.len() as u32, None);
                return;
            }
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

/// Whether what the window says is about something that went wrong.
fn fault(said: &str) -> bool {
    let said = said.to_lowercase();
    // After a colon may come a name, a file's or a program's: those are not our words.
    let said = said.split(": ").next().unwrap_or("");
    said.contains("non ") || said.contains("errore")
}

pub fn draw(dc: HDC, height: i32, look: &Look, motion: &Motion) {
    unsafe { SetBkMode(dc, TRANSPARENT) };
    let (l, t, f) = (&motion.seen(look.layout), look.theme, look.fonts);
    let p = |v| px(v, l.scale);
    let pen = Pen { dc, look, motion };
    let lit = |h: Hit| look.hover == h;
    pen.fill(Rect { x: 0, y: 0, w: l.width, h: height.max(l.chrome) }, t.bar);

    // The open one last: while they move it goes over the others.
    let order = (0..l.tabs.len().min(look.tabs.len())).filter(|i| *i != look.active).chain([look.active]);
    for i in order {
        let (Some((r, _)), Some(tab)) = (l.shape(Hit::Tab(i)), look.tabs.get(i)) else { continue };
        if !pen.seen(r) {
            continue;
        }
        let on = i == look.active;
        let glow = motion.glow(Hit::Tab(i));
        let over = lit(Hit::Tab(i)) || lit(Hit::CloseTab(i));
        let back = match (on, t.contrast) { (true, false) => t.field, (true, true) => t.hover, (_, true) => t.bar, _ => mix(t.bar, t.hover, 0.4 * glow) };
        // Never as strong as the open one, and in a contrast theme not filled: it would look like the open one.
        let edge = if on { Some((p(1), [t.rim, t.line])) } else { (over && t.contrast).then_some((p(2), [t.hover; 2])) };
        pen.part(l, Hit::Tab(i), t.bar, edge, back);
        let ink = if on && t.contrast { t.over } else if on && look.focused || over { t.ink } else { t.soft };
        let narrow = l.tabs[i].w < p(76);
        let cross = l.crossed(i, look.active) && (on || over);
        let size = p(16);
        let mut x = r.x + if narrow { (r.w - size) / 2 } else { p(11) };
        if !(narrow && cross) && r.w >= size {
            match tab.icon {
                Some(icon) => pen.picture(icon, x, (l.strip - size) / 2, size, tab.resting),
                None => pen.glyph(if tab.title == NEW_TAB { "\u{e710}" } else { "\u{e774}" }, Rect { x, w: size, ..r }, if on && t.contrast { ink } else { t.soft }),
            }
        }
        if !narrow {
            x += size + p(8);
            let mut end = r.x + r.w - if cross { p(30) } else { p(10) };
            let mark = if tab.muted { "\u{e74f}" } else if tab.audio { "\u{e767}" } else if tab.resting { "\u{e708}" } else { "" };
            if !mark.is_empty() {
                end -= p(18);
                pen.tiny(mark, Rect { x: end, w: p(18), ..r }, ink);
            }
            pen.text(tab.title, Rect { x, w: end - x, ..r }, f.text, ink, DT_LEFT);
        }
        if on && !t.contrast {
            let w = p(16).min(r.w / 2);
            // Under the site's icon, as in a bar of programs.
            let mark = Rect { x: r.x + if narrow { (r.w - w) / 2 } else { p(11) }, y: r.y + r.h - p(5), w, h: p(3) };
            pen.round(mark, p(3) / 2, back, &[(0, [if look.focused { t.accent } else { t.off }; 2])]);
        }
        if cross {
            let hot = lit(Hit::CloseTab(i));
            let to = if t.contrast { t.bar } else if on { t.hover } else { t.press };
            let c = pen.part(l, Hit::CloseTab(i), back, None, mix(back, to, motion.glow(Hit::CloseTab(i))));
            pen.tiny("\u{e711}", c, if hot && t.contrast { t.ink } else if on { ink } else { mix(back, ink, glow) });
        }
    }

    for (from, to) in [(Hit::Back, Hit::Reload), (Hit::Shield, Hit::Menu)] {
        let (Some(a), Some(b)) = (l.rect(from), l.rect(to)) else { continue };
        pen.island(Rect { w: b.x + b.w - a.x, ..a }, p(ROUND));
    }
    for (h, r) in &l.parts {
        let (h, r) = (*h, *r);
        if matches!(h, Hit::Lock | Hit::Field | Hit::Star | Hit::Zoom | Hit::Act | Hit::CloseNotice) || !pen.seen(r) {
            continue;
        }
        let hot = look.enabled(h) && lit(h);
        let glow = if look.enabled(h) { motion.glow(h) } else { 0.0 };
        let red = h == Hit::Close && !t.contrast;
        let back = if r.y < l.strip { t.bar } else { t.panel };
        let over = if red { rgb(0xc42b1c) } else if look.down == h { t.press } else { t.hover };
        let r = pen.part(l, h, back, None, mix(back, over, glow));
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
            let count = look.refused.filter(|n| *n > 0).map(|n| n.min(999).to_string());
            let side = match (&count, look.refused) { (Some(n), _) => pen.wide(n, f.figure), (_, None) => p(10), _ => 0 };
            let sign = Rect { x: r.x + (r.w - p(16) - if side > 0 { p(5) + side } else { 0 }) / 2, w: p(16), ..r };
            let at = Rect { x: sign.x + p(21), w: side, ..r };
            pen.glyph("\u{ea18}", sign, mix(t.soft, t.over, glow));
            match count {
                Some(n) => pen.text(&n, at, f.figure, ink, DT_LEFT | DT_NOCLIP),
                None if side > 0 => pen.tiny("\u{e711}", at, mix(t.soft, t.over, glow)),
                None => {}
            }
        }
        if h == Hit::Memory {
            let (n, unit) = look.memory.split_once(' ').unwrap_or((look.memory, ""));
            let (a, b) = (pen.wide(n, f.figure), pen.wide(unit, f.small));
            let x = r.x + (r.w - a - p(3) - b) / 2;
            pen.text(n, Rect { x, w: a, ..r }, f.figure, ink, DT_LEFT | DT_NOCLIP);
            pen.text(unit, Rect { x: x + a + p(3), w: b, ..r }, f.small, mix(t.soft, t.over, glow), DT_LEFT | DT_NOCLIP);
        }
    }

    let field = l.field;
    let [above, below] = [t.rim, t.line].map(|c| mix(c, t.accent, motion.edge));
    pen.part(l, Hit::Field, t.bar, Some((p(if motion.edge > 0.0 { 2 } else { 1 }), [above, below])), t.field);
    for h in [Hit::Star, Hit::Zoom] {
        if l.rect(h).is_none() || h == Hit::Star && !look.enabled(h) {
            continue;
        }
        let r = pen.part(l, h, t.field, None, mix(t.field, t.hover, motion.glow(h)));
        let hot = lit(h) && t.contrast;
        if h == Hit::Zoom {
            pen.text(&format!("{}%", look.zoom), r, f.figure, if hot { t.over } else { t.soft }, DT_CENTER | DT_NOCLIP);
        } else {
            pen.glyph(if look.starred { "\u{e735}" } else { "\u{e734}" }, r, if hot { t.over } else if look.starred { t.accent } else { t.soft });
        }
    }
    let (glyph, warns, _) = look.lock();
    pen.glyph(glyph, Rect { w: p(36), ..field }, if warns { t.warn } else { t.soft });
    let (far, strong) = motion.line;
    if strong > 0.0 {
        let w = ((field.w - 2 * p(ROUND)) as f32 * far).round() as i32;
        pen.round(Rect { x: field.x + p(ROUND), y: field.y + field.h - p(4), w, h: p(2) }, p(1), t.field, &[(0, [mix(t.field, t.accent, strong); 2])]);
    }

    if !look.notice.is_empty() && pen.seen(l.notice) {
        let n = l.notice;
        pen.island(n, p(ROUND));
        let bad = fault(look.notice);
        pen.glyph(if bad { "\u{e7ba}" } else { "\u{e946}" }, Rect { w: p(36), ..n }, if bad { t.warn } else { t.accent });
        let x = n.x + p(36);
        let act = l.rect(Hit::Act);
        let r = Rect { x, w: act.map_or(n.x + n.w - p(34), |a| a.x) - p(8) - x, ..n };
        if pen.lines(look.notice, r, f.text, t.ink, DT_CALCRECT) <= p(24) {
            pen.text(look.notice, r, f.text, t.ink, DT_LEFT);
        } else {
            // Too long for one line: smaller, on two.
            let h = pen.lines(look.notice, r, f.small, t.ink, DT_CALCRECT).min(r.h);
            pen.lines(look.notice, Rect { y: r.y + (r.h - h) / 2, h, ..r }, f.small, t.ink, DT_END_ELLIPSIS);
        }
        let hot = lit(Hit::CloseNotice) && t.contrast;
        let c = pen.part(l, Hit::CloseNotice, t.panel, None, mix(t.panel, t.hover, motion.glow(Hit::CloseNotice)));
        pen.tiny("\u{e711}", c, if hot { t.over } else { t.ink });
        if act.is_some() {
            let hot = lit(Hit::Act);
            let (back, ink) = if hot && t.contrast { (t.ink, t.bar) } else { (mix(t.accent, t.ink, 0.2 * motion.glow(Hit::Act)), t.on) };
            let a = pen.part(l, Hit::Act, t.panel, None, back);
            pen.text(look.act, Rect { x: a.x + p(8), w: a.w - p(16), ..a }, f.bold, ink, DT_CENTER);
        }
    }

    if height > l.chrome {
        start(&pen);
    }
}

/// The start page, or the empty space where a page is about to be.
fn start(pen: &Pen) {
    let look = pen.look;
    let (l, t, f) = (look.layout, look.theme, look.fonts);
    let p = |v| px(v, l.scale);
    let Some(lines) = look.start else { return };
    let card = l.start;
    let x = card.x + p(18);
    let (title, why) = look.greeting();
    pen.text(title, Rect { x, y: l.chrome + p(32), w: l.width - x, h: p(40) }, f.title, t.ink, DT_LEFT);
    if lines.is_empty() {
        let r = Rect { x, y: card.y + p(16), w: card.w - p(36), h: p(80) };
        let h = pen.lines(why, r, f.text, t.soft, DT_CALCRECT);
        pen.island(Rect { h: h + p(32), ..card }, p(18));
        pen.lines(why, Rect { h, ..r }, f.text, t.soft, DT_LEFT);
        return;
    }
    let Some(last) = l.items.last() else { return };
    pen.island(Rect { h: last.y + last.h + p(6) - card.y, ..card }, p(18));
    for (i, (r, (name, host))) in l.items.iter().zip(lines).enumerate() {
        if !pen.seen(*r) {
            continue;
        }
        let (hot, glow) = (look.hover == Hit::Item(i), pen.motion.glow(Hit::Item(i)));
        let back = mix(t.panel, t.hover, glow);
        pen.part(l, Hit::Item(i), t.panel, None, back);
        let size = p(26);
        let tile = Rect { x: r.x + p(7), y: r.y + (r.h - size) / 2, w: size, h: size };
        pen.round(tile, p(8), back, &[(0, [t.pill; 2])]);
        let sign: String = name.chars().chain(host.chars()).find(|c| c.is_alphanumeric()).into_iter().flat_map(char::to_uppercase).collect();
        pen.text(&sign, tile, f.bold, t.accent, DT_CENTER | DT_NOCLIP);
        let (from, to) = (tile.x + size + p(10), r.x + r.w - p(12));
        let side = (r.w / 3).min(p(190));
        pen.text(name, Rect { x: from, w: to - side - p(12) - from, ..*r }, f.text, if hot { t.over } else { t.ink }, DT_LEFT);
        pen.text(host, Rect { x: to - side, w: side, ..*r }, f.small, mix(t.soft, t.over, glow), DT_RIGHT);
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
            layout: &layout, theme: common(Tone { hue: 0, vivid: 0 }, true), fonts: &fonts, tabs: tabs.map(|(title, id)| TabLook { id, title, icon: None, resting: false, audio: false, muted: false }).into(),
            active: 2, hover: Hit::None, down: Hit::None, ring: Hit::None, back: false, forward: true, progress: 0, url: "", pending: false, warn: false, zoom: 110, refused: Some(12), starred: false, editing: false,
            memory: "1234 MB", notice: "Preferiti aggiunti: 3.", act: ACT, maximised: false, focused: true, private: false, start: Some(&start),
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
        let offer = |l: &mut Look| { let mut with = l.layout.clone(); with.offer(); l.layout = Box::leak(Box::new(with)) };
        let save = std::env::var("HASTY_PICTURES").ok();
        let (dark, light) = (common(Tone { hue: 0, vivid: 0 }, true), common(Tone { hue: 0, vivid: 0 }, false));
        let mut shots: Vec<(String, i32, i32, Theme, Hit)> = SCALES.map(|s| (format!("scala-{}", s * 100 / 96), 700, s, common(Tone { hue: 30, vivid: 60 }, true), Hit::Tab(1))).into();
        for (name, theme) in [("caldo-scuro", common(Tone { hue: 30, vivid: 60 }, true)), ("caldo-chiaro", common(Tone { hue: 30, vivid: 60 }, false)), ("blu-scuro", common(Tone { hue: 215, vivid: 80 }, true)), ("blu-chiaro", common(Tone { hue: 215, vivid: 80 }, false)), ("scuro", dark), ("chiaro", light), ("privata", PRIVATE), ("contrasto-scuro", contrast(false)), ("contrasto-chiaro", contrast(true))] {
            for (n, ring) in [Hit::Tab(2), Hit::Tab(0), Hit::Menu, Hit::CloseNotice, Hit::Item(0), Hit::Field, Hit::Act].into_iter().enumerate() {
                shots.push((format!("{name}-{n}"), 700, 96, theme, ring));
            }
        }
        shots.push(("testo-225".into(), 700, 216, light, Hit::Reload));
        for (name, width, scale, theme, ring) in shots {
            let (w, h) = (px(width, scale), px(300, scale));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            unsafe {
                let (dc, mut data) = (CreateCompatibleDC(None), std::ptr::null_mut());
                let sheet = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut data, None, 0).unwrap();
                SelectObject(dc, sheet.into());
                sample(width, scale, |l| {
                    offer(l);
                    (l.theme, l.ring, l.hover) = (theme, ring, Hit::Tab(1));
                    if ring == Hit::Act {
                        (l.url, l.starred, l.progress, l.notice, l.hover) = ("http://haste.it/", true, 2, rules::LOST, Hit::Star);
                    }
                    (l.tabs[0].resting, l.tabs[1].audio) = (true, true);
                }, |look| {
                    let (mut motion, ids) = (Motion::default(), look.tabs.iter().map(|t| t.id).collect::<Vec<_>>());
                    motion.step(0.0, &crate::motion::Goal { layout: look.layout, tabs: &ids, active: look.active, hover: look.hover, progress: look.progress, editing: ring == Hit::Field, held: None, still: true });
                    draw(dc, h, look, &motion)
                });
                let _ = GdiFlush();
                let bytes = std::slice::from_raw_parts(data as *const u8, (w * h * 4) as usize);
                let at = sample(width, scale, offer, |l| l.layout.shape(ring)).unwrap().0;
                let i = (((at.y + 1) * w + at.x + at.w / 2) * 4) as usize;
                assert_eq!([bytes[i + 2], bytes[i + 1], bytes[i]].map(u32::from), [theme.accent.0 & 255, theme.accent.0 >> 8 & 255, theme.accent.0 >> 16], "{name}: no ring");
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
    fn the_edge_of_the_window_and_the_gaps_lead_to_a_tab() {
        let l = Layout::new(1000, 96, 3, false, 0, false);
        assert_eq!([(0, 0), (l.tabs[1].x, 0), (l.tabs[2].x + 1, l.strip - 1)].map(|(x, y)| l.hit(x, y, 0)), [Hit::Tab(0), Hit::Tab(1), Hit::Tab(2)]);
        assert_eq!(l.hit(l.rect(Hit::Plus).unwrap().x + 60, 10, 0), Hit::None, "bare, to hold the window by");
    }

    #[test]
    fn a_fault_is_told_from_news() {
        assert!(["Non riesco a salvare.", "Questo indirizzo non è valido.", "Le pagine si sono chiuse per un errore."].iter().all(|s| fault(s)));
        assert!(!["Preferiti aggiunti: 3.", "3 schede chiuse. Ctrl+Maiusc+T le riapre, una alla volta."].iter().any(|s| fault(s)));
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
        let ours = [common(Tone { hue: 0, vivid: 0 }, true), common(Tone { hue: 0, vivid: 0 }, false), common(Tone { hue: 30, vivid: 60 }, true), common(Tone { hue: 30, vivid: 60 }, false), common(Tone { hue: 215, vivid: 80 }, true), common(Tone { hue: 215, vivid: 80 }, false), PRIVATE];
        for t in ours {
            for back in [t.bar, t.panel, t.field, t.pill, t.hover] {
                assert!(ratio(t.ink, back) >= 7.0);
                assert!(ratio(t.soft, back) >= 4.5, "{:x} on {:x}: {}", t.soft.0, back.0, ratio(t.soft, back));
            }
            for back in [t.bar, t.panel, t.field, t.pill, t.hover] {
                assert!(ratio(t.accent, back) >= 3.0 && ratio(t.warn, back) >= 3.0);
            }
            assert!(ratio(t.on, t.accent) >= 4.5 && ratio(t.on, mix(t.accent, t.ink, 0.2)) >= 4.5);
            // The cross of a tab pointed at, and the star of a saved page.
            assert!(ratio(t.soft, t.press) >= 3.0 && ratio(t.over, t.press) >= 4.5 && ratio(t.over, t.hover) >= 4.5);
        }
        // The ring is drawn in two colours: on anything it may lie on, one of them is seen.
        for t in ours.into_iter().chain([contrast(false), contrast(true)]) {
            for back in [t.bar, t.panel, t.field, t.hover, t.accent] {
                assert!(ratio(t.accent, back).max(ratio(t.bar, back)) >= 3.0, "{:x}", back.0);
            }
        }
    }
}
