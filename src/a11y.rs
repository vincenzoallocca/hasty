//! What the keyboard and a screen reader find in the parts of the window drawn by hand.
//!
//! There is one list, `parts`, made from the same `Look` that is painted: the keyboard walks it
//! and Windows' UI Automation reads it, so neither can disagree with the screen.

#![allow(non_upper_case_globals)] // the names UI Automation gives

use super::{App, Later, APP};
use crate::{
    paint::{px, Hit, Look, Rect, TabLook},
    rules::Cmd,
};
use std::cell::{Cell, RefCell};
use windows::{
    core::{implement, w, Error, IUnknown, Interface, Result, BOOL, BSTR, HRESULT},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, Ole::*, Variant::*},
        UI::{Accessibility::*, Controls::EM_GETRECT, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// A part as the outside knows it: a tab by its number, because its place changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node { Window, Tabs, Tab(u32), Cross(u32), Control(Hit), Text(u32) }

#[derive(Clone, Debug)]
struct Part {
    node: Node,
    parent: Node,
    hit: Hit,
    kind: UIA_CONTROLTYPE_ID,
    name: String,
    keys: &'static str,
    at: Rect,
    enabled: bool,
    /// The tab on screen.
    open: bool,
    /// It has the keyboard.
    ring: bool,
}

/// The buttons and the field, in reading order.
const BAR: [Hit; 13] = [Hit::Plus, Hit::Back, Hit::Forward, Hit::Reload, Hit::Lock, Hit::Field, Hit::Zoom, Hit::Star, Hit::Shield, Hit::Memory, Hit::Menu, Hit::Act, Hit::CloseNotice];

/// Everything in the window, in reading order. A part without a name is not there now.
fn parts(look: &Look) -> Vec<Part> {
    let (l, p) = (look.layout, |v| px(v, look.layout.scale));
    let mut all = Vec::new();
    let mut add = |node, parent, hit, kind, (name, keys): (String, &'static str), at: Rect| {
        if !name.is_empty() {
            all.push(Part { node, parent, hit, kind, name, keys, at, enabled: look.enabled(hit), open: hit == Hit::Tab(look.active), ring: hit != Hit::None && hit == look.ring });
        }
    };
    let strip = Rect { w: l.tabs.last().map_or(0, |t| t.x + t.w), h: l.strip, ..Default::default() };
    add(Node::Tabs, Node::Window, Hit::None, UIA_TabControlTypeId, ("Schede".into(), ""), strip);
    for (i, (t, r)) in look.tabs.iter().zip(&l.tabs).enumerate() {
        add(Node::Tab(t.id), Node::Tabs, Hit::Tab(i), UIA_TabItemControlTypeId, (tab_name(t), ""), *r);
        if l.crossed(i, look.active) {
            add(Node::Cross(t.id), Node::Tab(t.id), Hit::CloseTab(i), UIA_ButtonControlTypeId, words(Hit::CloseTab(i), look), l.close_of(i));
        }
    }
    add(Node::Text(0), Node::Window, Hit::None, UIA_TextControlTypeId, (look.notice.into(), ""), l.notice);
    for h in BAR {
        let kind = match h { Hit::Lock => UIA_ImageControlTypeId, Hit::Field => UIA_EditControlTypeId, _ => UIA_ButtonControlTypeId };
        if let Some(r) = l.rect(h) {
            add(Node::Control(h), Node::Window, h, kind, words(h, look), r);
        }
    }
    if let Some(lines) = look.start {
        let (title, why) = look.greeting();
        let line = |y, h| Rect { x: l.field.x, y: l.chrome + p(y), w: l.width - l.field.x, h: p(h) };
        add(Node::Text(1), Node::Window, Hit::None, UIA_TextControlTypeId, (title.into(), ""), line(32, 40));
        add(Node::Text(2), Node::Window, Hit::None, UIA_TextControlTypeId, (why.into(), ""), line(76, 28));
        for (i, (name, host)) in lines.iter().enumerate() {
            let at = l.rect(Hit::Item(i)).unwrap_or_default();
            add(Node::Control(Hit::Item(i)), Node::Window, Hit::Item(i), UIA_HyperlinkControlTypeId, (format!("{name}, {host}"), ""), at);
        }
    }
    all
}

/// The title, and in words what the small mark beside it says.
fn tab_name(t: &TabLook) -> String {
    let state = if t.muted { ", muta" } else if t.audio { ", audio attivo" } else if t.resting { ", sospesa" } else { "" };
    format!("{}{state}", t.title)
}

/// What a part is called, and the keys that do the same.
fn words(h: Hit, look: &Look) -> (String, &'static str) {
    let (name, keys) = match h {
        Hit::CloseTab(_) => ("Chiudi scheda", "Ctrl+W"),
        Hit::Plus => ("Nuova scheda", "Ctrl+T"),
        Hit::Back => ("Indietro", "Alt+Freccia sinistra"),
        Hit::Forward => ("Avanti", "Alt+Freccia destra"),
        Hit::Reload if look.progress > 0 => ("Ferma il caricamento", ""),
        Hit::Reload => ("Ricarica", "Ctrl+R"),
        Hit::Lock => (look.lock().2, ""),
        Hit::Field => ("Indirizzo o ricerca", "Ctrl+L"),
        Hit::Zoom => return (format!("Ingrandimento di questo sito {}%: torna al 100%", look.zoom), "Ctrl+0"),
        Hit::Star if !look.enabled(h) => ("", ""),
        Hit::Star => (if look.starred { "Togli dai preferiti" } else { "Salva nei preferiti" }, "Ctrl+D"),
        Hit::Shield => match look.refused {
            Some(n) => return (format!("Blocco della pubblicità attivo, richieste fermate in questa pagina: {n}"), "Ctrl+Maiusc+B"),
            None => ("Blocco della pubblicità spento qui", "Ctrl+Maiusc+B"),
        },
        Hit::Memory if !look.memory.is_empty() => return (format!("Memoria usata da finestra e motore: {}", look.memory), "Maiusc+Esc"),
        Hit::Memory => ("Memoria usata da finestra e motore", "Maiusc+Esc"),
        Hit::Menu => ("Menu", "F10"),
        Hit::Act => (crate::paint::ACT, ""),
        Hit::CloseNotice => ("Chiudi avviso", ""),
        _ => ("", ""),
    };
    (name.into(), keys)
}

pub fn tip(h: Hit, look: &Look) -> String {
    match words(h, look) {
        // The field says it by itself.
        _ if h == Hit::Field => String::new(),
        (name, "") => name,
        (name, keys) => format!("{name} ({keys})"),
    }
}

// ---- The keyboard ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum Area { Page, Tabs, Bar }

fn area_of(h: Hit) -> Area {
    match h { Hit::Tab(_) | Hit::Plus => Area::Tabs, Hit::Item(_) => Area::Page, _ => Area::Bar }
}

fn turn(from: Area, back: bool) -> Area {
    match (from, back) {
        (Area::Page, false) | (Area::Bar, true) => Area::Tabs,
        (Area::Tabs, false) | (Area::Page, true) => Area::Bar,
        _ => Area::Page,
    }
}

/// Where the keyboard stops. A cross is not a stop: Ctrl+W closes the open tab.
fn stops(all: &[Part]) -> Vec<Hit> {
    all.iter().filter(|p| p.enabled && !matches!(p.hit, Hit::None | Hit::CloseTab(_) | Hit::Lock)).map(|p| p.hit).collect()
}

/// The stops an arrow reaches from `h`: its own area, without the field, which needs the arrows.
fn beside(stops: &[Hit], h: Hit) -> Vec<Hit> {
    stops.iter().copied().filter(|s| area_of(*s) == area_of(h) && *s != Hit::Field).collect()
}

/// The next stop for the Tab key, through the whole window: the tabs count as one. None is the page.
fn onward(stops: &[Hit], from: Hit, active: usize, back: bool) -> Option<Hit> {
    let tab = if matches!(from, Hit::Tab(_)) { from } else { Hit::Tab(active) };
    let line: Vec<Hit> = stops.iter().copied().filter(|h| !matches!(h, Hit::Tab(_)) || *h == tab).collect();
    let i = line.iter().position(|h| *h == from)?;
    line.get(if back { i.checked_sub(1)? } else { i + 1 }).copied()
}

impl App {
    fn parts(&self) -> Vec<Part> {
        // In full screen there is only the page.
        if self.full.get() || self.tabs.borrow().is_empty() { Vec::new() } else { self.look(parts) }
    }

    /// Gives the keyboard to a part: the field takes it itself, the others show a ring.
    fn give(&self, h: Hit) {
        if h == Hit::Field {
            return self.run(Cmd::Address);
        }
        self.ring.set(h);
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
        self.redraw();
    }

    /// Gives the keyboard back to the page, or to the field when there is no page yet.
    pub(super) fn leave(&self) {
        self.ring.set(Hit::None);
        self.redraw();
        if self.blank() {
            let _ = unsafe { SetFocus(Some(self.edit)) };
        } else {
            self.focus_page();
        }
    }

    /// F6: the page, the tabs, the bar, and round again.
    pub(super) fn area(&self, back: bool) {
        self.full_screen(false);
        let (ring, stops) = (self.ring.get(), stops(&self.parts()));
        let first = stops.iter().copied().find(|h| area_of(*h) == Area::Page);
        // On an empty start page the field is all there is to use.
        let field = unsafe { GetFocus() } == self.edit && !(self.blank() && first.is_none());
        let now = if ring != Hit::None { area_of(ring) } else if field { Area::Bar } else { Area::Page };
        match (turn(now, back), first) {
            (Area::Tabs, _) => self.give(Hit::Tab(self.active.get())),
            (Area::Bar, _) => self.give(beside(&stops, Hit::Menu)[0]),
            (Area::Page, Some(h)) => self.give(h),
            _ => self.leave(),
        }
    }

    /// A key pressed in the field or on a part with the ring. True when it has been used.
    pub(super) fn key(&self, m: &MSG) -> bool {
        let (key, ring) = (VIRTUAL_KEY(m.wParam.0 as u16), self.ring.get());
        let from = if m.hwnd == self.edit { Hit::Field } else { ring };
        if m.message != WM_KEYDOWN || from == Hit::None || from == Hit::Field && key != VK_TAB {
            return false;
        }
        let stops = stops(&self.parts());
        let near = beside(&stops, from);
        let i = near.iter().position(|h| *h == from).unwrap_or(0);
        match key {
            VK_TAB => match onward(&stops, from, self.active.get(), unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0) {
                Some(h) => self.give(h),
                None => self.leave(),
            },
            VK_ESCAPE => self.leave(),
            // Held down, it would press again and again.
            VK_RETURN | VK_SPACE => if m.lParam.0 & 1 << 30 == 0 { self.push(ring) },
            _ if near.is_empty() => return false,
            VK_RIGHT | VK_DOWN => self.give(near[(i + 1) % near.len()]),
            VK_LEFT | VK_UP => self.give(near[(i + near.len() - 1) % near.len()]),
            VK_HOME => self.give(near[0]),
            VK_END => self.give(near[near.len() - 1]),
            _ => return false,
        }
        true
    }

    /// The menu opened by key: the arrows work in it only if the window has the keyboard.
    pub(super) fn menu_by_key(&self) {
        self.full_screen(false);
        let was = self.ring.get();
        self.give(Hit::Menu);
        self.menu();
        if was == Hit::None { self.leave() } else { self.give(was) }
    }

    fn push(&self, h: Hit) {
        match h {
            Hit::Tab(i) => self.select(i),
            h => self.click(h),
        }
    }

    /// What an empty field asks for. Windows' own hint is one grey for every ground: 2.7:1 on the dark one.
    pub(super) fn hint(&self) {
        self.hinted.set(true);
        let (font, colour) = (self.fonts.borrow().text, self.theme.get().soft);
        unsafe {
            let (mut r, mut text) = (RECT::default(), w!("Cerca o scrivi un indirizzo").as_wide().to_vec());
            SendMessageW(self.edit, EM_GETRECT, None, Some(LPARAM(&mut r as *mut _ as isize)));
            let dc = GetDC(Some(self.edit));
            SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, colour);
            DrawTextW(dc, &mut text, &mut r, DT_SINGLELINE | DT_NOPREFIX);
            ReleaseDC(Some(self.edit), dc);
        }
    }

    fn hit_of(&self, node: Node) -> Option<Hit> {
        self.parts().into_iter().find(|p| p.node == node && p.enabled).map(|p| p.hit)
    }

    pub(super) fn press(&self, node: Node) {
        if let Some(h) = self.hit_of(node) {
            self.push(h);
        }
    }

    pub(super) fn focus(&self, node: Node) {
        if let Some(h) = self.hit_of(node) {
            self.give(h);
        }
    }
}

// ---- UI Automation ----

thread_local! {
    /// Somebody has asked what is in the window. Until then nothing here costs anything.
    static ASKED: Cell<bool> = const { Cell::new(false) };
    /// What the listeners know.
    static TOLD: RefCell<Vec<Part>> = const { RefCell::new(Vec::new()) };
}

impl App {
    /// Windows asks what is in the window.
    pub(super) fn describe(&self, h: HWND, w: WPARAM, l: LPARAM) -> LRESULT {
        ASKED.set(true);
        if l.0 as i32 != UiaRootObjectId {
            return unsafe { DefWindowProcW(h, WM_GETOBJECT, w, l) };
        }
        let root: IRawElementProviderSimple = Provider(Node::Window).into();
        unsafe { UiaReturnRawElementProvider(h, w, l, &root) }
    }

    /// Tells whoever listens what is different from the last time. Every change repaints the
    /// window, so this is called after painting.
    pub(super) fn announce(&self) {
        if !ASKED.get() || !unsafe { UiaClientsAreListening() }.as_bool() {
            return;
        }
        let now = self.parts();
        // Windows calls back in from here on: nothing stays borrowed.
        let before = TOLD.replace(now.clone());
        let event = |node, id| unsafe { let _ = UiaRaiseAutomationEvent(&IRawElementProviderSimple::from(Provider(node)), id); };
        let changed = |node, id, old: VARIANT, new: VARIANT| unsafe { let _ = UiaRaiseAutomationPropertyChangedEvent(&IRawElementProviderSimple::from(Provider(node)), id, &old, &new); };
        for parent in [Node::Tabs, Node::Window] {
            let family = |all: &[Part]| all.iter().filter(|p| p.parent == parent).map(|p| p.node).collect::<Vec<_>>();
            if family(&before) != family(&now) {
                unsafe { let _ = UiaRaiseStructureChangedEvent(&IRawElementProviderSimple::from(Provider(parent)), StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0); }
            }
        }
        for p in &now {
            let old = before.iter().find(|q| q.node == p.node);
            if let Some(q) = old {
                if q.name != p.name {
                    changed(p.node, UIA_NamePropertyId, q.name.as_str().into(), p.name.as_str().into());
                }
                if q.enabled != p.enabled {
                    changed(p.node, UIA_IsEnabledPropertyId, q.enabled.into(), p.enabled.into());
                }
            }
            if p.open && !old.is_some_and(|q| q.open) {
                event(p.node, UIA_SelectionItem_ElementSelectedEventId);
            }
            if p.ring && !old.is_some_and(|q| q.ring) {
                event(p.node, UIA_AutomationFocusChangedEventId);
            }
            // A notice is read out: nobody would look for it.
            if p.node == Node::Text(0) && old.is_none_or(|q| q.name != p.name) {
                let root = IRawElementProviderSimple::from(Provider(Node::Window));
                unsafe { let _ = UiaRaiseNotificationEvent(&root, NotificationKind_Other, NotificationProcessing_ImportantMostRecent, &BSTR::from(&p.name), &BSTR::from("avviso")); }
            }
        }
    }
}

/// One part, told to UI Automation. It holds nothing but which part it is: every answer is read
/// from the window as it is now. Not agile, and `UseComThreading`: so calls come on the window's thread.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, ISelectionProvider, ISelectionItemProvider, Agile = false)]
struct Provider(Node);

fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}

fn window() -> Result<&'static App> {
    APP.with(|a| a.get().copied()).ok_or_else(gone)
}

fn part(node: Node) -> Result<Part> {
    window()?.parts().into_iter().find(|p| p.node == node).ok_or_else(gone)
}

/// Work asked for from outside is done after the answer: it may open a menu, or call the engine.
fn ask(what: Later) -> Result<()> {
    window()?.later(what);
    Ok(())
}

impl IRawElementProviderSimple_Impl for Provider_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let does = match self.0 {
            Node::Tabs => id == UIA_SelectionPatternId,
            Node::Tab(_) => id == UIA_SelectionItemPatternId,
            Node::Cross(_) => id == UIA_InvokePatternId,
            Node::Control(h) => id == UIA_InvokePatternId && h != Hit::Lock,
            _ => false,
        };
        if does { Ok(Provider(self.0).into()) } else { Err(Error::empty()) }
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if self.0 == Node::Window {
            return Ok(VARIANT::default());
        }
        let p = part(self.0)?;
        let stop = p.enabled && !matches!(p.hit, Hit::None | Hit::CloseTab(_) | Hit::Lock);
        Ok(match (id, p.hit) {
            (UIA_NamePropertyId, _) => p.name.as_str().into(),
            (UIA_ControlTypePropertyId, _) => p.kind.0.into(),
            (UIA_AcceleratorKeyPropertyId, _) if !p.keys.is_empty() => p.keys.into(),
            (UIA_IsEnabledPropertyId, _) => p.enabled.into(),
            (UIA_IsKeyboardFocusablePropertyId, _) => stop.into(),
            (UIA_HasKeyboardFocusPropertyId, _) => p.ring.into(),
            (UIA_PositionInSetPropertyId, Hit::Tab(i)) => (i as i32 + 1).into(),
            (UIA_SizeOfSetPropertyId, Hit::Tab(_)) => (window()?.tabs.borrow().len() as i32).into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.0 == Node::Window { unsafe { UiaHostProviderFromHwnd(window()?.hwnd) } } else { Err(Error::empty()) }
    }
}

impl IRawElementProviderFragment_Impl for Provider_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        // The field is a window of its own, and Windows puts it in the tree by itself.
        let all: Vec<Part> = window()?.parts().into_iter().filter(|p| p.hit != Hit::Field).collect();
        let family = |of: Node| all.iter().filter(move |p| p.parent == of).map(|p| p.node);
        let parent = all.iter().find(|p| p.node == self.0).map(|p| p.parent);
        let found = match to {
            NavigateDirection_Parent => parent,
            NavigateDirection_FirstChild => family(self.0).next(),
            NavigateDirection_LastChild => family(self.0).next_back(),
            NavigateDirection_NextSibling => parent.and_then(|of| family(of).skip_while(|n| *n != self.0).nth(1)),
            _ => parent.and_then(|of| family(of).take_while(|n| *n != self.0).last()),
        };
        found.map(|n| Provider(n).into()).ok_or_else(Error::empty)
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let (kind, n) = match self.0 {
            Node::Window => return Err(Error::empty()),
            Node::Tabs => (1, 0),
            Node::Tab(id) => (2, id),
            Node::Cross(id) => (3, id),
            Node::Text(n) => (4, n),
            Node::Control(Hit::Item(i)) => (5, i as u32),
            Node::Control(h) => (6, BAR.iter().position(|b| *b == h).unwrap_or(0) as u32),
        };
        unsafe {
            let list = SafeArrayCreateVector(VT_I4, 0, 3);
            for (i, v) in [UiaAppendRuntimeId as i32, kind, n as i32].iter().enumerate() {
                SafeArrayPutElement(list, &(i as i32), v as *const _ as *const _)?;
            }
            Ok(list)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        if self.0 == Node::Window {
            return Ok(UiaRect::default());
        }
        let (r, mut at) = (part(self.0)?.at, POINT::default());
        let _ = unsafe { ClientToScreen(window()?.hwnd, &mut at) };
        Ok(UiaRect { left: (r.x + at.x) as f64, top: (r.y + at.y) as f64, width: r.w as f64, height: r.h as f64 })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Err(Error::empty())
    }

    fn SetFocus(&self) -> Result<()> {
        ask(Later::Focus(self.0))
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Provider(Node::Window).into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Provider_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let (a, mut at) = (window()?, POINT { x: x as i32, y: y as i32 });
        let _ = unsafe { ScreenToClient(a.hwnd, &mut at) };
        let hit = a.layout.borrow().hit(at.x, at.y, a.active.get());
        let node = a.parts().iter().find(|p| p.hit == hit && hit != Hit::None).map_or(Node::Window, |p| p.node);
        Ok(Provider(node).into())
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        window()?.parts().iter().find(|p| p.ring).map(|p| Provider(p.node).into()).ok_or_else(Error::empty)
    }
}

impl IInvokeProvider_Impl for Provider_Impl {
    fn Invoke(&self) -> Result<()> {
        ask(Later::Press(self.0))
    }
}

impl ISelectionProvider_Impl for Provider_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let open = window()?.parts().iter().find(|p| p.open).map(|p| p.node).ok_or_else(gone)?;
        let open: IRawElementProviderSimple = Provider(open).into();
        unsafe {
            let list = SafeArrayCreateVector(VT_UNKNOWN, 0, 1);
            SafeArrayPutElement(list, &0, open.as_raw())?;
            Ok(list)
        }
    }
    fn CanSelectMultiple(&self) -> Result<BOOL> {
        Ok(false.into())
    }
    fn IsSelectionRequired(&self) -> Result<BOOL> {
        Ok(true.into())
    }
}

impl ISelectionItemProvider_Impl for Provider_Impl {
    fn Select(&self) -> Result<()> {
        ask(Later::Press(self.0))
    }
    fn AddToSelection(&self) -> Result<()> {
        self.Select()
    }
    /// One tab is always open.
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(HRESULT(UIA_E_INVALIDOPERATION as i32).into())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok(part(self.0)?.open.into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(Provider(Node::Tabs).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::tests::sample;

    #[test]
    fn everything_drawn_has_a_name() {
        let names = |change: fn(&mut Look)| sample(1000, 96, change, |l| parts(l).into_iter().map(|p| p.name).collect::<Vec<_>>());
        assert_eq!(names(|l| (l.tabs[0].resting, l.tabs[1].audio, l.tabs[1].title) = (true, true, "Radio")), [
            "Schede", "Posta in arrivo, sospesa", "Chiudi scheda", "Radio, audio attivo", "Chiudi scheda", "Nuova scheda", "Chiudi scheda",
            "Preferiti aggiunti: 3.", "Nuova scheda", "Indietro", "Avanti", "Ricarica", "Indirizzo o ricerca", "Ingrandimento di questo sito 110%: torna al 100%", "Blocco della pubblicità attivo, richieste fermate in questa pagina: 12", "Memoria usata da finestra e motore: 1234 MB", "Menu", "Chiudi avviso",
            "Riprendi da qui", "HASTE Collective, haste.it",
        ]);
        let page = names(|l| {
            (l.url, l.start, l.notice, l.progress, l.starred, l.warn) = ("https://haste.it/", None, "", 1, true, true);
            (l.tabs[0].audio, l.tabs[0].muted) = (true, true);
        });
        for there in ["Posta in arrivo, muta", "Ferma il caricamento", "Togli dai preferiti", "Attenzione: il sito non riesce a dimostrare chi è"] {
            assert!(page.iter().any(|n| n == there), "{there} is not in {page:?}");
        }
        assert!(!page.iter().any(|n| n == "Riprendi da qui" || n.is_empty()));
    }

    #[test]
    fn parts_are_where_they_are_drawn() {
        for scale in [96, 120, 144, 192] {
            sample(1000, scale, |_| {}, |l| for p in parts(l).iter().filter(|p| p.hit != Hit::None) {
                let (x, y) = (p.at.x + p.at.w / 2, p.at.y + p.at.h / 2);
                assert_eq!(l.layout.hit(x, y, l.active), p.hit, "{} at {scale}", p.name);
            });
        }
    }

    #[test]
    fn the_keyboard_reaches_everything() {
        use Hit::*;
        let s = sample(1000, 96, |l| l.url = "https://haste.it/", |l| stops(&parts(l)));
        assert_eq!(s, [Tab(0), Tab(1), Tab(2), Plus, Forward, Reload, Field, Zoom, Star, Shield, Memory, Menu, CloseNotice, Item(0)], "Indietro is off");
        // The Tab key, from the open tab to the page and back.
        let walk = |back: bool, from: Hit| std::iter::successors(Some(from), |h| onward(&s, *h, 2, back)).collect::<Vec<_>>();
        assert_eq!(walk(false, Tab(2)), [Tab(2), Plus, Forward, Reload, Field, Zoom, Star, Shield, Memory, Menu, CloseNotice, Item(0)]);
        assert_eq!(walk(true, Item(0)).last(), Some(&Tab(2)));
        assert_eq!(beside(&s, Tab(1)), [Tab(0), Tab(1), Tab(2), Plus]);
        assert_eq!(beside(&s, Menu), [Forward, Reload, Zoom, Star, Shield, Memory, Menu, CloseNotice]);
        let round = |back| std::iter::successors(Some(Area::Page), |a| Some(turn(*a, back))).take(4).collect::<Vec<_>>();
        assert_eq!(round(false), [Area::Page, Area::Tabs, Area::Bar, Area::Page]);
        assert_eq!(round(true), [Area::Page, Area::Bar, Area::Tabs, Area::Page]);
    }

    #[test]
    fn tooltips_say_the_keys() {
        sample(1000, 96, |l| (l.url, l.starred) = ("http://haste.it/", false), |l| {
            assert_eq!(tip(Hit::Star, l), "Salva nei preferiti (Ctrl+D)");
            assert_eq!(tip(Hit::Lock, l), "Attenzione: connessione non protetta");
            assert!(tip(Hit::Shield, l).contains("attivo"));
            for h in BAR.into_iter().filter(|h| *h != Hit::Field) {
                assert!(!tip(h, l).is_empty(), "{h:?}");
            }
        });
    }
}
