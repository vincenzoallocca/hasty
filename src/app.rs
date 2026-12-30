//! The window, its tabs, and what each command does.
//!
//! One thread, one `App`. Windows and the engine may call back in while they are being called,
//! so no `RefCell` borrow is ever held across a call to either of them.

use crate::{
    browsers,
    defaults,
    engine::{self, Controller, Env, Opener, View},
    folders,
    motion::{Goal, Motion},
    offers,
    pages,
    paint::{self, px, Fonts, Hit, Icon, Layout, Look, TabLook, Theme},
    rules::{self, Cmd, Rest, Room, Trail},
    shield::{self, Dress, Verdict},
    store::{self, Page, Session, Settings, Store},
    tone,
    vault::{self, Login, Vault},
    Args,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hasher},
    path::PathBuf,
    rc::Rc,
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{implement, w, Error, Interface, Result, BOOL, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, DataExchange::{IsClipboardFormatAvailable, COPYDATASTRUCT}, LibraryLoader::*, ProcessStatus::*, SystemInformation::*, Threading::*},
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::*},
    },
};

/// Inside `app` because it reads the window's own state.
#[path = "a11y.rs"]
mod a11y;

thread_local!(static APP: OnceCell<&'static App> = const { OnceCell::new() });

pub fn app() -> &'static App {
    APP.with(|a| *a.get().expect("the window exists"))
}

/// Work that must wait until the engine's or the system's callback has returned.
pub enum Later { Do(Cmd), Close(u32), Leave, Notify(u32, engine::Question), EngineGone(u32), PageGone(u32, u32), Import, Export, Open(Vec<String>), Browser(bool), Pick(u32, engine::Place, String), Offer, Passwords(String), Press(a11y::Node), Focus(a11y::Node) }

const WM_LATER: u32 = WM_APP + 1;
/// The screen is ready for the next step of what moves.
const WM_FRAME: u32 = WM_APP + 2;
/// The search engine has answered.
const WM_OFFERS: u32 = WM_APP + 3;
/// The blocker's lists are here.
const WM_LISTS: u32 = WM_APP + 4;
/// The thread that reads the history has done.
const WM_KNOWN: u32 = WM_APP + 5;
/// The desktop has another tone.
const WM_TONE: u32 = WM_APP + 6;
const SAVE: usize = 1;
const TICK: usize = 2;
const LEAVE: usize = 3;
const AGAIN: usize = 4;
const ASK: usize = 5;

#[derive(Default)]
struct Tab {
    id: u32,
    /// The tab whose page opened this one.
    opener: u32,
    page: Page,
    icon: Option<Icon>,
    engine: Option<(Controller, View)>,
    opening: bool,
    /// An empty tab's page area, made while its start page shows: starting the engine takes longer than a search.
    spare: Option<(Controller, View)>,
    warming: bool,
    asleep: bool,
    /// Unloading it would lose something.
    typed: bool,
    /// The user has written in the page on screen; in any page of this tab.
    wrote: bool,
    ever_wrote: bool,
    /// The journey under way opens a new page: not a reload, nor a step along the engine's journey.
    new_page: bool,
    audio: bool,
    /// When it last said that a microphone, a camera, a screen, a call or a small window is in use.
    used: Option<Instant>,
    /// The part of its journey the engine does not know, and how it will be on arriving.
    trail: Trail,
    step: Option<Trail>,
    /// What it had when it fell asleep, for when it is unloaded.
    left: engine::Left,
    /// Where to go back to on the page being loaded again.
    scroll: Option<(String, (i64, i64))>,
    muted: bool,
    back: bool,
    forward: bool,
    progress: u8,
    /// Typed in the bar and not arrived yet; `page` stays what is really on screen.
    pending: Option<String>,
    /// Made by us and still on the blank page every tab begins with.
    fresh: bool,
    /// The engine's number for the journey under way.
    trip: u64,
    /// What is on screen is the engine's error page.
    failed: bool,
    /// Why it did not come and what to do, over the engine's own page.
    fault: &'static str,
    hidden: Option<Instant>,
    /// When its page fell, for `rules::again`.
    falls: Vec<u64>,
    /// Its page area tells the blocker of each request.
    guarded: bool,
    /// Requests refused since the page began.
    refused: u32,
    /// The scripts its pages are given, and the engine's names for them once it has said them.
    dressed: Vec<(Rc<Dress>, Option<String>)>,
    /// The frames of its page, for the commands that work inside them too.
    frames: Vec<engine::Frame>,
}

/// Where a tab is in its life. It follows from what the tab holds, so it cannot disagree with it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Active,
    Background,
    /// Stopped by the engine, which still has its page.
    Suspended,
    /// Without a page area: unloaded, or restored and not opened yet.
    Discarded,
    /// Its page area is being made.
    Restoring,
}

impl Tab {
    fn state(&self) -> State {
        if self.opening {
            State::Restoring
        } else if self.asleep {
            State::Suspended
        } else if self.engine.is_none() && !self.page.url.is_empty() {
            State::Discarded
        } else if self.hidden.is_some() {
            State::Background
        } else {
            State::Active
        }
    }

    fn resting(&self) -> bool {
        matches!(self.state(), State::Suspended | State::Discarded)
    }

    /// In use without being looked at. Hidden pages may be let run only once a minute.
    fn busy(&self) -> bool {
        self.audio || self.used.is_some_and(|t| t.elapsed().as_secs() < 90)
    }

    /// Gives up its page area, keeping what is needed to open the page again as it was.
    fn unload(&mut self) -> Option<Controller> {
        if self.asleep {
            let (all, at) = &self.left.been;
            self.trail = self.trail.with(all, *at);
            self.scroll = Some((self.page.url.clone(), self.left.scroll));
        }
        self.left = Default::default();
        self.step = None;
        self.frames.clear();
        (self.asleep, self.back, self.forward, self.audio, self.used, self.progress) = (false, false, false, false, None, 0);
        self.engine.take().map(|e| e.0)
    }
}

/// Tabs about to close, while their pages say whether something would be lost.
#[derive(Default)]
struct Leaving {
    tabs: Vec<u32>,
    /// The window goes with them.
    window: bool,
    silent: Vec<u32>,
    warned: Vec<u32>,
}

/// Address or words, title, and whether it was a search.
type Known = (String, String, bool);

pub struct App {
    hwnd: HWND,
    edit: HWND,
    tip: HWND,
    args: Args,
    /// Held by the window that owns the saved session, until it closes.
    first: Cell<Option<HANDLE>>,
    store: Store,
    settings: RefCell<Settings>,
    bookmarks: RefCell<Vec<Page>>,
    tabs: RefCell<Vec<Tab>>,
    closed: RefCell<Vec<Page>>,
    active: Cell<usize>,
    next: Cell<u32>,
    env: RefCell<Option<Env>>,
    layout: RefCell<Layout>,
    fonts: RefCell<Fonts>,
    theme: Cell<Theme>,
    field: Cell<HBRUSH>,
    /// The field is empty and shows its hint.
    hinted: Cell<bool>,
    hover: Cell<Hit>,
    down: Cell<Hit>,
    /// The part drawn by hand that has the keyboard, if one has.
    ring: Cell<Hit>,
    /// Windows' own setting for larger text, in hundredths.
    text: Cell<i32>,
    dragged: Cell<bool>,
    /// Where a tab was pressed, and how far that is from its left side.
    grab: Cell<Option<(i32, i32)>>,
    /// Where the tab under the hand is, once it moves.
    held: Cell<Option<i32>>,
    motion: RefCell<Motion>,
    /// Windows was asked for no animation.
    still: Cell<bool>,
    /// Asks for one `WM_FRAME`; whether one is on its way; when the last step was.
    clock: mpsc::Sender<()>,
    ticking: Cell<bool>,
    stepped: Cell<Instant>,
    editing: Cell<bool>,
    /// Another program is in front.
    away: Cell<bool>,
    /// When the engine fell, for `rules::again`.
    falls: RefCell<Vec<u64>>,
    /// How much memory was left at the last look.
    room: Cell<Room>,
    /// Another window started the engine in the other of the two ways: this one follows.
    other: Cell<bool>,
    /// Failed starts of the engine or of a page area, one after the other.
    tries: Cell<u32>,
    /// Which engine this is, counting those that fell: every tab reports a fall, some after the next has started.
    pub life: Cell<u32>,
    /// The timer that saves the session is running.
    unsaved: Cell<bool>,
    full: Cell<bool>,
    /// The full screen was asked by the page, and goes with it.
    lent: Cell<bool>,
    /// What the sites were allowed or refused, as last read from the engine.
    pub permits: RefCell<Vec<engine::Permit>>,
    placed: Cell<WINDOWPLACEMENT>,
    memory: RefCell<String>,
    notice: RefCell<String>,
    start: RefCell<Vec<Page>>,
    bad: RefCell<HashSet<String>>,
    /// Percent for each site that is not at 100.
    zooms: RefCell<BTreeMap<String, i32>>,
    loads: RefCell<Vec<engine::Load>>,
    /// The file the line under the bar speaks of, and offers to show in its folder.
    saved: RefCell<Option<PathBuf>>,
    leaving: RefCell<Option<Leaving>>,
    later: RefCell<VecDeque<Later>>,
    /// Bookmarks and past pages, read when the bar is entered.
    known: RefCell<Vec<Known>>,
    /// Where the thread that reads the history leaves them.
    read: Arc<Mutex<Vec<Known>>>,
    words: Arc<Mutex<Vec<String>>>,
    drop: RefCell<Option<IAutoCompleteDropDown>>,
    /// What asks the search engine: there only while the bar is in use.
    asker: RefCell<Option<mpsc::Sender<(String, String)>>>,
    answer: offers::Answer,
    /// The last answer taken, and the words last looked at.
    offers: RefCell<(String, Vec<String>)>,
    looked: RefCell<String>,
    /// The name finished in the bar: whole, as far as it was written, and where it leads.
    finished: RefCell<(String, String, String)>,
    /// A letter is being written by hand: nothing else in the bar is finished.
    writing: Cell<bool>,
    /// The bar as it was before the letters written in a row, and whether a name was finished since.
    origin: RefCell<Option<(String, bool)>>,
    /// The last page taken out of the bookmarks (true) or the history, and its place, for one undo.
    removed: RefCell<Option<(bool, usize, Page)>>,
    /// A login just sent from a tab, until it is known whether it went through.
    sent: RefCell<Option<(u32, Login, Instant)>>,
    /// The name written on the first page of a login in two pages: tab, site, name.
    named: RefCell<(u32, String, String)>,
    /// The blocker's lists; where its thread leaves them; when they were last looked for.
    lists: RefCell<Option<shield::Lists>>,
    slot: shield::Slot,
    looked_for: Cell<Instant>,
    /// The desktop's tone was read in this run.
    toned: Cell<bool>,
    /// The blocker was turned on from the bar, and the page waits for the lists.
    relit: Cell<bool>,
    /// What the last addresses are given, so that it is worked out once.
    dresses: RefCell<HashMap<String, Rc<Dress>>>,
}

/// The menu, in order; an empty name is a line. The place in the list is the command's number.
pub const MENU: &[(Cmd, &str)] = &[
    (Cmd::NewTab, "Nuova scheda\tCtrl+T"), (Cmd::NewWindow, "Nuova finestra\tCtrl+N"), (Cmd::PrivateWindow, "Nuova finestra privata\tCtrl+Maiusc+N"),
    (Cmd::ReopenTab, "Riapri scheda chiusa\tCtrl+Maiusc+T"), (Cmd::TabList, "Elenco delle schede\tCtrl+Maiusc+A"), (Cmd::Find, ""),
    (Cmd::Bookmarks, "Preferiti\tCtrl+Maiusc+O"), (Cmd::Passwords, "Password"), (Cmd::History, "Cronologia\tCtrl+H"), (Cmd::Downloads, "Download\tCtrl+J"), (Cmd::Find, ""),
    (Cmd::Find, "Trova nella pagina\tCtrl+F"), (Cmd::Zoom(1), "Ingrandisci\tCtrl++"), (Cmd::Zoom(-1), "Riduci\tCtrl+-"), (Cmd::Zoom(0), "Dimensione normale\tCtrl+0"),
    (Cmd::FullScreen, "Schermo intero\tF11"), (Cmd::Print, "Stampa…\tCtrl+P"), (Cmd::Find, ""),
    (Cmd::SleepOthers, "Sospendi le altre schede"), (Cmd::Memory, "Memoria\tMaiusc+Esc"), (Cmd::Find, ""),
    (Cmd::Speed(1), "Video più veloce\tCtrl+Maiusc+."), (Cmd::Speed(-1), "Video più lento\tCtrl+Maiusc+,"), (Cmd::Unlock, "Sblocca tasto destro e copia"), (Cmd::Find, ""),
    (Cmd::DevTools, "Strumenti di sviluppo\tF12"), (Cmd::Settings, "Impostazioni\tCtrl+,"), (Cmd::Help, "Aiuto\tF1"), (Cmd::Find, ""),
    (Cmd::Quit, "Chiudi la finestra\tCtrl+Maiusc+Q"),
];
const MENU_ID: usize = 100;
const CF_UNICODETEXT: u32 = 13;
/// Windows' own completion list (CLSID_AutoComplete).
const AUTOCOMPLETE: windows::core::GUID = windows::core::GUID::from_u128(0x00bb2763_6a77_11d0_a535_00c04fd7d062);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Marks a WM_COPYDATA that holds addresses to open, one for each line.
const OPEN: usize = 0x4a57;

/// Gives the addresses to an open window of the same profile, if one takes them.
fn hand_over(mark: &HSTRING, words: &[String]) -> bool {
    let text = words.join("\n");
    let data = COPYDATASTRUCT { dwData: OPEN, cbData: text.len() as u32, lpData: text.as_ptr() as _ };
    let mut h = HWND::default();
    unsafe {
        // The one used last comes first.
        while let Ok(next) = FindWindowExW(None, Some(h), w!("Hasty"), None) {
            h = next;
            // One that is closing is hidden, and would lose them.
            if GetPropW(h, mark).is_invalid() || !IsWindowVisible(h).as_bool() {
                continue;
            }
            let (mut pid, mut took) = (0, 0);
            GetWindowThreadProcessId(h, Some(&mut pid));
            // Without this Windows would only make its button blink.
            let _ = AllowSetForegroundWindow(pid);
            if SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 5000, Some(&mut took)).0 != 0 && took == 1 {
                return true;
            }
        }
    }
    false
}

/// Where every program of this user keeps its data.
fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()).into()
}

/// What the other browsers on this computer have and `have` does not.
fn offers(have: &[Page]) -> Vec<pages::Offer> {
    let have: HashSet<&str> = have.iter().map(|p| p.url.as_str()).collect();
    store::other_browsers(&local()).iter().map(|(name, list)| (*name, list.iter().filter(|p| !have.contains(p.url.as_str())).count())).collect()
}

pub fn run(args: Args) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let base = args.data.clone().unwrap_or_else(|| store::home(&local()));
        let store = Store::open(base.join("profili").join(&args.profile)).map_err(|e| Error::new(E_FAIL, format!("La cartella dei dati non si apre: {e}")))?;
        // Only the first normal window of a profile owns its session, until it closes. One opened
        // from another window starts empty and leaves the saved session alone.
        let lock: String = store.dir.to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        // On every normal window of this profile. A window's mark has less room than a mutex's name.
        let mark = HSTRING::from(format!("hasty-{:x}", { let mut h = DefaultHasher::new(); h.write(lock.to_lowercase().as_bytes()); h.finish() }));
        let owner = if args.private || args.fresh { None } else {
            let owner = CreateMutexW(None, false, &HSTRING::from(format!("Local\\hasty-{}", lock.to_lowercase())))?;
            let free = GetLastError() != ERROR_ALREADY_EXISTS;
            if !free {
                let _ = CloseHandle(owner);
            }
            free.then_some(owner)
        };
        let first = owner.is_some();
        // The first window may still be starting: it is given two seconds to listen.
        if !args.private && !args.fresh && !args.open.is_empty() && (0..if first { 1 } else { 20 }).any(|n| {
            std::thread::sleep(Duration::from_millis(if n == 0 { 0 } else { 100 }));
            hand_over(&mark, &args.open)
        }) {
            return Ok(());
        }

        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(window),
            hInstance: module,
            hIcon: LoadIconW(Some(module), PCWSTR(1 as _))?,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("Hasty"),
            ..Default::default()
        };
        RegisterClassExW(&class);
        let hwnd = CreateWindowExW(Default::default(), class.lpszClassName, w!("Hasty"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, None, None, Some(module), None)?;
        let text = paint::text_size();
        let scale = GetDpiForWindow(hwnd) as i32 * text / 100;
        // Screen readers name a field after the label made just before it; this one never shows.
        CreateWindowExW(Default::default(), w!("STATIC"), w!("Indirizzo o ricerca"), WS_CHILD, 0, 0, 0, 0, Some(hwnd), None, Some(module), None)?;
        let edit = CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 10, 10, Some(hwnd), Some(HMENU(1 as _)), Some(module), None)?;
        let tip = CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASSW, None, WS_POPUP | WINDOW_STYLE(TTS_NOPREFIX | TTS_ALWAYSTIP), 0, 0, 0, 0, Some(hwnd), None, Some(module), None)?;

        let settings: Settings = store.load("impostazioni.json");
        let bookmarks: Vec<Page> = store.load("preferiti.json");
        let last: std::io::Result<Session> = if first { store.read("sessione.json") } else { Ok(Session::default()) };
        // Not to be written over when it could not be read.
        let (owner, unread) = if last.is_ok() { (owner, false) } else { (None, true) };
        let mut session = last.unwrap_or_default();
        // Its own pages had another scheme until it was called Hasty.
        for p in &mut session.tabs {
            if let Some(rest) = p.url.strip_prefix("haste://") {
                p.url = format!("hasty://{rest}");
            }
        }
        let zooms = RefCell::new(store.load("zoom.json"));
        tone::set(settings.tone);
        let theme = paint::theme(args.private, settings.look);
        let a: &'static App = Box::leak(Box::new(App {
            hwnd, edit, tip, first: Cell::new(owner), store,
            settings: RefCell::new(settings), bookmarks: RefCell::new(bookmarks),
            tabs: Default::default(), closed: Default::default(), active: Cell::new(0), next: Cell::new(1), env: Default::default(),
            layout: Default::default(), fonts: RefCell::new(Fonts::new(scale)), theme: Cell::new(theme), field: Cell::new(CreateSolidBrush(theme.field)), hinted: Cell::new(false),
            hover: Cell::new(Hit::None), down: Cell::new(Hit::None), ring: Cell::new(Hit::None), text: Cell::new(text), dragged: Cell::new(false), grab: Default::default(), held: Default::default(), motion: Default::default(), still: Cell::new(paint::still()), clock: clock(hwnd), ticking: Cell::new(false), stepped: Cell::new(Instant::now()), editing: Cell::new(false), away: Cell::new(false), falls: Default::default(), room: Default::default(), other: Default::default(), tries: Cell::new(0), life: Cell::new(0), unsaved: Cell::new(false), full: Cell::new(false), lent: Cell::new(false), permits: Default::default(), lists: Default::default(), slot: Default::default(), looked_for: Cell::new(Instant::now()), toned: Default::default(), relit: Default::default(), dresses: Default::default(), placed: Default::default(),
            memory: Default::default(), notice: Default::default(), start: Default::default(), bad: Default::default(), zooms, loads: Default::default(), saved: Default::default(), leaving: Default::default(), later: Default::default(),
            known: Default::default(), read: Default::default(), words: Default::default(), drop: Default::default(), asker: Default::default(), answer: Default::default(), offers: Default::default(), looked: Default::default(), finished: Default::default(), writing: Default::default(), origin: Default::default(), removed: Default::default(), sent: Default::default(), named: Default::default(), args,
        }));
        APP.with(|slot| { let _ = slot.set(a); });
        a.mark("process");

        SendMessageW(edit, WM_SETFONT, Some(WPARAM(a.fonts.borrow().text.0 as usize)), None);
        let _ = SetWindowSubclass(edit, Some(address), 1, 0);
        // Without this a long address is cut where it is pasted, and leads somewhere else.
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(0)), None);
        let mut tool = TTTOOLINFOW { cbSize: size_of::<TTTOOLINFOW>() as u32, uFlags: TTF_SUBCLASS | TTF_IDISHWND, hwnd, uId: hwnd.0 as usize, lpszText: PWSTR(-1isize as _), ..Default::default() };
        SendMessageW(tip, TTM_ADDTOOLW, None, Some(LPARAM(&mut tool as *mut _ as isize)));
        a.border();

        let mut open: Vec<Page> = if a.settings.borrow().restore { session.tabs } else { Vec::new() };
        let mut active = session.active.min(open.len().saturating_sub(1));
        for word in &a.args.open {
            if let Some(url) = a.outside(word) {
                open.push(Page { url, ..Default::default() });
                active = open.len() - 1;
            }
        }
        // A profile already in use never sees the welcome: once, it is offered the passwords on their own.
        let used = !a.bookmarks.borrow().is_empty() || a.store.has_history();
        if first && a.args.open.is_empty() && !a.settings.borrow().import_seen {
            if used {
                open.push(Page { url: pages::IMPORT.into(), ..Default::default() });
                active = open.len() - 1;
            }
            a.set("import_seen", "true");
        }
        if open.is_empty() {
            // The welcome comes back until it is dismissed or this profile has something of its own.
            let new = first && a.settings.borrow().welcome && !used;
            open.push(Page { url: if new { pages::WELCOME.into() } else { String::new() }, ..Default::default() });
        }
        a.tabs.borrow_mut().extend(open.into_iter().map(|page| Tab { id: a.number(), page, hidden: Some(Instant::now()), ..Default::default() }));
        a.active.set(active);
        if !a.args.private {
            let _ = SetPropW(hwnd, &mark, Some(HANDLE(1 as _)));
        }

        // Before the window shows: the engine takes a quarter of a second, and does it meanwhile.
        let start = || engine::start(&base.join("motore"), a.kept());
        if let Err(e) = start() {
            let why = |more: &str| Error::new(e.code(), format!("Manca il motore web WebView2 di Microsoft, che fa parte di Windows 11. Si reinstalla da go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{more}"));
            if engine::version().is_some() {
                return Err(why(&e.message()));
            }
            if MessageBoxW(None, w!("Manca WebView2, la parte di Windows che mostra le pagine.\n\nVuoi scaricarla da Microsoft e installarla adesso? Serve Internet e ci vuole qualche minuto."), w!("Hasty"), MB_YESNO | MB_ICONQUESTION) != IDYES {
                return Ok(());
            }
            install_engine().map_err(|m| why(&m))?;
            start().map_err(|e| why(&e.message()))?;
        }
        a.wake(a.current());

        let mut how = SW_SHOWDEFAULT;
        if let Some([l, t, r, b, max]) = session.window {
            let area = RECT { left: l, top: t, right: r, bottom: b };
            // A screen may have been unplugged since.
            if !MonitorFromRect(&area, MONITOR_DEFAULTTONULL).is_invalid() {
                let _ = SetWindowPos(hwnd, None, l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            if max == 1 {
                how = SW_SHOWMAXIMIZED;
            }
        }
        a.arrange();
        // While the engine starts: they are ready before the first page is.
        a.look_for_lists();
        let _ = ShowWindow(hwnd, how);
        a.mark("window");
        a.select(active);
        a.weigh();
        // The list costs as much as the window does: it comes once that is on screen.
        a.suggestions()?;
        if unread {
            a.notice("Non riesco a leggere le schede dell'ultima volta. Non le ho toccate: chiudi e riapri Hasty per ritrovarle.");
        }
        SetTimer(Some(hwnd), TICK, 10_000, None);
        a.mark("usable");
        // Nothing kept from the last time: the colours are not left to wait for the first tick.
        if tone::now() == tone::Tone::default() {
            a.look_at_desktop(Duration::ZERO);
        }

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if (m.message == WM_KEYDOWN || m.message == WM_SYSKEYDOWN) && (m.hwnd == hwnd || m.hwnd == edit) {
                if let Some(cmd) = engine::keys(m.wParam.0 as u32) {
                    a.run(cmd);
                    continue;
                }
                if a.key(&m) {
                    continue;
                }
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        Ok(())
    }
}

/// Microsoft's own small installer brings the engine, and shows how it goes.
fn install_engine() -> std::result::Result<(), String> {
    let file = offers::Net::open().and_then(|n| n.get("https://go.microsoft.com/fwlink/p/?LinkId=2124703", 16 << 20, 30_000)).filter(|f| f.starts_with(b"MZ"));
    let file = file.ok_or("Non riesco a scaricarla. Controlla la connessione e riprova.")?;
    // A folder of its own, made now: nothing else can be in there for it to load.
    let dir = std::env::temp_dir().join(format!("hasty-webview2-{}-{}", std::process::id(), store::now()));
    let exe = dir.join("MicrosoftEdgeWebview2Setup.exe");
    let done = std::fs::create_dir(&dir).and_then(|()| std::fs::write(&exe, file)).and_then(|()| std::process::Command::new(&exe).arg("/install").status());
    let _ = std::fs::remove_dir_all(&dir);
    match done {
        Ok(s) if s.success() || engine::version().is_some() => Ok(()),
        Ok(s) => Err(format!("L'installazione non è riuscita ({s}).")),
        Err(e) => Err(format!("L'installazione non è partita ({e}).")),
    }
}

/// What the bar can offer: the bookmarks, then the history.
fn known(marks: &[Page], past: &[Page], search: &str) -> Vec<Known> {
    let mut have = HashSet::new();
    marks.iter().map(|p| (p, false)).chain(past.iter().map(|p| (p, true)))
        .map(|(p, past)| {
            // A past search comes back as its words; its title would only add the engine's name.
            if let Some(words) = rules::searched(&p.url).filter(|_| past) {
                return (words, String::new(), true);
            }
            // Shown short only when the short form leads back to the same place.
            let short = rules::pretty(&p.url);
            let same = rules::resolve(short, search).is_some_and(|u| u.trim_end_matches('/') == p.url.trim_end_matches('/'));
            (if same { short } else { &p.url }.to_string(), p.title.clone(), false)
        })
        .filter(|(u, _, searched)| have.insert((u.clone(), *searched))).collect()
}

/// Popup menus take the window's theme only through these unnamed functions, in uxtheme since 1903.
fn menu_theme(dark: bool) {
    unsafe {
        let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let find = |n: usize| GetProcAddress(ux, windows::core::PCSTR(n as _));
        if let (Some(mode), Some(flush)) = (find(135), find(136)) {
            let mode: extern "system" fn(i32) -> i32 = std::mem::transmute(mode);
            let flush: extern "system" fn() = std::mem::transmute(flush);
            mode(if dark { 2 } else { 3 });
            flush();
        }
    }
}

impl App {
    /// Notes how long after the process began the start came to `what`; each is noted once, by who reads.
    pub fn mark(&self, what: &str) {
        let Some(file) = &self.args.times else { return };
        let (mut born, mut x, mut y, mut z) = Default::default();
        let ms = unsafe {
            let _ = GetProcessTimes(GetCurrentProcess(), &mut born, &mut x, &mut y, &mut z);
            let t = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
            t(GetSystemTimePreciseAsFileTime()).saturating_sub(t(born)) as f64 / 10_000.0
        };
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{ms:.1} {what}\n").as_bytes()));
    }

    fn number(&self) -> u32 {
        self.next.replace(self.next.get() + 1)
    }
    pub fn env(&self) -> Option<Env> {
        self.env.borrow().clone()
    }
    fn resolve(&self, text: &str) -> Option<String> {
        rules::resolve(text, &self.settings.borrow().search)
    }
    fn outside(&self, text: &str) -> Option<String> {
        rules::from_outside(text, &self.settings.borrow().search).map(|u| self.clean(u))
    }
    fn clean(&self, url: String) -> String {
        if self.settings.borrow().clean { rules::clean(&url) } else { url }
    }
    /// Changes tab `id`, if it is still there, and says whether it is the one on screen.
    fn tab<R>(&self, id: u32, f: impl FnOnce(&mut Tab) -> R) -> Option<(R, bool)> {
        let mut tabs = self.tabs.borrow_mut();
        let i = tabs.iter().position(|t| t.id == id)?;
        Some((f(&mut tabs[i]), i == self.active.get()))
    }
    fn current(&self) -> u32 {
        self.tabs.borrow().get(self.active.get()).map_or(0, |t| t.id)
    }
    fn view(&self) -> Option<View> {
        self.tabs.borrow().get(self.active.get())?.engine.as_ref().map(|e| e.1.clone())
    }
    fn controller(&self) -> Option<Controller> {
        self.tabs.borrow().get(self.active.get())?.engine.as_ref().map(|e| e.0.clone())
    }
    fn url(&self) -> String {
        self.tabs.borrow().get(self.active.get()).map_or(String::new(), |t| t.page.url.clone())
    }

    /// The start page is showing.
    fn blank(&self) -> bool {
        self.tabs.borrow().get(self.active.get()).is_some_and(|t| t.page.url.is_empty() && t.engine.is_none() && !t.opening)
    }

    /// What belongs in the bar: the address on its way, or the page's own.
    fn shown(&self) -> String {
        self.tabs.borrow().get(self.active.get()).map_or(String::new(), |t| t.pending.clone().unwrap_or_else(|| t.page.url.clone()))
    }

    pub fn later(&self, what: Later) {
        self.later.borrow_mut().push_back(what);
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_LATER, WPARAM(0), LPARAM(0)) };
    }

    pub fn notice(&self, text: &str) {
        *self.notice.borrow_mut() = text.into();
        self.saved.take();
        self.arrange();
    }

    /// The engine's own list opens folders in Explorer, and cannot be told otherwise: who has
    /// RustExplorer finds it here.
    pub fn on_saved(&self, file: PathBuf) {
        // Something more serious said there stays.
        if self.saved.borrow().is_none() && !self.notice.borrow().is_empty() {
            return;
        }
        let Some(name) = file.file_name().filter(|_| folders::rust_explorer().is_some()) else { return };
        *self.notice.borrow_mut() = format!("Scaricato: {}", name.to_string_lossy());
        *self.saved.borrow_mut() = Some(file);
        self.arrange();
    }

    /// What that line offers to do, if anything.
    fn act(&self) -> &'static str {
        if self.saved.borrow().is_some() { "Apri in RustExplorer" } else if self.said() == rules::LOST { paint::ACT } else { "" }
    }

    /// What the line under the bar says: about the browser first, then about this page.
    fn said(&self) -> String {
        let notice = self.notice.borrow().clone();
        if notice.is_empty() { self.tabs.borrow().get(self.active.get()).map_or("", |t| t.fault).into() } else { notice }
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        self.stir();
    }

    /// Something may have to move: takes the first step now and asks for the next.
    fn stir(&self) {
        if self.step() && !self.ticking.replace(true) {
            let _ = self.clock.send(());
        }
    }

    fn frame(&self) {
        if self.step() {
            // Now, not when the queue is empty: a fast mouse would hold it back.
            let _ = unsafe { UpdateWindow(self.hwnd) };
            let _ = self.clock.send(());
        } else {
            self.ticking.set(false);
        }
    }

    /// One step of what moves; false when all is at rest.
    fn step(&self) -> bool {
        let gone = self.stepped.replace(Instant::now()).elapsed().as_secs_f32();
        // The first step does not wait for the screen, and a long stop is not made up for.
        let dt = if self.ticking.get() { gone.min(0.05) } else { 0.016 };
        // Called with the state in use: the next frame finds it free.
        let (Ok(layout), Ok(tabs), Ok(mut motion)) = (self.layout.try_borrow(), self.tabs.try_borrow(), self.motion.try_borrow_mut()) else { return true };
        if layout.width == 0 {
            return false;
        }
        let ids: Vec<u32> = tabs.iter().map(|t| t.id).collect();
        let active = self.active.get();
        let dirty = motion.step(dt, &Goal { layout: &layout, tabs: &ids, active, hover: self.hover.get(), progress: tabs.get(active).map_or(0, |t| t.progress), editing: self.editing.get(), held: self.held.get(), still: self.still.get() || self.theme.get().contrast });
        for r in &dirty {
            let _ = unsafe { InvalidateRect(Some(self.hwnd), Some(&r.win()), false) };
        }
        !dirty.is_empty()
    }

    fn save_soon(&self) {
        // Not put off again: a title that blinks every second would do it forever.
        if !self.unsaved.replace(true) {
            unsafe { SetTimer(Some(self.hwnd), SAVE, 1500, None) };
        }
    }

    fn save_session(&self) {
        if self.first.get().is_none() {
            return;
        }
        let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let known = unsafe { GetWindowPlacement(self.hwnd, &mut place) }.is_ok();
        let r = place.rcNormalPosition;
        let session = {
            let tabs = self.tabs.borrow();
            let kept = |t: &&Tab| !t.page.url.is_empty() && t.page.url != pages::WELCOME;
            Session {
                tabs: tabs.iter().filter(kept).map(|t| t.page.clone()).collect(),
                active: tabs.iter().take(self.active.get()).filter(kept).count(),
                window: known.then_some([r.left, r.top, r.right, r.bottom, (place.showCmd == SW_SHOWMAXIMIZED.0 as u32) as i32]),
            }
        };
        self.keep(self.store.save("sessione.json", &session));
    }

    /// Says so when something could not be written.
    fn keep(&self, done: std::io::Result<()>) {
        if let Err(e) = done {
            self.notice(&format!("Non riesco a salvare. Controlla che sul disco ci sia spazio e riprova. ({e})"));
        }
    }

    // ---- What the engine reports ----

    pub fn engine_ready(&self, env: Result<Env>) {
        match env {
            Ok(env) => {
                self.mark("environment");
                *self.env.borrow_mut() = Some(env);
                self.wake(self.current());
            }
            Err(e) if self.follows(&e) => {}
            Err(e) => self.try_again(&format!("WebView2, la parte di Windows che mostra le pagine, non parte ({}).", e.code())),
        }
    }

    pub fn tab_ready(&self, id: u32, made: Result<(Controller, View)>, popup: bool) {
        self.mark("controller");
        if made.as_ref().is_err_and(|e| self.follows(e)) {
            return;
        }
        if let Some((true, _)) = self.tab(id, |t| std::mem::take(&mut t.warming) && !t.opening) {
            // Nobody asked for it yet, so a failure says nothing: the address entered will try again.
            // Not hidden: it has no size, so it covers nothing, and hidden it would draw its first page later.
            if let Ok(e) = made {
                let left = self.tab(id, |t| if t.hidden.is_some() { Some(e) } else { t.spare = Some(e); None });
                if let Some((Some((c, _)), _)) = left {
                    let _ = unsafe { c.Close() };
                }
            }
            return;
        }
        let (ctl, view) = match made {
            Ok(x) => x,
            Err(e) => {
                self.tab(id, |t| (t.opening, t.progress) = (false, 0));
                let why = format!("Questa scheda non si è aperta ({}).", e.code());
                // The page that asked for a window has had its answer: only our own tabs can be tried again.
                return if popup { self.notice(&why) } else { self.try_again(&why) };
            }
        };
        if self.tries.replace(0) > 0 {
            self.notice("");
        }
        let Some(((url, old), front)) = self.tab(id, |t| {
            t.opening = false;
            engine::mute(&view, t.muted);
            let old = t.engine.replace((ctl.clone(), view.clone()));
            t.guarded = false;
            t.dressed.clear();
            // Typed while the tab was being made; a page's own window is already on its way.
            (t.pending.clone().or((!popup).then(|| t.page.url.clone())), old)
        }) else {
            // Closed while it was being made.
            let _ = unsafe { ctl.Close() };
            return;
        };
        // Two starts crossed: the first page area would stay, unseen.
        if let Some((c, _)) = old {
            let _ = unsafe { c.Close() };
        }
        let settings = self.settings.borrow().clone();
        if engine::apply(&view, &settings).is_err() {
            self.notice("WebView2, la parte di Windows che mostra le pagine, è vecchia: alcune protezioni sono spente. Si aggiorna da sola: riavvia il PC con Internet attivo.");
        }
        self.guard();
        if !popup {
            engine::ground(&ctl, self.theme.get().bar);
        }
        engine::show(&ctl, front && !self.minimised());
        self.arrange();
        if let Some(url) = url {
            self.navigate(id, &view, &url);
        }
        if front && !self.editing.get() {
            let _ = unsafe { ctl.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
        }
    }

    pub fn on_address(&self, id: u32, url: String) {
        let changed = self.tab(id, |t| {
            t.pending = None;
            if t.fresh && url == "about:blank" {
                return;
            }
            t.fresh = false;
            if t.page.url != url {
                t.page = Page { url, title: std::mem::take(&mut t.page.title), at: 0 };
            }
        });
        if let Some((_, true)) = changed {
            self.show_address();
        }
        self.save_soon();
        self.redraw();
    }

    pub fn on_moves(&self, id: u32, back: bool, forward: bool) {
        self.tab(id, |t| {
            (t.back, t.forward) = (back, forward);
            if back {
                // Somewhere new since it was loaded again: nothing is ahead any more.
                t.trail.next.clear();
            }
        });
        self.redraw();
    }

    pub fn on_title(&self, id: u32, title: String) {
        if let Some((_, true)) = self.tab(id, |t| t.page.title = title) {
            self.name_window();
        }
        self.save_soon();
        self.redraw();
    }

    pub fn on_leaving(&self, id: u32, trip: u64, new_page: bool) {
        self.tab(id, |t| {
            (t.progress, t.trip, t.new_page, t.refused) = (1, trip, new_page, 0);
            (t.asleep, t.typed) = (false, false);
            // The engine brings back what was written there.
            t.wrote |= !new_page && t.ever_wrote;
        });
        self.redraw();
    }

    pub fn on_arriving(&self, id: u32, failed: bool) {
        let at = self.tab(id, |t| {
            (t.progress, t.failed, t.fault, t.used) = (2, failed, "", None);
            if t.new_page {
                t.wrote = false;
                if let Some(trail) = t.step.take() {
                    t.trail = trail;
                }
            }
            (t.engine.clone(), t.page.url.clone(), t.scroll.take())
        });
        if let Some(((Some((c, v)), url, place), front)) = at {
            if let Some((_, to)) = place.filter(|p| p.0 == url && p.1 != (0, 0) && !failed) {
                let _ = engine::scroll(&v, to);
            }
            engine::zoom(&c, self.zoom(&url));
            // Sites count on white under them.
            engine::ground(&c, if url.starts_with("hasty://") { self.theme.get().bar } else { COLORREF(0xffffff) });
            if front {
                self.arrange();
            }
        }
        self.redraw();
    }

    pub fn on_load(&self, load: engine::Load) {
        let before = self.loads.take();
        let mut now: Vec<_> = before.into_iter().filter(engine::running).collect();
        now.push(load);
        *self.loads.borrow_mut() = now;
    }

    /// Changed on the page itself, with the wheel.
    pub fn on_zoom(&self, id: u32, percent: i32) {
        if id == self.current() {
            self.set_zoom(percent);
        }
    }

    /// The address was a file. A tab that has shown nothing yet goes back to having no address.
    pub fn on_download(&self, id: u32) {
        self.tab(id, |t| {
            (t.progress, t.pending, t.step) = (0, None, None);
            if t.fresh {
                t.page = Page::default();
            }
        });
        self.redraw();
    }

    /// False when `trip` is not the journey the tab is on any more.
    pub fn on_loaded(&self, id: u32, trip: u64, ok: bool, fault: &'static str) -> bool {
        let page = self.tab(id, |t| {
            (t.trip == trip).then(|| {
                t.progress = 0;
                // A step that led to no page, such as one to a download, was not taken.
                t.step = None;
                // The engine tries again by itself and gives up without a reason: the first one stays.
                if !fault.is_empty() && (fault != rules::LOST || rules::archived(&t.page.url).is_some()) {
                    t.fault = fault;
                }
                t.page.at = store::now();
                t.page.clone()
            })
        });
        let Some((Some(page), front)) = page else { return false };
        self.mark("page");
        if front && !fault.is_empty() {
            self.arrange();
        }
        if ok && self.sent.borrow().as_ref().is_some_and(|s| s.0 == id) {
            if let Some(v) = self.tab(id, |t| t.engine.as_ref().map(|e| e.1.clone())).and_then(|v| v.0) {
                let _ = engine::still_asks(&v, move |yes| if !yes { app().on_entered(id) });
            }
        }
        self.weigh();
        let web = page.url.starts_with("http://") || page.url.starts_with("https://");
        if ok && web && !self.args.private && self.settings.borrow().history {
            self.keep(self.store.add_visit(&page));
        }
        self.redraw();
        true
    }

    pub fn on_frame(&self, id: u32, frame: &engine::Frame) {
        self.tab(id, |t| {
            t.frames.retain(|f| !engine::gone(f));
            t.frames.push(frame.clone());
        });
    }

    fn everywhere(&self, js: &str) {
        let frames = self.tab(self.current(), |t| t.frames.clone()).map_or(Vec::new(), |t| t.0);
        self.with(|v| { engine::everywhere(v, &frames, js); Ok(()) });
    }

    /// What every page is given for its links: fetched as they are pressed, and clean if so set.
    pub fn press_script(&self) -> String {
        let names = if self.settings.borrow().clean { serde_json::json!(rules::TRACKERS).to_string() } else { "null".into() };
        include_str!("../assets/press.js").replace("TRACKERS", &names)
    }

    pub fn on_audio(&self, id: u32, on: bool) {
        self.tab(id, |t| {
            t.audio = on;
            // Its rest is counted from the last sound: between two songs it is not idle.
            t.hidden = t.hidden.map(|_| Instant::now());
        });
        self.redraw();
    }

    pub fn on_wrote(&self, id: u32) {
        self.tab(id, |t| (t.wrote, t.ever_wrote) = (true, true));
    }

    pub fn on_use(&self, id: u32) {
        self.tab(id, |t| t.used = Some(Instant::now()));
    }

    pub fn on_icon(&self, id: u32, png: Option<IStream>) {
        let icon = png.and_then(|p| paint::icon(&p, px(16, self.scale())).ok());
        self.tab(id, |t| t.icon = icon);
        self.redraw();
    }

    pub fn on_bad_certificate(&self, url: &str) {
        self.bad.borrow_mut().insert(rules::host(url).to_string());
        self.redraw();
    }

    pub fn on_asleep(&self, id: u32, ok: bool, left: engine::Left) {
        self.tab(id, |t| {
            // It may have come back to the front meanwhile.
            t.asleep = ok && t.hidden.is_some();
            (t.typed, t.left) = (left.holds, left);
            if !ok {
                // Asked again after the same wait, not at every turn.
                t.hidden = t.hidden.map(|_| Instant::now());
            }
        });
        self.redraw();
    }

    /// A video leaves the full screen as it found it, which F11 may have asked for.
    pub fn on_full_screen(&self, id: u32, on: bool) {
        if id == self.current() && (if on { !self.full.get() } else { self.lent.get() }) {
            self.full_screen(on);
            self.lent.set(on);
        }
    }

    pub fn open_from_page(&self, id: u32, opener: Opener) {
        let behind = engine::behind();
        let at = {
            let tabs = self.tabs.borrow();
            let i = tabs.iter().position(|t| t.id == id).map_or(0, |i| i + 1);
            // After those already opened from the same page: they stay in the order they were clicked.
            i + tabs[i..].iter().take_while(|t| t.opener == id).count()
        };
        let new = self.number();
        self.tabs.borrow_mut().insert(at, Tab { id: new, opener: id, opening: true, progress: 1, hidden: behind.then(Instant::now), ..Default::default() });
        if behind {
            if at <= self.active.get() {
                self.active.set(self.active.get() + 1);
            }
            self.arrange();
        } else {
            self.select(at);
        }
        if let Some(env) = self.env() {
            if let Err(e) = engine::open(&env, self.hwnd, new, &self.args.profile, self.args.private, Some(opener)) {
                self.tab_ready(new, Err(e), true);
            }
        }
    }

    // ---- Tabs ----

    /// Gives tab `id` its page area, when it has an address and no page yet.
    fn wake(&self, id: u32) {
        let Some(env) = self.env() else { return };
        let Some(((spare, make), _)) = self.tab(id, |t| {
            if t.engine.is_some() || t.opening {
                return (None, false);
            }
            t.fresh = true;
            t.step = Some(t.trail.clone());
            if t.page.url.is_empty() {
                let make = !t.warming && t.spare.is_none();
                t.warming |= make;
                return (None, make);
            }
            (t.opening, t.progress) = (true, 1);
            let spare = t.spare.take();
            let make = spare.is_none() && !t.warming;
            (spare, make)
        }) else { return };
        if let Some(e) = spare {
            self.tab_ready(id, Ok(e), false);
        } else if make {
            if let Err(e) = engine::open(&env, self.hwnd, id, &self.args.profile, self.args.private, None) {
                self.tab_ready(id, Err(e), false);
            }
        }
    }

    fn select(&self, i: usize) {
        let i = i.min(self.tabs.borrow().len().saturating_sub(1));
        self.active.set(i);
        let (mut hide, mut spare) = (Vec::new(), Vec::new());
        let (id, shown, blank) = {
            let mut tabs = self.tabs.borrow_mut();
            for (n, t) in tabs.iter_mut().enumerate() {
                if n != i && t.hidden.is_none() {
                    t.hidden = Some(Instant::now());
                    hide.extend(t.engine.as_ref().map(|e| e.0.clone()));
                    spare.extend(t.spare.take());
                }
            }
            let t = &mut tabs[i];
            (t.hidden, t.asleep) = (None, false);
            (t.id, t.engine.as_ref().map(|e| e.0.clone()), t.page.url.is_empty() && !t.opening)
        };
        for (c, _) in spare {
            let _ = unsafe { c.Close() };
        }
        if blank {
            self.fill_start();
        }
        if self.lent.take() || blank {
            self.full_screen(false);
        }
        // The new page shows before the old one goes, so nothing flashes between them.
        self.arrange();
        if let Some(c) = &shown {
            engine::zoom(c, self.zoom(&self.url()));
            engine::show(c, !self.minimised());
        }
        for c in &hide {
            engine::show(c, false);
        }
        self.editing.set(false);
        self.show_address();
        self.name_window();
        unsafe {
            if blank {
                let _ = SetFocus(Some(self.edit));
                // Windows says nothing when the field had the keyboard already.
                self.start_editing();
            } else if let Some(c) = shown {
                let _ = c.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            } else {
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        self.wake(id);
        self.save_soon();
        self.redraw();
    }

    fn new_tab(&self, url: &str, at: usize) {
        let page = Page { url: url.into(), ..Default::default() };
        self.tabs.borrow_mut().insert(at, Tab { id: self.number(), page, ..Default::default() });
        self.select(at);
    }

    /// Addresses from another program: each in a tab of its own, and the window in front.
    fn open_links(&self, words: &[String]) {
        unsafe {
            if self.minimised() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd);
        }
        for url in words.iter().filter_map(|w| self.outside(w)) {
            let end = self.tabs.borrow().len();
            self.new_tab(&url, end);
        }
    }

    /// Puts Hasty among the browsers of Windows and opens the page where one is chosen, or takes it out.
    fn browser(&self, on: bool) {
        match if on { defaults::register(defaults::ROOT) } else { defaults::unregister(defaults::ROOT) } {
            Err(e) => self.notice(&format!("Windows non accetta la modifica: {}", e.message())),
            Ok(()) if on && !defaults::choose() => self.notice("Apri le Impostazioni di Windows, poi App e App predefinite, e scegli Hasty."),
            Ok(()) => {}
        }
        self.with(|v| unsafe { v.Reload() });
    }

    /// Closes the tabs, or the whole window, unless a page warns and the user stays.
    fn close(&self, ids: &[u32], window: bool) {
        // One that rests with nothing written in it may be unloaded at any time, so it has no say.
        let ask: Vec<(u32, View)> = self.tabs.borrow().iter().filter(|t| (window || ids.contains(&t.id)) && (!t.asleep || t.typed))
            .filter_map(|t| Some((t.id, t.engine.as_ref()?.1.clone()))).collect();
        {
            let mut leaving = self.leaving.borrow_mut();
            let l = leaving.get_or_insert_with(Leaving::default);
            l.tabs.extend(ids);
            l.window |= window;
            l.silent.extend(ask.iter().map(|a| a.0));
        }
        // A page that is stuck does not get to hold the window.
        unsafe { SetTimer(Some(self.hwnd), LEAVE, 3000, None) };
        for (id, view) in &ask {
            if engine::warns(*id, view).is_err() {
                self.on_warns(*id, false);
            }
        }
        if ask.is_empty() {
            self.leave_pages(false);
        }
    }

    pub fn on_warns(&self, id: u32, yes: bool) {
        if let Some(l) = self.leaving.borrow_mut().as_mut() {
            l.silent.retain(|s| *s != id);
            if yes {
                l.warned.push(id);
            }
            if l.silent.is_empty() {
                self.later(Later::Leave);
            }
        }
    }

    /// Every page has answered, or `late` is true and the silent ones will not.
    fn leave_pages(&self, late: bool) {
        if !late && self.leaving.borrow().as_ref().is_none_or(|l| !l.silent.is_empty()) {
            return;
        }
        let _ = unsafe { KillTimer(Some(self.hwnd), LEAVE) };
        let Some(l) = self.leaving.take() else { return };
        let place = |id: &u32| self.tabs.borrow().iter().position(|t| t.id == *id);
        let (warned, stuck) = (l.warned.iter().find_map(place), l.silent.iter().find_map(place));
        if let Some(i) = warned.or(stuck) {
            self.select(i);
            let why = if warned.is_some() { "In questa pagina potrebbero esserci modifiche non salvate." } else { "Questa pagina non risponde: quello che non hai salvato andrebbe perso." };
            if !self.sure(&format!("{why}\n\nChiudere lo stesso?")) {
                return;
            }
        }
        if l.window {
            return self.shut();
        }
        if l.tabs.len() > 1 {
            // Onto a tab that stays, or each one closed would load the next.
            let stay = {
                let tabs = self.tabs.borrow();
                let stays = |i: &usize| !l.tabs.contains(&tabs[*i].id);
                let i = self.active.get();
                if stays(&i) { None } else { (0..i).rev().find(stays).or_else(|| (i..tabs.len()).find(stays)) }
            };
            if let Some(i) = stay {
                self.select(i);
            }
        }
        let mut n = 0;
        for id in &l.tabs {
            if let Some(i) = place(id) {
                self.close_tab(i);
                n += 1;
            }
        }
        if n > 1 {
            self.notice(&format!("{n} schede chiuse. Ctrl+Maiusc+T le riapre, una alla volta."));
        }
    }

    fn shut(&self) {
        self.save_session();
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        // The engine takes its time to close: opened again meanwhile, Hasty must find its session free.
        if let Some(owner) = self.first.take() {
            let _ = unsafe { CloseHandle(owner) };
        }
        let open: Vec<Controller> = self.tabs.borrow_mut().iter_mut().flat_map(|t| t.engine.take().into_iter().chain(t.spare.take())).map(|e| e.0).collect();
        for c in open {
            let _ = unsafe { c.Close() };
        }
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }

    /// Closes the tab at place `i`, when its page has nothing against it.
    fn close_at(&self, i: usize) {
        let id = self.tabs.borrow().get(i).map(|t| t.id);
        if let Some(id) = id {
            self.close(&[id], false);
        }
    }

    fn notifications(&self, id: u32, q: engine::Question) {
        let ask = q.clicked() && id == self.current();
        let _ = q.answer(ask.then(|| self.sure(&format!("{} vuole mandarti notifiche.\n\nPermetterlo? Potrai cambiare idea nelle Impostazioni.", rules::pretty(&q.site())))));
    }

    /// Closes for good, without asking.
    fn close_tab(&self, i: usize) {
        if i >= self.tabs.borrow().len() {
            return;
        }
        let gone = self.tabs.borrow_mut().remove(i);
        for (c, _) in gone.engine.iter().chain(&gone.spare) {
            let _ = unsafe { c.Close() };
        }
        if !gone.page.url.is_empty() {
            let mut closed = self.closed.borrow_mut();
            closed.push(gone.page.clone());
            if closed.len() > 100 {
                closed.remove(0);
            }
        }
        let active = self.active.get();
        if self.tabs.borrow().is_empty() {
            let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            // Something to stand on until the window goes.
            self.tabs.borrow_mut().push(Tab { id: self.number(), ..Default::default() });
            self.active.set(0);
        } else if i == active {
            // Once the pages opened from the same one are over, back to that one: signing in ends like this.
            let next = {
                let tabs = self.tabs.borrow();
                let beside = gone.opener == 0 || tabs.get(i).is_some_and(|t| t.opener == gone.opener);
                tabs.iter().position(|t| !beside && t.id == gone.opener).unwrap_or(i)
            };
            self.select(next);
        } else {
            if i < active {
                self.active.set(active - 1);
            }
            self.arrange();
            self.save_soon();
        }
    }

    fn go(&self, url: &str) {
        // What was said was about something else.
        self.notice("");
        let id = self.current();
        let view = self.view();
        self.tab(id, |t| {
            if view.is_some() || t.opening {
                t.pending = Some(url.into());
            } else {
                t.page = Page { url: url.into(), ..Default::default() };
                t.icon = None;
            }
        });
        self.editing.set(false);
        self.show_address();
        match view {
            Some(v) => self.navigate(id, &v, url),
            // It had given up: `engine_ready` opens the tab.
            None if self.env().is_none() => self.start_engine(),
            None => self.wake(id),
        }
        self.arrange();
        self.focus_page();
    }

    fn navigate(&self, id: u32, view: &View, url: &str) {
        if engine::navigate(view, url).is_err() {
            self.on_download(id);
            self.show_address();
            self.notice("Questo indirizzo non è valido.");
        }
    }

    fn focus_page(&self) {
        unsafe {
            match self.controller() {
                Some(c) => { let _ = c.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC); }
                None => { let _ = SetFocus(Some(self.hwnd)); }
            }
        }
    }

    /// Opens one of the browser's own pages, going back to it when it is already open.
    fn own(&self, name: &str) {
        let url = format!("hasty://{name}/");
        let there = self.tabs.borrow().iter().position(|t| t.page.url == url);
        match there {
            Some(i) => {
                self.select(i);
                if let Some(v) = self.view() {
                    let _ = unsafe { v.Reload() };
                }
            }
            None if self.url().is_empty() => self.go(&url),
            None => self.new_tab(&url, self.active.get() + 1),
        }
    }

    /// Puts to sleep, or unloads, the tabs nobody is looking at.
    fn rest_tabs(&self, now: bool) {
        let mut ram = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = unsafe { GlobalMemoryStatusEx(&mut ram) };
        let free = self.args.free.unwrap_or(ram.ullAvailPhys * 100 / ram.ullTotalPhys.max(1));
        self.room.set(rules::room(free, self.room.get()));
        let (after, mode) = { let s = self.settings.borrow(); (s.sleep_after, s.mode) };
        let (mut sleep, mut drop, mut give) = (Vec::new(), Vec::new(), Vec::new());
        for t in self.tabs.borrow_mut().iter_mut() {
            let (Some(since), Some((_, v))) = (t.hidden, &t.engine) else { continue };
            let idle = since.elapsed().as_secs() / self.args.minute;
            let next = if now && !t.busy() && !t.asleep { Rest::Sleep } else { rules::rest(idle, t.asleep, t.busy(), t.typed, self.room.get(), after, mode) };
            match next {
                Rest::Keep => {}
                Rest::Sleep => sleep.push((t.id, v.clone(), t.wrote)),
                Rest::Unload => drop.extend(t.unload()),
                Rest::Give => give.push((since, t.id)),
            }
        }
        give.sort();
        // One at a time, looking again after each; all of them only when there is no time for that.
        for (_, id) in give.into_iter().take(if self.room.get() == Room::Critical { usize::MAX } else { 1 }) {
            drop.extend(self.tab(id, |t| t.unload()).and_then(|t| t.0));
        }
        for (id, v, wrote) in sleep {
            let _ = engine::sleep(id, &v, wrote);
        }
        for c in drop {
            let _ = unsafe { c.Close() };
        }
    }

    fn engine_gone(&self) {
        self.life.set(self.life.get() + 1);
        self.env.take();
        let dead: Vec<_> = self.tabs.borrow_mut().iter_mut().flat_map(|t| {
            (t.warming, t.opening, t.pending) = (false, false, None);
            t.unload().into_iter().chain(t.spare.take().map(|e| e.0))
        }).collect();
        drop(dead);
        if !rules::again(&mut self.falls.borrow_mut(), store::now()) {
            return self.notice("Le pagine continuano a chiudersi per un errore. Premi Ricarica per riprovare; se non basta, riavvia il PC.");
        }
        self.notice("Le pagine si sono chiuse per un errore. Ricarico questa; le altre tornano quando le apri.");
        self.start_engine();
    }

    /// The page's own process fell. The one on screen loads again; the others when they are opened.
    fn page_gone(&self, id: u32) {
        if let Some((Some((c, _)), _)) = self.tab(id, |t| t.spare.take()) {
            let _ = unsafe { c.Close() };
            return;
        }
        let Some(((gone, again), front)) = self.tab(id, |t| {
            t.audio = false;
            let gone = if t.hidden.is_some() { t.unload() } else { None };
            (gone, rules::again(&mut t.falls, store::now()))
        }) else { return };
        if let Some(c) = gone {
            let _ = unsafe { c.Close() };
        } else if front && again {
            self.run(Cmd::Reload);
        } else if front {
            self.notice("Questa pagina continua a chiudersi. Premi Ricarica per riprovare.");
        }
        self.redraw();
    }

    /// An engine that is closing, being updated or short of memory refuses for a while: ask again
    /// after 0.5, 1, 2, 4 and 8 seconds, then say `why` and leave it to the user.
    fn try_again(&self, why: &str) {
        let n = self.tries.get();
        if n == 5 {
            self.tries.set(0);
            return self.notice(&format!("{why} Premi Ricarica per riprovare; se non basta, riavvia il PC."));
        }
        self.tries.set(n + 1);
        self.notice("Le pagine non rispondono ancora: riprovo da solo.");
        unsafe { SetTimer(Some(self.hwnd), AGAIN, 500 << n, None) };
    }

    /// Whether the engine keeps the pages left behind, for Back.
    fn kept(&self) -> bool {
        (self.settings.borrow().mode == rules::FAST) != self.other.get()
    }

    /// The windows of all the profiles share one engine, which has only one way of working at a time.
    /// Says whether `e` was that, and starts it again as the others have it.
    fn follows(&self, e: &Error) -> bool {
        if e.code() != ERROR_INVALID_STATE.to_hresult() || self.other.replace(true) {
            return false;
        }
        self.env.take();
        // Each asks for its page area again.
        self.tabs.borrow_mut().iter_mut().for_each(|t| (t.warming, t.opening) = (false, false));
        self.start_engine();
        true
    }

    pub fn on_new_engine(&self) {
        self.notice("Windows ha aggiornato il motore delle pagine. Chiudi e riapri Hasty per usare la versione nuova.");
    }

    fn start_engine(&self) {
        if let Some(base) = self.store.dir.ancestors().nth(2) {
            if let Err(e) = engine::start(&base.join("motore"), self.kept()) {
                self.try_again(&format!("WebView2, la parte di Windows che mostra le pagine, non riparte ({}).", e.code()));
            }
        }
    }

    // ---- Commands ----

    pub fn run(&self, cmd: Cmd) {
        let (i, n) = (self.active.get(), self.tabs.borrow().len());
        if matches!(cmd, Cmd::Reload | Cmd::HardReload) && !self.notice.borrow().is_empty() {
            self.notice("");
        }
        match cmd {
            Cmd::NewTab => self.new_tab("", i + 1),
            Cmd::CloseTab => self.close_at(i),
            Cmd::ReopenTab => {
                let page = self.closed.borrow_mut().pop();
                if let Some(p) = page {
                    self.new_tab(&p.url, i + 1);
                }
            }
            Cmd::NextTab => self.select((i + 1) % n),
            Cmd::PrevTab => self.select((i + n - 1) % n),
            Cmd::GoTab(k) => if k < n { self.select(k) },
            Cmd::LastTab => self.select(n - 1),
            Cmd::NewWindow => self.window(false),
            Cmd::PrivateWindow => self.window(true),
            Cmd::Address => {
                if self.full.get() {
                    self.full_screen(false);
                }
                unsafe {
                    let _ = SetFocus(Some(self.edit));
                    SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
            }
            Cmd::Back => self.travel(true),
            Cmd::Forward => self.travel(false),
            Cmd::Reload if self.env().is_none() => self.start_engine(),
            Cmd::Reload if self.view().is_none() => self.wake(self.current()),
            Cmd::Reload | Cmd::HardReload if self.tabs.borrow()[i].fresh => {
                // The page never came: there is nothing to load again but its address.
                let url = self.url();
                if let Some(v) = self.view().filter(|_| !url.is_empty()) {
                    self.navigate(self.current(), &v, &url);
                }
            }
            Cmd::Reload => self.with(|v| unsafe { v.Reload() }),
            Cmd::Stop => self.with(|v| unsafe { v.Stop() }),
            Cmd::HardReload => if let Some(v) = self.view() { engine::hard_reload(&v) },
            Cmd::Star => self.star(),
            Cmd::Shield => self.shield_menu(),
            Cmd::History => self.own("cronologia"),
            Cmd::Bookmarks => self.own("preferiti"),
            Cmd::Passwords => self.own("password"),
            Cmd::Settings => self.own("impostazioni"),
            Cmd::Memory => self.own("memoria"),
            Cmd::Help => self.own("aiuto"),
            Cmd::Downloads => match self.view() {
                Some(v) => engine::downloads(&v),
                // The list belongs to a page: without one, the folder the files are in.
                None => folders::downloads(),
            },
            Cmd::FullScreen => self.full_screen(!self.full.get()),
            Cmd::DevTools => self.with(|v| unsafe { v.OpenDevToolsWindow() }),
            Cmd::Print => self.with(engine::print),
            Cmd::SleepOthers => {
                self.rest_tabs(true);
                self.redraw();
            }
            Cmd::Mute => self.mute(i),
            Cmd::Speed(step) => self.everywhere(&include_str!("../assets/speed.js").replace("STEP", &step.to_string())),
            Cmd::Unlock => self.everywhere(include_str!("../assets/unlock.js")),
            Cmd::Zoom(step) => self.set_zoom(rules::zoom(self.zoom(&self.url()), step)),
            Cmd::TabList => {
                let names: Vec<(String, bool)> = self.tabs.borrow().iter()
                    .map(|t| (paint::title(&t.page.title, &t.page.url).chars().take(70).collect::<String>().replace('&', "&&"), true)).collect();
                if let Some(k) = self.popup(&names, Some(i), self.below(0)) {
                    self.select(k);
                }
            }
            Cmd::Quit => { let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }; }
            Cmd::Find => if let (Some(e), Some(v)) = (self.env(), self.view()) {
                self.focus_page();
                if engine::find(&e, &v).is_err() {
                    self.notice("Fai clic sulla pagina e premi Ctrl+F.");
                }
            },
            Cmd::Menu => self.menu_by_key(),
            Cmd::Area(back) => self.area(back),
        }
    }

    fn mute(&self, i: usize) {
        let (view, on) = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(t) = tabs.get_mut(i).filter(|t| !t.page.url.is_empty()) else { return };
            t.muted = !t.muted;
            (t.engine.as_ref().map(|e| e.1.clone()), t.muted)
        };
        if let Some(v) = view {
            engine::mute(&v, on);
        }
        self.redraw();
    }

    fn zoom(&self, url: &str) -> i32 {
        self.zooms.borrow().get(rules::host(url)).copied().unwrap_or(100)
    }

    /// For the site on screen, now and at every visit.
    fn set_zoom(&self, percent: i32) {
        let (url, Some(c)) = (self.url(), self.controller()) else { return };
        // Another window may have written since.
        let mut all = if self.args.private { self.zooms.borrow().clone() } else {
            match self.store.read("zoom.json") { Ok(z) => z, Err(e) => return self.keep(Err(e)) }
        };
        if percent == 100 { all.remove(rules::host(&url)); } else { all.insert(rules::host(&url).into(), percent); }
        if !self.args.private {
            self.keep(self.store.save("zoom.json", &all));
        }
        *self.zooms.borrow_mut() = all;
        engine::zoom(&c, percent);
        self.arrange();
    }

    /// Closes the tabs from place `from` on, except tab `keep`.
    fn close_others(&self, keep: u32, from: usize) {
        let ids: Vec<u32> = self.tabs.borrow().iter().map(|t| t.id).collect();
        self.close(&ids.into_iter().skip(from).rev().filter(|id| *id != keep).collect::<Vec<_>>(), false);
    }

    fn tab_menu(&self, i: usize, at: POINT) {
        let (n, Some((id, url, muted))) = (self.tabs.borrow().len(), self.tabs.borrow().get(i).map(|t| (t.id, t.page.url.clone(), t.muted))) else { return };
        let page = !url.is_empty();
        let sound = if muted { "Riattiva l'audio" } else { "Togli l'audio" };
        let pick = self.popup(&[
            ("Ricarica", page), ("Duplica", page), (sound, page), ("", true),
            ("Chiudi", true), ("Chiudi le altre", n > 1), ("Chiudi quelle a destra", i + 1 < n), ("Riapri scheda chiusa", !self.closed.borrow().is_empty()),
        ], None, at);
        // The menu takes its time: the tab may have moved or gone.
        let Some(i) = self.tabs.borrow().iter().position(|t| t.id == id) else { return };
        match pick {
            Some(0) => { self.select(i); self.run(Cmd::Reload) }
            Some(1) => self.new_tab(&url, i + 1),
            Some(2) => self.mute(i),
            Some(4) => self.close_at(i),
            Some(5) => self.close_others(id, 0),
            Some(6) => self.close_others(id, i + 1),
            Some(7) => self.run(Cmd::ReopenTab),
            _ => {}
        }
    }

    /// Right click in the address bar.
    fn field_menu(&self, l: LPARAM) {
        let e = self.edit;
        let send = |m, w, l| unsafe { SendMessageW(e, m, Some(WPARAM(w)), Some(LPARAM(l))).0 };
        let picked = send(EM_GETSEL, 0, 0);
        let (some, undo) = (picked & 0xffff != picked >> 16 & 0xffff, send(EM_CANUNDO, 0, 0) != 0);
        let paste = unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_ok();
        let field = self.layout.borrow().field;
        let at = if l.0 == -1 { self.below(field.x) } else { POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 } };
        match self.popup(&[
            ("Annulla", undo), ("", true), ("Taglia", some), ("Copia", some), ("Incolla", paste), ("Incolla e vai", paste), ("", true), ("Seleziona tutto", true),
        ], None, at) {
            Some(0) => { send(EM_UNDO, 0, 0); }
            Some(2) => { send(WM_CUT, 0, 0); }
            Some(3) => { send(WM_COPY, 0, 0); }
            Some(4) => { send(WM_PASTE, 0, 0); }
            Some(5) => {
                send(EM_SETSEL, 0, -1);
                send(WM_PASTE, 0, 0);
                self.enter();
            }
            Some(7) => { send(EM_SETSEL, 0, -1); }
            _ => {}
        }
    }

    /// A point of the screen under the tabs, `x` from the window's left.
    fn below(&self, x: i32) -> POINT {
        let mut at = POINT { x, y: self.layout.borrow().strip };
        let _ = unsafe { ClientToScreen(self.hwnd, &mut at) };
        at
    }

    /// Asks with a menu: names and whether they can be picked (an empty one is a line). Gives the place.
    fn popup<S: AsRef<str>>(&self, names: &[(S, bool)], ticked: Option<usize>, at: POINT) -> Option<usize> {
        let pick = unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, (name, on)) in names.iter().enumerate() {
                let mut kind = if name.as_ref().is_empty() { MF_SEPARATOR } else if *on { MF_STRING } else { MF_GRAYED };
                if ticked == Some(i) {
                    kind |= MF_CHECKED;
                }
                let _ = AppendMenuW(menu, kind, i + 1, &HSTRING::from(name.as_ref()));
            }
            let pick = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, self.hwnd, None).0;
            let _ = DestroyMenu(menu);
            pick
        };
        self.point(Hit::None);
        (pick > 0).then(|| pick as usize - 1)
    }

    fn sure(&self, question: &str) -> bool {
        if self.minimised() {
            let _ = unsafe { ShowWindow(self.hwnd, SW_RESTORE) };
        }
        unsafe { MessageBoxW(Some(self.hwnd), &HSTRING::from(question), w!("Hasty"), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
    }

    /// One step along the tab's journey. The part before it was unloaded is ours, and lies outside
    /// the engine's: behind all of it, and ahead only while the engine is at its beginning.
    fn travel(&self, back: bool) {
        let ours = self.tab(self.current(), |t| {
            if back && t.back || !back && t.trail.next.is_empty() {
                return None;
            }
            let (url, trail) = t.trail.step(back, &t.page.url)?;
            t.step = Some(trail);
            Some(url)
        });
        self.with(|v| match ours.and_then(|o| o.0) {
            Some(url) => engine::replace(v, &url),
            None if back => unsafe { v.GoBack() },
            None => unsafe { v.GoForward() },
        });
    }

    fn with(&self, f: impl FnOnce(&View) -> Result<()>) {
        if let Some(v) = self.view() {
            let _ = f(&v);
        }
    }

    /// Each window is its own small process: one that fails takes no other with it.
    fn window(&self, private: bool) {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap_or_default());
        c.arg(if private { "--private" } else { "--new-window" }).arg(format!("--profile={}", self.args.profile));
        if let Some(d) = &self.args.data {
            c.arg(format!("--data={}", d.display()));
        }
        if let Err(e) = c.spawn() {
            self.notice(&format!("La finestra non si apre: {e}"));
        }
    }

    fn star(&self) {
        let page = self.tabs.borrow()[self.active.get()].page.clone();
        if page.url.is_empty() || page.url.starts_with("hasty://") {
            return;
        }
        // What the star shows decides, even if another window has changed the list since.
        let there = self.bookmarks.borrow().iter().any(|p| p.url == page.url);
        self.change_bookmarks(|list| {
            list.retain(|p| p.url != page.url);
            if !there {
                // First, so that a new tab shows it however many there are.
                list.insert(0, Page { at: store::now(), ..page });
            }
        });
        self.redraw();
    }

    /// False when the change did not reach the disk.
    fn change_bookmarks(&self, f: impl FnOnce(&mut Vec<Page>)) -> bool {
        // Another window may have changed the file since.
        let mut list: Vec<Page> = match self.store.read("preferiti.json") {
            Ok(list) => list,
            Err(e) => {
                self.keep(Err(e));
                return false;
            }
        };
        f(&mut list);
        let done = self.store.save("preferiti.json", &list);
        let saved = done.is_ok();
        *self.bookmarks.borrow_mut() = list;
        self.keep(done);
        saved
    }

    fn change_history(&self, f: impl FnOnce(&mut Vec<Page>)) {
        self.keep(self.store.read_history().and_then(|mut list| {
            f(&mut list);
            self.store.write_history(&list)
        }));
    }

    fn take_out(&self, list: &mut Vec<Page>, url: &str, star: bool) {
        if let Some(at) = list.iter().position(|p| p.url == url) {
            *self.removed.borrow_mut() = Some((star, at, list[at].clone()));
        }
        list.retain(|p| p.url != url);
    }

    fn put_back(&self) {
        let Some((star, at, page)) = self.removed.take() else { return };
        let put = |list: &mut Vec<Page>| if !list.iter().any(|p| p.url == page.url) {
            // The history is in order of time, and other pages may have come in since.
            let at = if star { at.min(list.len()) } else { list.iter().position(|p| p.at <= page.at).unwrap_or(list.len()) };
            list.insert(at, page);
        };
        if star { self.change_bookmarks(put); } else { self.change_history(put) }
    }

    /// Adds the ones that are not there yet and says how many they were.
    fn add_bookmarks(&self, new: Vec<Page>) {
        let (found, mut added) = (new.len(), 0);
        let saved = self.change_bookmarks(|list| {
            let mut have: HashSet<String> = list.iter().map(|p| p.url.clone()).collect();
            for p in new {
                if have.insert(p.url.clone()) {
                    list.push(p);
                    added += 1;
                }
            }
        });
        if saved {
            self.notice(&match added {
                0 if found == 0 => "Lì dentro non ho trovato preferiti.".into(),
                0 => "Nessun preferito nuovo: erano già tutti qui.".into(),
                n => format!("Preferiti aggiunti: {n}."),
            });
            self.with(|v| unsafe { v.Reload() });
        }
    }

    fn fill_start(&self) {
        let list = if self.args.private { Vec::new() } else {
            let mut list: Vec<Page> = self.store.load("preferiti.json");
            list.truncate(8);
            let have: HashSet<String> = list.iter().map(|p| p.url.clone()).collect();
            let recent = self.store.recent();
            list.extend(recent.into_iter().filter(|p| !have.contains(&p.url)).take(12 - list.len()));
            list
        };
        *self.start.borrow_mut() = list;
    }

    // ---- The blocker ----

    /// Whether the blocker works for the page at `url`.
    fn guards(&self, url: &str) -> bool {
        let s = self.settings.borrow();
        s.block_ads && !rules::among(url, &s.allow)
    }

    /// What becomes of a request made by tab `id`, from a frame at `from` when that is known.
    pub fn verdict(&self, id: u32, url: &str, from: &str, kind: &str) -> Verdict {
        let Some((page, _)) = self.tab(id, |t| t.page.url.clone()) else { return Verdict::Pass };
        if !self.guards(&page) {
            return Verdict::Pass;
        }
        let said = shield::check(self.lists.borrow().as_ref(), url, if from.starts_with("http") { from } else { &page }, kind);
        if said != Verdict::Pass {
            if let Some((_, true)) = self.tab(id, |t| t.refused += 1) {
                // Only its number: a page may have hundreds refused while it loads.
                if let Some(r) = self.layout.borrow().rect(Hit::Shield) {
                    let _ = unsafe { InvalidateRect(Some(self.hwnd), Some(&r.win()), false) };
                }
            }
        }
        said
    }

    fn look_for_lists(&self) {
        if self.settings.borrow().block_ads {
            let last = self.looked_for.replace(Instant::now()).elapsed();
            // Beside `profili`: every profile reads the same.
            shield::start(self.store.dir.join("../../filtri"), self.lists.borrow().is_some().then_some(last), self.hwnd, WM_LISTS, self.slot.clone());
        }
    }

    fn take_lists(&self) {
        let new = self.slot.lock().unwrap().take();
        if new.is_some() && self.settings.borrow().block_ads {
            *self.lists.borrow_mut() = new;
            self.dresses.borrow_mut().clear();
            self.dress_all();
            // Later than this somebody may be writing in the page.
            if self.relit.take() && self.looked_for.get().elapsed().as_secs() < 3 {
                self.run(Cmd::Reload);
            }
        }
    }

    /// Gives the pages already open what they would get if they began now. Loaded again, a page
    /// begins too soon for what is asked for only then.
    fn dress_all(&self) {
        let still: Vec<_> = self.tabs.borrow().iter().filter(|t| t.progress == 0).filter_map(|t| Some((t.id, t.engine.as_ref()?.1.clone(), t.page.url.clone()))).collect();
        for (id, view, url) in still {
            self.on_dress(id, &view, &url, true);
        }
    }

    /// Brings every page area in line with the setting.
    fn guard(&self) {
        let on = self.settings.borrow().block_ads;
        let late: Vec<View> = self.tabs.borrow_mut().iter_mut().filter(|t| t.guarded != on && t.engine.is_some()).filter_map(|t| {
            t.guarded = on;
            t.engine.as_ref().map(|e| e.1.clone())
        }).collect();
        for v in late {
            let _ = engine::guard(&v, on);
        }
    }

    fn outfit(&self, url: &str) -> Option<Rc<Dress>> {
        let key = url.split(['?', '#']).next().unwrap_or(url);
        if let Some(d) = self.dresses.borrow().get(key) {
            return Some(d.clone());
        }
        let d = Rc::new(shield::dress(self.lists.borrow().as_ref()?, url));
        let mut all = self.dresses.borrow_mut();
        if all.len() >= 32 {
            all.clear();
        }
        all.insert(key.into(), d.clone());
        Some(d)
    }

    /// A page (`top`) or a frame is about to begin at `url`: it gets the scripts of its site, and
    /// the ones of the page before are taken away.
    pub fn on_dress(&self, id: u32, view: &View, url: &str, top: bool) {
        let page = if top { url.to_string() } else { self.tab(id, |t| t.page.url.clone()).map_or(String::new(), |r| r.0) };
        let new = (url.starts_with("http") && self.guards(&page)).then(|| self.outfit(url)).flatten();
        let mut old = Vec::new();
        let mut wears = false;
        self.tab(id, |t| t.dressed.retain(|(d, name)| {
            let same = new.as_ref().is_some_and(|n| n.script == d.script);
            wears |= same;
            let stays = same || !top && new.as_ref().is_none_or(|n| n.host != d.host);
            if !stays {
                old.extend(name.clone());
            }
            stays
        }));
        for name in old {
            engine::undress(view, &name);
        }
        if let Some(d) = new.filter(|_| !wears) {
            self.tab(id, |t| t.dressed.push((d.clone(), None)));
            if engine::wear(id, view, d.clone()).is_err() {
                self.on_dressed(id, view, &d, None);
            }
        }
    }

    /// The scripts of the page and of its frames. Each does nothing on a site not its own, or where it already is.
    pub fn scripts(&self, id: u32) -> Vec<HSTRING> {
        self.tab(id, |t| t.dressed.iter().map(|(d, _)| HSTRING::from(&d.script)).collect()).map_or(Vec::new(), |r| r.0)
    }

    pub fn on_dressed(&self, id: u32, view: &View, dress: &Rc<Dress>, name: Option<String>) {
        let kept = self.tab(id, |t| {
            let i = t.dressed.iter().position(|(d, _)| Rc::ptr_eq(d, dress))?;
            match &name {
                Some(n) => t.dressed[i].1 = Some(n.clone()),
                None => { t.dressed.remove(i); }
            }
            Some(())
        });
        // Another page came before the engine answered.
        if let Some(name) = name.filter(|_| !kept.is_some_and(|k| k.0.is_some())) {
            engine::undress(view, &name);
        }
    }

    /// A page asks what to hide: the names of classes and of ids seen in it, then the frames and
    /// the pictures that stayed empty, as [kind, as written, address].
    pub fn on_names(&self, id: u32, place: &engine::Place, from: &str, said: &str) {
        type Asked = (Vec<String>, Vec<String>, Vec<(String, String, String)>);
        let Ok((classes, ids, places)) = serde_json::from_str::<Asked>(said) else { return };
        let page = self.tab(id, |t| t.page.url.clone()).map_or(String::new(), |r| r.0);
        if !self.guards(&page) {
            return;
        }
        let Some(dress) = self.outfit(from) else { return };
        let lists = self.lists.borrow();
        let Some(all) = lists.as_ref() else { return };
        let hide = shield::hides(all, &dress, &classes, &ids);
        let empty: Vec<_> = places.iter().filter(|(kind, _, url)| shield::check(Some(all), url, from, if kind == "img" { "image" } else { "subdocument" }) != Verdict::Pass).map(|(kind, raw, _)| (kind, raw)).collect();
        if !hide.is_empty() || !empty.is_empty() {
            engine::reply(place, &serde_json::json!({ "hasty": hide, "places": empty }));
        }
    }

    /// Off and on again, for this site or for all of them; the page is loaded again to show it.
    fn shield_menu(&self) {
        let url = self.url();
        let site = rules::host(&url).trim_start_matches("www.").to_string();
        let web = url.starts_with("http") && !site.is_empty();
        let (on, here) = (self.settings.borrow().block_ads, self.guards(&url));
        let refused = self.tab(self.current(), |t| t.refused).map_or(0, |r| r.0);
        let names = [
            (if on && here { format!("Richieste fermate in questa pagina: {refused}") } else { "Qui il blocco è spento".into() }, false),
            (String::new(), false),
            (if here || !on { format!("Spegni su {}", if web { &site } else { "questo sito" }) } else { format!("Riaccendi su {site}") }, on && web),
            (if on { "Spegni su tutti i siti" } else { "Accendi il blocco della pubblicità" }.into(), true),
        ];
        let at = self.layout.borrow().rect(Hit::Shield).unwrap_or_default();
        let mut at = POINT { x: at.x, y: at.y + at.h };
        let _ = unsafe { ClientToScreen(self.hwnd, &mut at) };
        let done = match self.popup(&names, None, at) {
            Some(2) => {
                let mut allow = self.settings.borrow().allow.clone();
                if here { allow.push(site) } else { allow.retain(|s| !rules::among(&url, std::slice::from_ref(s))) }
                self.set("allow", &allow.join(","))
            }
            Some(3) => self.set("block_ads", if on { "false" } else { "true" }),
            _ => None,
        };
        self.redraw();
        if done.is_some() && web {
            // Just turned on, the lists are still being read: the page is loaded again with them.
            self.relit.set(self.settings.borrow().block_ads && self.lists.borrow().is_none());
            if !self.relit.get() {
                self.run(Cmd::Reload);
            }
        }
    }

    pub fn own_page(&self, url: &str) -> (String, String) {
        let private = self.args.private;
        let bookmarks = || self.store.load::<Vec<Page>>("preferiti.json");
        let (html, policy) = match rules::host(url) {
            "cronologia" => pages::history(&if private { Vec::new() } else { self.store.history() }, if url.ends_with("?tutte") { usize::MAX } else { pages::RECENT }, self.settings.borrow().history, private),
            "preferiti" => {
                let list = bookmarks();
                pages::bookmarks(&list, &offers(&list))
            }
            "memoria" => pages::memory(&self.usage()),
            "aiuto" => pages::help(),
            "benvenuto" => pages::welcome(&self.settings.borrow(), &offers(&bookmarks())),
            "password" => pages::passwords(Vault::load(&self.store).ok().as_ref(), private),
            "importa" => pages::import(&browsers::ALL.map(|n| (n, browsers::here(n))), self.old_passwords().map_or(0, |f| f.logins.len()), private),
            "permessi" => pages::permits(&self.permits.borrow()),
            _ => pages::settings(&self.settings.borrow(), private, defaults::registered(defaults::ROOT)),
        };
        (if private { html.replacen("<html", "<html class=\"private\"", 1) } else { html }, policy)
    }

    /// Shows a line on the browser's own page in tab `id`.
    fn tell(&self, id: u32, text: &str) {
        let view = self.tab(id, |t| t.engine.as_ref().map(|e| e.1.clone())).and_then(|v| v.0);
        if let Some(v) = view {
            engine::tell(&v, text);
        }
    }

    fn usage(&self) -> pages::Usage {
        let mut engine: Vec<(&'static str, usize, u64)> = Vec::new();
        for (pid, kind) in self.env().map(|e| engine::processes(&e)).unwrap_or_default() {
            let bytes = private_bytes(Some(pid));
            match engine.iter_mut().find(|e| e.0 == kind) {
                Some(e) => { e.1 += 1; e.2 += bytes; }
                None => engine.push((kind, 1, bytes)),
            }
        }
        let mut ram = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = unsafe { GlobalMemoryStatusEx(&mut ram) };
        let tabs = self.tabs.borrow().iter().map(|t| {
            let state = match t.state() {
                State::Active => "In uso",
                State::Background => "In secondo piano",
                State::Suspended => "Sospesa",
                State::Discarded => "Non caricata",
                State::Restoring => "Si carica",
            };
            (t.id, paint::title(&t.page.title, &t.page.url).to_string(), state)
        }).collect();
        pages::Usage { shell: private_bytes(None), engine, tabs, free: ram.ullAvailPhys, total: ram.ullTotalPhys }
    }

    pub fn on_message(&self, id: u32, text: &str) {
        let Ok(m) = serde_json::from_str::<serde_json::Value>(text) else { return };
        let get = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let v = get("v");
        match get("a").as_str() {
            "set" if get("k").starts_with("permit ") => {
                let k = get("k");
                let mut part = k.splitn(3, ' ').skip(1);
                if let (Some(Ok(kind)), Some(site), Ok(state)) = (part.next().map(str::parse), part.next(), v.parse()) {
                    self.with(|w| engine::permit(w, kind, site, state));
                }
            }
            "set" => if let Some(said) = self.set(&get("k"), &v) { self.tell(id, &said) },
            "forget" => self.change_history(|l| self.take_out(l, &v, false)),
            "undo" => self.put_back(),
            "clear-history" => {
                self.keep(self.store.write_history(&[]));
                self.with(engine::clear_history);
                self.with(|v| unsafe { v.Reload() });
            }
            "clear-data" => self.with(engine::clear_data),
            "unstar" => { self.change_bookmarks(|l| self.take_out(l, &v, true)); }
            "import-from" => match store::other_browsers(&local()).into_iter().find(|b| b.0 == v) {
                Some((_, list)) => self.add_bookmarks(list),
                None => self.notice("Adesso quei preferiti non si leggono. Chiudi l'altro browser e riprova."),
            },
            "welcome-done" => {
                self.set("welcome", "false");
                self.later(Later::Do(Cmd::NewTab));
                self.later(Later::Close(id));
            }
            "browser" => self.later(Later::Browser(v == "true")),
            "pw-import" => self.later(Later::Passwords(v)),
            "pw-browser" => {
                let exe = match v.as_str() { "Google Chrome" => w!("chrome.exe"), "Mozilla Firefox" => w!("firefox.exe"), "Microsoft Edge" => w!("msedge.exe"), "Opera" => w!("opera.exe"), "Brave" => w!("brave.exe"), _ => return };
                if unsafe { ShellExecuteW(Some(self.hwnd), None, exe, None, None, SW_SHOWNORMAL) }.0 as usize <= 32 {
                    self.tell(id, &format!("{v} non si apre da qui: aprilo tu."));
                }
            }
            "pw-open" | "pw-save" | "pw-delete" | "pw-ask" | "pw-reset" => self.on_vault(id, &get("a"), &v),
            "downloads" => self.later(Later::Do(Cmd::Downloads)),
            // The engine stands still while its callback has a dialog open.
            "import" => self.later(Later::Import),
            "export" => self.later(Later::Export),
            "sleep-others" => {
                self.rest_tabs(true);
                self.notice("Le altre schede si stanno sospendendo; quelle con audio restano attive.");
            }
            "refresh" => self.with(|v| unsafe { v.Reload() }),
            "go" => {
                let at = self.tabs.borrow().iter().position(|t| t.id.to_string() == v);
                if let Some(i) = at.filter(|_| id == self.current()) {
                    self.select(i);
                }
            }
            _ => {}
        }
    }

    /// Changes one setting and gives the words that say so, when it was kept.
    fn set(&self, key: &str, value: &str) -> Option<String> {
        let on = value == "true";
        if !self.args.private {
            // Another window may have changed something else.
            match self.store.read("impostazioni.json") {
                Ok(s) => *self.settings.borrow_mut() = s,
                Err(e) => {
                    self.keep(Err(e));
                    return None;
                }
            }
        }
        let was = self.settings.borrow().mode == rules::FAST;
        let allow = rules::sites(value);
        if key == "allow" && allow.is_empty() && !value.trim().is_empty() {
            return Some("Qui non riconosco un sito. Scrivilo così: esempio.it".into());
        }
        {
            let mut s = self.settings.borrow_mut();
            match key {
                "search" if store::SEARCH.iter().any(|e| e.1 == value) => s.search = value.into(),
                "restore" => s.restore = on,
                "mode" => s.mode = value.parse().unwrap_or(s.mode).clamp(0, 2),
                "history" => s.history = on,
                "suggest" => s.suggest = on,
                "clean" => s.clean = on,
                "sleep_after" => s.sleep_after = value.parse().unwrap_or(s.sleep_after),
                "block_ads" => s.block_ads = on,
                "tracking" => s.tracking = value.parse().unwrap_or(s.tracking).clamp(0, 3),
                "save_passwords" => s.save_passwords = on,
                "import_seen" => s.import_seen = on,
                "look" => s.look = value.parse().unwrap_or(s.look).clamp(0, 2),
                "allow" => s.allow = allow,
                "welcome" => s.welcome = on,
                _ => return None,
            }
        }
        let s = self.settings.borrow().clone();
        let done = if self.args.private { Ok(()) } else { self.store.save("impostazioni.json", &s) };
        let saved = done.is_ok();
        self.keep(done);
        if let Some(v) = self.view() {
            let _ = engine::apply(&v, &s);
        }
        if key == "look" {
            self.dress();
        }
        if key == "block_ads" {
            if !s.block_ads {
                *self.lists.borrow_mut() = None;
                self.dresses.borrow_mut().clear();
            } else if self.lists.borrow().is_none() {
                self.look_for_lists();
            }
            self.guard();
            self.redraw();
        }
        if key == "block_ads" || key == "allow" {
            self.dress_all();
        }
        saved.then(|| match key {
            _ if self.args.private => "Fatto. Vale finché questa finestra resta aperta.".into(),
            "allow" if s.allow.is_empty() => "Salvato. Il blocco vale per tutti i siti.".into(),
            "allow" => format!("Salvato. Senza blocco: {}. Ricarica la pagina per vedere la differenza.", s.allow.join(", ")),
            "mode" if (s.mode == rules::FAST) != was => "Salvato. L'Indietro immediato cambia quando chiudi tutte le finestre di Hasty e lo riapri.".into(),
            "block_ads" | "tracking" => "Salvato. Vale per le pagine che apri o ricarichi da adesso.".into(),
            "clean" => "Salvato. I link nelle pagine cambiano dalle schede che apri da adesso.".into(),
            _ => "Salvato.".into(),
        })
    }

    fn import(&self) {
        let Some(path) = self.ask_file(false, w!("Preferiti (HTML)"), w!("*.html;*.htm"), w!("html")) else { return };
        match std::fs::read(&path) {
            Ok(bytes) => self.add_bookmarks(store::bookmarks_from_html(&String::from_utf8_lossy(&bytes))),
            Err(e) => self.notice(&format!("Il file non si legge: {e}")),
        }
    }

    fn export(&self) {
        let list: Vec<Page> = self.store.load("preferiti.json");
        if let Some(path) = self.ask_file(true, w!("Preferiti (HTML)"), w!("*.html;*.htm"), w!("html")) {
            match store::write_whole(&path, store::bookmarks_to_html(&list).as_bytes()) {
                Ok(()) => self.notice(&format!("Preferiti salvati in {}", path.display())),
                Err(e) => self.keep(Err(e)),
            }
        }
    }

    // ---- Passwords ----

    fn vault_fault(&self) -> String {
        "Le password salvate non si aprono: sono legate a un altro account di Windows, o il file è rovinato. Non le ho toccate.".into()
    }

    /// Reads the passwords, changes them and writes them back. Says so when it cannot.
    fn change_vault<R>(&self, f: impl FnOnce(&mut Vault) -> R) -> Option<R> {
        let Ok(mut v) = Vault::load(&self.store) else {
            self.notice(&self.vault_fault());
            return None;
        };
        let r = f(&mut v);
        let done = v.save(&self.store);
        let kept = done.is_ok();
        self.keep(done);
        kept.then_some(r)
    }

    /// What the web engine had saved in this profile, before Hasty kept passwords.
    fn old_passwords(&self) -> Option<browsers::Found> {
        if self.args.private {
            return None;
        }
        browsers::engine(&self.store.dir.ancestors().nth(2)?.join("motore"), &self.args.profile)
    }

    /// A page has an empty login: the one used last goes there, or the one of the name already written.
    pub fn on_asks(&self, place: engine::Place, from: &str, user: &str) {
        let Some(site) = vault::site(from).filter(|_| Vault::exists(&self.store)) else { return };
        let Ok(v) = Vault::load(&self.store) else { return };
        let all = v.fitting(&site);
        if let Some(l) = all.iter().find(|l| user.is_empty() || l.user.eq_ignore_ascii_case(user)) {
            let _ = engine::fill(&place, &site, &l.user, &l.pass, false);
        }
    }

    /// A click on the field of a site with several logins: which one?
    fn pick_login(&self, id: u32, place: engine::Place, from: &str) {
        if id != self.current() || self.away.get() || !Vault::exists(&self.store) {
            return;
        }
        let (Some(site), Ok(v)) = (vault::site(from), Vault::load(&self.store)) else { return };
        let all = v.fitting(&site);
        if all.len() < 2 {
            return;
        }
        let names: Vec<(String, bool)> = all.iter().map(|l| (if l.user.is_empty() { "(senza nome)".into() } else { l.user.chars().take(60).collect::<String>().replace('&', "&&") }, true)).collect();
        let mut at = POINT::default();
        let _ = unsafe { GetCursorPos(&mut at) };
        if let Some(l) = self.popup(&names, None, at).and_then(|i| all.get(i)) {
            let _ = engine::fill(&place, &site, &l.user, &l.pass, true);
        }
        self.focus_page();
    }

    pub fn on_user(&self, id: u32, from: &str, user: &str) {
        if let Some(site) = vault::site(from).filter(|_| user.len() <= vault::LONGEST) {
            *self.named.borrow_mut() = (id, site, user.into());
        }
    }

    /// The user has sent a login. It is offered for saving once the page has moved on.
    pub fn on_login(&self, id: u32, from: &str, user: &str, pass: &str) {
        let Some(site) = vault::site(from) else { return };
        if self.args.private || !self.settings.borrow().save_passwords || pass.is_empty() || pass.len() > vault::LONGEST || user.len() > vault::LONGEST {
            return;
        }
        let named = self.named.borrow();
        let user = if user.is_empty() && named.0 == id && named.1 == site { &named.2 } else { user };
        *self.sent.borrow_mut() = Some((id, Login { site, user: user.into(), pass: pass.into(), at: store::now() }, Instant::now()));
    }

    pub fn on_entered(&self, id: u32) {
        if self.sent.borrow().as_ref().is_some_and(|s| s.0 == id) {
            self.later(Later::Offer);
        }
    }

    fn offer_password(&self) {
        let Some((_, new, _)) = self.sent.borrow_mut().take().filter(|s| s.2.elapsed().as_secs() < 60) else { return };
        let Ok(v) = Vault::load(&self.store) else { return self.notice(&self.vault_fault()) };
        if v.never.iter().any(|s| vault::same(s, &new.site)) {
            return;
        }
        let old = v.at(&new.site, &new.user).map(|i| &v.logins[i]);
        if let Some(l) = old.filter(|l| l.pass == new.pass) {
            // Only which one was used last, and not at every visit.
            if new.at > l.at + 86_400 {
                self.change_vault(|v| v.replace(vec![new]));
            }
            return;
        }
        let update = old.is_some();
        drop(v);
        let who = if new.user.is_empty() { String::new() } else { format!("\nUtente: {}", new.user.chars().take(80).collect::<String>()) };
        match self.choose(&format!("{} la password di {}?", if update { "Aggiornare" } else { "Salvare" }, rules::pretty(&new.site)), &format!("Resta su questo PC, chiusa con il tuo account di Windows.{who}"),
            &[if update { "Aggiorna" } else { "Salva" }, "Non ora", "Mai per questo sito"]) {
            Some(0) => { self.change_vault(|v| v.replace(vec![new])); }
            Some(2) => { self.change_vault(|v| v.never.push(new.site.clone())); }
            _ => {}
        }
    }

    /// A question with its own buttons; the place of the one pressed.
    fn choose(&self, question: &str, more: &str, buttons: &[&str]) -> Option<usize> {
        const FIRST: i32 = 100;
        let words: Vec<HSTRING> = buttons.iter().map(|b| HSTRING::from(*b)).collect();
        let list: Vec<TASKDIALOG_BUTTON> = words.iter().enumerate().map(|(i, b)| TASKDIALOG_BUTTON { nButtonID: FIRST + i as i32, pszButtonText: PCWSTR(b.as_ptr()) }).collect();
        let (question, more) = (HSTRING::from(question), HSTRING::from(more));
        let how = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hwndParent: self.hwnd,
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
            pszWindowTitle: w!("Hasty"),
            pszMainInstruction: PCWSTR(question.as_ptr()),
            pszContent: PCWSTR(more.as_ptr()),
            cButtons: list.len() as u32,
            pButtons: list.as_ptr(),
            nDefaultButton: FIRST,
            ..Default::default()
        };
        let mut pressed = 0;
        unsafe { TaskDialogIndirect(&how, Some(&mut pressed), None, None) }.ok()?;
        usize::try_from(pressed - FIRST).ok()
    }

    /// Brings passwords here: from the browser called `name`, or from a file when it is empty.
    fn import_passwords(&self, name: &str) {
        let id = self.current();
        let old = name == pages::OLD;
        if self.args.private {
            return self.tell(id, "Da una finestra privata non si importa: usa una finestra normale.");
        }
        let (list, more, file) = if name.is_empty() {
            let Some(path) = self.ask_file(false, w!("Password (CSV)"), w!("*.csv"), w!("csv")) else { return };
            let Ok(mut bytes) = std::fs::read(&path) else { return self.tell(id, "Il file non si legge.") };
            let read = vault::from_csv(&String::from_utf8_lossy(&bytes));
            vault::wipe(&mut bytes);
            match read {
                Some((list, no)) => (list, if no > 0 { format!(" {} senza sito o senza password.", pages::plural(no, "riga lasciata", "righe lasciate")) } else { String::new() }, Some(path)),
                None => return self.tell(id, "Questo file non ha le colonne dell'indirizzo e della password. Usa quello esportato dall'altro browser."),
            }
        } else {
            let found = if old { self.old_passwords() } else if browsers::ALL.contains(&name) { browsers::read(name) } else { return };
            match found {
                Some(f) if f.logins.is_empty() && f.locked == 0 => return self.tell(id, &format!("In {name} non ci sono password salvate.")),
                Some(f) if !f.logins.is_empty() => (f.logins, if f.locked > 0 { format!(" {} da {name}: per quelle usa il CSV.", pages::plural(f.locked, "è protetta", "sono protette")) } else { String::new() }, None),
                _ => return self.answer(id, serde_json::json!({ "guide": name })),
            }
        };
        let total = list.len();
        let Some((added, known, other)) = self.change_vault(|v| v.add(list)) else { return };
        let mut said = format!("{} su {total}.", pages::plural(added, "password importata", "password importate"));
        if known > 0 {
            said += &format!(" {}.", pages::plural(known, "c'era già", "c'erano già"));
        }
        if !other.is_empty() {
            let n = other.len();
            if self.sure(&format!("{} da quella che hai già in Hasty per lo stesso sito e lo stesso utente.\n\nSostituire quelle di Hasty con quelle importate?", pages::plural(n, "password importata è diversa", "password importate sono diverse"))) {
                self.change_vault(|v| v.replace(other));
                said += &format!(" {}.", pages::plural(n, "sostituita", "sostituite"));
            } else {
                said += &format!(" {} com'era.", pages::plural(n, "lasciata", "lasciate"));
            }
        }
        if let Some(path) = file.filter(|_| total > 0) {
            if self.sure("Eliminare il file CSV?\n\nLe password lì dentro sono scritte in chiaro: chiunque lo apra le legge. In Hasty sono già al sicuro. Il file non passa dal Cestino.") {
                said += if std::fs::remove_file(&path).is_ok() { " File eliminato." } else { " Il file non si elimina: fallo tu." };
            } else {
                said += " Il file con le password in chiaro è ancora lì.";
            }
        }
        self.answer(id, serde_json::json!({ "imported": said + &more, "from": name }));
    }

    fn answer(&self, id: u32, what: serde_json::Value) {
        if let Some(v) = self.tab(id, |t| t.engine.as_ref().map(|e| e.1.clone())).and_then(|v| v.0) {
            engine::answer(&v, &what);
        }
    }

    /// The buttons of the passwords' page. A login is called by its site and its user's name.
    fn on_vault(&self, id: u32, what: &str, v: &str) {
        if self.args.private {
            return;
        }
        let called = |s: &str| s.split_once('\n').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
        match what {
            "pw-open" => {
                let (site, user) = called(v);
                let Ok(all) = Vault::load(&self.store) else { return };
                if let Some(i) = all.at(&site, &user) {
                    let l = &all.logins[i];
                    self.answer(id, serde_json::json!({ "open": { "key": v, "site": l.site, "user": l.user, "pass": l.pass } }));
                }
            }
            "pw-save" => {
                let Ok(m) = serde_json::from_str::<serde_json::Value>(v) else { return };
                let get = |k: &str| m[k].as_str().unwrap_or("").trim_matches(['\r', '\n']).to_string();
                let (was, text, user, pass) = (called(m["key"].as_str().unwrap_or("")), get("site"), get("user"), get("pass"));
                let Some(site) = vault::site(&text).or_else(|| vault::site(&format!("https://{}", text.trim())).filter(|s| !text.contains("://") && s.contains('.'))) else {
                    return self.answer(id, serde_json::json!({ "wrong": "Qui non riconosco un sito. Scrivilo così: esempio.it" }));
                };
                if pass.is_empty() || pass.len() > vault::LONGEST || user.len() > vault::LONGEST {
                    return self.answer(id, serde_json::json!({ "wrong": "Scrivi la password." }));
                }
                let new = Login { site, user, pass, at: store::now() };
                let key = format!("{}\n{}", new.site, new.user);
                let name = rules::pretty(&new.site).to_string();
                let user = new.user.clone();
                let done = self.change_vault(|v| {
                    let (old, there) = (v.at(&was.0, &was.1).filter(|_| !was.0.is_empty()), v.at(&new.site, &new.user));
                    if there.is_some() && there != old {
                        return false;
                    }
                    match old {
                        Some(i) => v.logins[i] = new,
                        None => v.logins.push(new),
                    }
                    true
                });
                match done {
                    Some(true) => self.answer(id, serde_json::json!({ "saved": { "key": key, "name": name, "user": user } })),
                    Some(false) => self.answer(id, serde_json::json!({ "wrong": "Per questo sito e questo utente c'è già una password: modifica quella." })),
                    None => {}
                }
            }
            "pw-delete" => {
                let (site, user) = called(v);
                if self.change_vault(|v| v.at(&site, &user).map(|i| v.logins.remove(i))).is_some() {
                    self.answer(id, serde_json::json!({ "gone": v }));
                }
            }
            "pw-ask" => {
                self.change_vault(|all| all.never.retain(|s| s != v));
                self.with(|v| unsafe { v.Reload() });
            }
            "pw-reset" if Vault::load(&self.store).is_err() => {
                self.keep(Vault::set_aside(&self.store));
                self.with(|v| unsafe { v.Reload() });
            }
            _ => {}
        }
    }

    fn ask_file(&self, save: bool, kind: PCWSTR, spec: PCWSTR, ending: PCWSTR) -> Option<PathBuf> {
        unsafe {
            let d: IFileDialog = CoCreateInstance(if save { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: kind, pszSpec: spec }]).ok()?;
            d.SetDefaultExtension(ending).ok()?;
            if save {
                d.SetFileName(w!("preferiti.html")).ok()?;
            }
            d.Show(Some(self.hwnd)).ok()?;
            let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as _));
            path.map(PathBuf::from)
        }
    }

    // ---- The window ----

    fn dpi(&self) -> i32 {
        unsafe { GetDpiForWindow(self.hwnd) as i32 }
    }
    /// Larger text makes everything larger with it, so nothing is ever cut.
    fn scale(&self) -> i32 {
        self.dpi() * self.text.get() / 100
    }
    fn minimised(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    fn border(&self) {
        unsafe {
            menu_theme(self.theme.get().dark);
            let dark = BOOL(self.theme.get().dark as i32);
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
            let _ = DwmExtendFrameIntoClientArea(self.hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
            let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Takes the theme again, after Windows or the settings changed it.
    fn dress(&self) {
        self.still.set(paint::still());
        let look = self.settings.borrow().look;
        if self.text.replace(paint::text_size()) != self.text.get() {
            self.resize_text();
        }
        let t = paint::theme(self.args.private, look);
        if t == self.theme.replace(t) {
            return;
        }
        unsafe {
            let _ = DeleteObject(self.field.replace(CreateSolidBrush(t.field)).into());
            self.border();
            let _ = InvalidateRect(Some(self.edit), None, true);
        }
        self.redraw();
    }

    /// Reads the desktop's tone in a thread, after `wait`. A private window has its own colours whatever it is.
    fn look_at_desktop(&self, wait: Duration) {
        static WAITING: AtomicBool = AtomicBool::new(false);
        self.toned.set(true);
        // Windows says more than once that the wallpaper changed.
        if self.args.private || WAITING.swap(true, Ordering::Relaxed) {
            return;
        }
        let to = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            WAITING.store(false, Ordering::Relaxed);
            if tone::desktop().is_some_and(tone::set) {
                let _ = unsafe { PostMessageW(Some(HWND(to as _)), WM_TONE, WPARAM(0), LPARAM(0)) };
            }
        });
    }

    fn take_tone(&self) {
        self.dress();
        let own: Vec<_> = self.tabs.borrow().iter().filter(|t| t.page.url.starts_with("hasty://")).filter_map(|t| t.engine.clone()).collect();
        for (c, v) in own {
            engine::ground(&c, self.theme.get().bar);
            engine::everywhere(&v, &[], &pages::recolour());
        }
        // Another window may have changed something else. Not saved, it is only read again at the next start.
        if let Ok(mut s) = self.store.read::<Settings>("impostazioni.json") {
            s.tone = tone::now();
            let _ = self.store.save("impostazioni.json", &s);
        }
    }

    fn resize_text(&self) {
        let fonts = Fonts::new(self.scale());
        unsafe { SendMessageW(self.edit, WM_SETFONT, Some(WPARAM(fonts.text.0 as usize)), None) };
        *self.fonts.borrow_mut() = fonts;
        self.arrange();
    }

    /// Puts every part where it belongs for the size the window has now.
    fn arrange(&self) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        if r.right == 0 || self.minimised() {
            return;
        }
        let notice = !self.said().is_empty();
        let blank = self.controller().is_none();
        let items = if blank && self.url().is_empty() { self.start.borrow().len() } else { 0 };
        let mut l = Layout::new(r.right, self.scale(), self.tabs.borrow().len(), notice, items, !blank && self.zoom(&self.url()) != 100);
        if !self.act().is_empty() {
            l.offer();
        }
        let (e, full) = (l.edit, self.full.get());
        let top = if full { 0 } else { l.chrome };
        let was = self.layout.replace(l).edit;
        unsafe {
            // Moved to where it is, it would blink.
            if was != e {
                let _ = MoveWindow(self.edit, e.x, e.y, e.w, e.h, true);
            }
            let _ = ShowWindow(self.edit, if full { SW_HIDE } else { SW_SHOWNA });
            if let Some(c) = self.controller() {
                let _ = c.SetBounds(RECT { left: 0, top, right: r.right, bottom: r.bottom });
            }
        }
        self.redraw();
    }

    fn name_window(&self) {
        let name = {
            let tabs = self.tabs.borrow();
            let Some(t) = tabs.get(self.active.get()) else { return };
            // The colour that sets a private window apart says nothing to who cannot see it.
            let kind = if self.args.private { " (finestra privata)" } else { "" };
            format!("{} - Hasty{kind}", paint::title(&t.page.title, &t.page.url))
        };
        let _ = unsafe { SetWindowTextW(self.hwnd, &HSTRING::from(name)) };
    }

    fn show_address(&self) {
        if self.editing.get() {
            return;
        }
        self.stop_asking();
        let url = self.shown();
        let _ = unsafe { SetWindowTextW(self.edit, &HSTRING::from(rules::pretty(&url))) };
        self.redraw();
    }

    fn full_screen(&self, on: bool) {
        if self.full.replace(on) == on {
            return;
        }
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
            if on {
                let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut place);
                self.placed.set(place);
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
                let r = m.rcMonitor;
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as isize));
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED);
            } else {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style | WS_OVERLAPPEDWINDOW.0 as isize);
                let _ = SetWindowPlacement(self.hwnd, &self.placed.get());
                self.border();
            }
        }
        self.arrange();
    }

    /// What the window shows now. `f` must not call Windows or the engine back: the state is borrowed.
    fn look<R>(&self, f: impl FnOnce(&Look) -> R) -> R {
        let (layout, tabs) = (self.layout.borrow(), self.tabs.borrow());
        let t = &tabs[self.active.get().min(tabs.len() - 1)];
        let start: Option<Vec<(String, String)>> = (t.engine.is_none() && t.page.url.is_empty() && !t.opening)
            .then(|| self.start.borrow().iter().map(|p| (paint::title(&p.title, &p.url).into(), rules::host(&p.url).into())).collect());
        f(&Look {
            act: self.act(),
            layout: &layout, theme: self.theme.get(), fonts: &self.fonts.borrow(),
            tabs: tabs.iter().map(|t| TabLook { id: t.id, title: paint::title(&t.page.title, &t.page.url), icon: t.icon.as_ref(), resting: t.resting(), audio: t.audio, muted: t.muted }).collect(),
            active: self.active.get(), hover: self.hover.get(), down: self.down.get(), ring: self.ring.get(),
            back: t.back || !t.trail.past.is_empty(), forward: t.forward || !t.trail.next.is_empty(), progress: t.progress, url: t.pending.as_deref().unwrap_or(&t.page.url), pending: t.pending.is_some() || t.fresh || t.failed || t.engine.is_none(),
            warn: self.bad.borrow().contains(rules::host(&t.page.url)),
            zoom: self.zoom(&t.page.url),
            refused: self.guards(&t.page.url).then_some(t.refused),
            starred: self.bookmarks.borrow().iter().any(|p| p.url == t.page.url),
            editing: self.editing.get(), memory: &self.memory.borrow(), notice: &self.said(),
            maximised: unsafe { IsZoomed(self.hwnd) }.as_bool(), focused: unsafe { GetActiveWindow() } == self.hwnd, private: self.args.private, start: start.as_deref(),
        })
    }

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut r);
            // Under a page only the bar is drawn; the page covers the rest.
            let page = self.controller().is_some();
            let (width, chrome) = { let l = self.layout.borrow(); (l.width, l.chrome) };
            let height = if page { chrome.min(r.bottom) } else { r.bottom };
            // Only what has changed.
            let (x, y) = (ps.rcPaint.left, ps.rcPaint.top);
            let (w, h) = (ps.rcPaint.right - x, ps.rcPaint.bottom.min(height) - y);
            if self.full.get() && page || h <= 0 || w <= 0 || width == 0 {
                let _ = EndPaint(self.hwnd, &ps);
                return;
            }
            let back = CreateCompatibleDC(Some(dc));
            let sheet = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(back, sheet.into());
            let _ = SetViewportOrgEx(back, -x, -y, None);
            self.look(|look| paint::draw(back, height, look, &self.motion.borrow()));
            let _ = BitBlt(dc, x, y, w, h, Some(back), x, y, SRCCOPY);
            SelectObject(back, old);
            let _ = DeleteObject(sheet.into());
            let _ = DeleteDC(back);
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn hit(&self, l: LPARAM) -> Hit {
        self.layout.borrow().hit(l.0 as i16 as i32, (l.0 >> 16) as i16 as i32, self.active.get())
    }

    fn point(&self, h: Hit) {
        if self.hover.replace(h) != h {
            unsafe { SendMessageW(self.tip, TTM_POP, None, None) };
            self.stir();
        }
    }

    fn click(&self, h: Hit) {
        match h {
            Hit::CloseTab(i) => self.close_at(i),
            Hit::Plus => self.run(Cmd::NewTab),
            Hit::Back => self.run(Cmd::Back),
            Hit::Forward => self.run(Cmd::Forward),
            Hit::Reload => {
                let busy = self.tabs.borrow()[self.active.get()].progress > 0;
                self.run(if busy { Cmd::Stop } else { Cmd::Reload });
            }
            Hit::Star => self.run(Cmd::Star),
            Hit::Shield => self.run(Cmd::Shield),
            Hit::Zoom => self.run(Cmd::Zoom(0)),
            Hit::Memory => self.run(Cmd::Memory),
            Hit::Menu => self.menu(),
            Hit::Lock | Hit::Field => self.run(Cmd::Address),
            Hit::CloseNotice => {
                self.tab(self.current(), |t| t.fault = "");
                self.notice("");
                // Its cross had the keyboard, and is gone.
                if self.ring.get() != Hit::None {
                    self.leave();
                }
            }
            Hit::Item(i) => {
                let url = self.start.borrow().get(i).map(|p| p.url.clone());
                if let Some(url) = url {
                    self.visit(&url);
                }
            }
            Hit::Act => {
                if let Some(file) = self.saved.take() {
                    let shown = folders::show(&file);
                    self.notice(if shown { "" } else { "RustExplorer non si apre. La cartella è nell'elenco dei download: Ctrl+J." });
                    // The button is gone: the keyboard does not stay on it.
                    if self.ring.get() != Hit::None {
                        self.leave();
                    }
                } else if let Some(copy) = rules::archived(&self.url()).filter(|_| self.said() == rules::LOST) {
                    self.go(&copy);
                }
            }
            _ => {}
        }
    }

    fn menu(&self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let page = self.view().is_some();
            for (i, (cmd, name)) in MENU.iter().enumerate() {
                let on = match cmd {
                    Cmd::Find | Cmd::Zoom(_) | Cmd::Speed(_) | Cmd::Unlock | Cmd::Print | Cmd::DevTools => page,
                    Cmd::ReopenTab => !self.closed.borrow().is_empty(),
                    Cmd::SleepOthers => self.tabs.borrow().len() > 1,
                    _ => true,
                };
                let kind = if name.is_empty() { MF_SEPARATOR } else if on { MF_STRING } else { MF_GRAYED };
                let _ = AppendMenuW(menu, kind, MENU_ID + i, &HSTRING::from(*name));
            }
            let l = self.layout.borrow().clone();
            let mut at = POINT { x: l.width - px(6, l.scale), y: l.strip + px(40, l.scale) };
            let _ = ClientToScreen(self.hwnd, &mut at);
            let _ = TrackPopupMenu(menu, TPM_RIGHTALIGN | TPM_RIGHTBUTTON, at.x, at.y, None, self.hwnd, None);
            let _ = DestroyMenu(menu);
        }
        self.point(Hit::None);
    }

    fn tip_text(&self) -> String {
        match self.hover.get() {
            Hit::Tab(i) => {
                let tabs = self.tabs.borrow();
                let Some(t) = tabs.get(i) else { return String::new() };
                let state = if t.muted { "\nMuta" } else if t.audio { "\nAudio attivo" } else if t.asleep { "\nSospesa" } else if t.engine.is_none() && !t.page.url.is_empty() { "\nSi carica quando la apri" } else { "" };
                format!("{}\n{}{state}", paint::title(&t.page.title, &t.page.url), rules::pretty(&t.page.url))
            }
            Hit::Item(i) => self.start.borrow().get(i).map_or(String::new(), |p| format!("{}\n{}", paint::title(&p.title, &p.url), rules::pretty(&p.url))),
            h => self.look(|look| a11y::tip(h, look)),
        }
    }

    fn tick(&self) {
        engine::behind();
        // A login that never went through is not kept in memory.
        self.sent.borrow_mut().take_if(|s| s.2.elapsed().as_secs() >= 60);
        self.rest_tabs(false);
        self.weigh();
        if !self.toned.get() {
            self.look_at_desktop(Duration::ZERO);
        }
        // Every hour: they are downloaded again only after a day.
        if self.looked_for.get().elapsed().as_secs() >= 3600 {
            self.look_for_lists();
        }
    }

    fn weigh(&self) {
        if self.minimised() {
            return;
        }
        let engine: u64 = self.env().map(|e| engine::processes(&e)).unwrap_or_default().iter().map(|p| private_bytes(Some(p.0))).sum();
        let text = format!("{} MB", (engine + private_bytes(None)) / 1_048_576);
        if *self.memory.borrow() != text {
            *self.memory.borrow_mut() = text;
            self.redraw();
        }
    }

    // ---- The address bar ----

    fn suggestions(&self) -> Result<()> {
        unsafe {
            let auto: IAutoComplete2 = CoCreateInstance(&AUTOCOMPLETE, None, CLSCTX_INPROC_SERVER)?;
            let list: IEnumString = Words { all: self.words.clone(), at: Mutex::new(0) }.into();
            auto.Init(self.edit, &list.cast::<windows::core::IUnknown>()?, PCWSTR::null(), PCWSTR::null())?;
            // `rules::suggest` has chosen already: Windows only shows the list.
            auto.SetOptions((ACO_AUTOSUGGEST.0 | ACO_UPDOWNKEYDROPSLIST.0 | ACO_NOPREFIXFILTERING.0) as u32)?;
            *self.drop.borrow_mut() = auto.cast().ok();
            Ok(())
        }
    }

    fn start_editing(&self) {
        if self.editing.replace(true) {
            return;
        }
        self.dress_list();
        let url = self.shown();
        if !self.args.private {
            // Thousands of addresses: in a thread, or the window would stand still for some 30 ms at every new tab.
            let (store, marks, search, slot, to) = (self.store.clone(), self.bookmarks.borrow().clone(), self.settings.borrow().search.clone(), self.read.clone(), self.hwnd.0 as isize);
            std::thread::spawn(move || {
                *slot.lock().unwrap() = known(&marks, &store.history(), &search);
                let _ = unsafe { PostMessageW(Some(HWND(to as _)), WM_KNOWN, WPARAM(0), LPARAM(0)) };
            });
        }
        unsafe {
            let _ = SetWindowTextW(self.edit, &HSTRING::from(url));
            let _ = PostMessageW(Some(self.edit), EM_SETSEL, WPARAM(0), LPARAM(-1));
        }
        self.redraw();
    }

    fn take_known(&self) {
        let known = std::mem::take(&mut *self.read.lock().unwrap());
        // The bar may have been left meanwhile, or entered twice and answered already.
        if !self.editing.get() || known.is_empty() {
            return;
        }
        *self.known.borrow_mut() = known;
        let typed = self.typed();
        if !typed.is_empty() && *self.looked.borrow() == typed {
            self.list(&typed);
            self.drop_list();
        }
    }

    /// Windows' list under the bar is white whatever the theme: from here on it is drawn in ours.
    fn dress_list(&self) {
        unsafe {
            let (mut list, me) = (HWND::default(), GetCurrentThreadId());
            while let Ok(next) = FindWindowExW(None, Some(list), w!("Auto-Suggest Dropdown"), None) {
                list = next;
                if GetWindowThreadProcessId(list, None) == me {
                    let _ = SetWindowSubclass(list, Some(suggested), 1, 0);
                    if let Ok(rows) = FindWindowExW(Some(list), None, WC_LISTVIEWW, None) {
                        SendMessageW(rows, LVM_SETBKCOLOR, None, Some(LPARAM(self.theme.get().field.0 as isize)));
                    }
                }
            }
        }
    }

    fn typed(&self) -> String {
        let mut text = vec![0u16; unsafe { GetWindowTextLengthW(self.edit) } as usize + 1];
        let n = unsafe { GetWindowTextW(self.edit, &mut text) } as usize;
        String::from_utf16_lossy(&text[..n])
    }

    /// What the hand wrote, without the end the bar added.
    fn written(&self) -> String {
        let (typed, done) = (self.typed(), self.finished.borrow());
        if !typed.is_empty() && typed == done.0 { done.1.clone() } else { typed }
    }

    /// Adds the rest of a known site's name, selected: the next letter writes over it.
    fn finish(&self, typed: &str) {
        let (mut from, mut to) = (0u32, 0u32);
        unsafe { SendMessageW(self.edit, EM_GETSEL, Some(WPARAM(&mut from as *mut _ as usize)), Some(LPARAM(&mut to as *mut _ as isize))) };
        let end = typed.encode_utf16().count();
        let more = rules::finish(&self.known.borrow(), typed).map(|(rest, site)| (rest.to_string(), site.to_string()));
        let Some((rest, site)) = more.filter(|_| from == to && to as usize == end) else { return };
        // Before the text: changing it calls back here.
        *self.finished.borrow_mut() = (format!("{typed}{rest}"), typed.to_string(), format!("https://{site}/"));
        if let Some(origin) = self.origin.borrow_mut().as_mut() {
            origin.1 = true;
        }
        let text = HSTRING::from(rest);
        unsafe {
            SendMessageW(self.edit, EM_REPLACESEL, Some(WPARAM(0)), Some(LPARAM(text.as_ptr() as isize)));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(-1)));
        }
    }

    /// Passes on a letter written by hand.
    fn write(&self, letter: impl FnOnce() -> LRESULT) -> LRESULT {
        if self.origin.borrow().is_none() {
            let before = self.typed();
            *self.origin.borrow_mut() = Some((before, false));
        }
        self.writing.set(true);
        let done = letter();
        self.writing.set(false);
        done
    }

    /// Whether a name was finished since the bar was last changed other than by writing.
    fn can_unwrite(&self) -> bool {
        self.origin.borrow().as_ref().is_some_and(|o| o.1)
    }

    /// Windows' undo knows one step, and the part added by us is not one: what was there before
    /// the writing comes back whole. Undoing again brings back what this took away.
    fn unwrite(&self) {
        let Some((before, _)) = self.origin.take() else { return };
        let text = HSTRING::from(before);
        unsafe {
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            SendMessageW(self.edit, EM_REPLACESEL, Some(WPARAM(1)), Some(LPARAM(text.as_ptr() as isize)));
            SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }

    fn suggest(&self) {
        if !self.writing.get() {
            self.origin.take();
        }
        let (typed, list) = (self.typed(), self.drop.borrow().clone());
        if !typed.is_empty() && self.finished.borrow().0 == typed {
            return;
        }
        // An arrow key put this text there: the list it came from stays.
        if list.as_ref().is_some_and(|l| engine::chosen(l) == typed && !typed.is_empty()) {
            return;
        }
        self.list(&typed);
        // The same words come again when the list opens: they are asked about once.
        let before = self.looked.replace(typed.clone());
        if before != typed {
            // Only while writing: what was pasted stays as it is, what was taken away does not come back.
            if self.writing.get() {
                self.finish(&typed);
            }
            let _ = unsafe { KillTimer(Some(self.hwnd), ASK) };
            if self.ask_at(&typed).is_some() {
                unsafe { SetTimer(Some(self.hwnd), ASK, 150, None) };
            }
        }
    }

    fn list(&self, typed: &str) {
        let list = rules::blend(rules::suggest(&self.known.borrow(), typed), typed, &self.offers.borrow());
        *self.words.lock().unwrap() = list;
        let drop = self.drop.borrow().clone();
        if let Some(drop) = drop {
            let _ = unsafe { drop.ResetEnumerator() };
        }
    }

    fn ask_at(&self, typed: &str) -> Option<String> {
        let s = self.settings.borrow();
        (s.suggest && !self.args.private).then(|| rules::ask(typed, &s.search)).flatten()
    }

    /// The hand has stopped for a moment: the engine is asked about the words in the bar.
    fn ask(&self) {
        let typed = self.written();
        // Words picked from the list are not a question.
        if !self.editing.get() || *self.looked.borrow() != typed {
            return;
        }
        if let Some(url) = self.ask_at(&typed) {
            let mut asker = self.asker.borrow_mut();
            let _ = asker.get_or_insert_with(|| offers::start(self.hwnd, WM_OFFERS, self.answer.clone())).send((typed, url));
        }
    }

    fn take_offers(&self) {
        let got = std::mem::take(&mut *self.answer.lock().unwrap());
        // Late answers, for words that are no longer there, would move the list under the hand.
        if !self.editing.get() || got.0.is_empty() || got.0 != self.written() {
            return;
        }
        let typed = got.0.trim().to_string();
        *self.offers.borrow_mut() = (typed.clone(), got.1);
        self.list(&typed);
        self.drop_list();
    }

    /// Opens the list, for lines that came after the last letter.
    fn drop_list(&self) {
        let (mut from, mut to) = (0u32, 0u32);
        unsafe { SendMessageW(self.edit, EM_GETSEL, Some(WPARAM(&mut from as *mut _ as usize)), Some(LPARAM(&mut to as *mut _ as isize))) };
        let shown = self.drop.borrow().clone().is_none_or(|l| engine::dropped(&l));
        // Windows opens its list only for a key: this one writes nothing. Over a selection it would.
        if !shown && from == to && !self.words.lock().unwrap().is_empty() {
            unsafe { SendMessageW(self.edit, WM_CHAR, Some(WPARAM(0)), None) };
        }
    }

    /// The bar is left: the thread ends, and its connection with it.
    fn stop_asking(&self) {
        let _ = unsafe { KillTimer(Some(self.hwnd), ASK) };
        *self.asker.borrow_mut() = None;
        *self.offers.borrow_mut() = Default::default();
        self.looked.borrow_mut().clear();
        *self.finished.borrow_mut() = Default::default();
        // Thousands of addresses, read again when the bar is entered.
        self.known.take();
        self.origin.take();
    }

    /// Where the words in the bar lead.
    fn target(&self) -> Option<String> {
        let (typed, done) = (self.typed(), self.finished.borrow());
        if !typed.is_empty() && typed == done.0 { Some(done.2.clone()) } else { self.resolve(&typed) }.map(|u| self.clean(u))
    }

    fn enter(&self) {
        if let Some(url) = self.target() {
            self.visit(&url);
        }
    }

    /// Goes there, unless another tab is there already: then it asks which one is meant.
    fn visit(&self, url: &str) {
        let here = self.current();
        let twin = {
            let tabs = self.tabs.borrow();
            let there = |t: &&Tab| rules::same_page(&t.page.url, url);
            if tabs.iter().any(|t| t.id == here && there(&t)) { None } else { tabs.iter().find(there).map(|t| t.id) }
        };
        let Some(twin) = twin else { return self.go(url) };
        let x = self.layout.borrow().field.x;
        let mut at = self.below(x);
        at.y += px(40, self.scale());
        match self.popup(&[("Vai alla scheda già aperta", true), ("Apri qui lo stesso", true)], None, at) {
            Some(0) => {
                let Some(i) = self.tabs.borrow().iter().position(|t| t.id == twin) else { return self.go(url) };
                let empty = self.shown().is_empty();
                self.editing.set(false);
                self.select(i);
                if empty {
                    self.close(&[here], false);
                }
                self.focus_page();
            }
            Some(_) => self.go(url),
            None => {}
        }
    }

    /// The whole address is about to be copied: without what follows who opens it.
    fn clean_field(&self) {
        let (mut from, mut to) = (0u32, 0u32);
        unsafe { SendMessageW(self.edit, EM_GETSEL, Some(WPARAM(&mut from as *mut _ as usize)), Some(LPARAM(&mut to as *mut _ as isize))) };
        let typed = self.typed();
        if from != 0 || (to as usize) < typed.encode_utf16().count() || typed.contains(char::is_whitespace) {
            return;
        }
        // The bar leaves out https://, which tells the site.
        let clean = self.clean(if typed.contains("://") { typed.clone() } else { format!("https://{typed}") });
        let clean = if typed.contains("://") { &clean } else { &clean["https://".len()..] };
        if clean != typed {
            unsafe {
                let _ = SetWindowTextW(self.edit, &HSTRING::from(clean));
                SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            }
        }
    }

    fn enter_beside(&self) {
        if let Some(url) = self.target() {
            self.new_tab(&url, self.active.get() + 1);
        }
    }
}

fn private_bytes(pid: Option<u32>) -> u64 {
    unsafe {
        let p = match pid {
            Some(pid) => match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(p) => p,
                Err(_) => return 0,
            },
            None => GetCurrentProcess(),
        };
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let _ = GetProcessMemoryInfo(p, &mut m as *mut _ as *mut _, size);
        if pid.is_some() {
            let _ = CloseHandle(p);
        }
        m.PrivateUsage as u64
    }
}

/// Windows sorts its list by name. Each line begins with a sign for its place, from a part of
/// Unicode nobody uses, which goes before anyone sees, hears or enters the line.
const PLACE: u16 = 0xe000;

pub fn placed(c: u16) -> bool {
    (PLACE..PLACE + 8).contains(&c)
}

/// Past addresses for Windows' own completion list, which reads them from another thread.
#[implement(IEnumString)]
struct Words { all: Arc<Mutex<Vec<String>>>, at: Mutex<usize> }

impl IEnumString_Impl for Words_Impl {
    fn Next(&self, count: u32, out: *mut PWSTR, got: *mut u32) -> HRESULT {
        let (all, mut at) = (self.all.lock().unwrap(), self.at.lock().unwrap());
        let mut n = 0;
        while n < count {
            let Some(word) = all.get(*at) else { break };
            let word: Vec<u16> = [PLACE + *at as u16].into_iter().chain(wide(word)).collect();
            unsafe {
                let copy = CoTaskMemAlloc(word.len() * 2) as *mut u16;
                if copy.is_null() {
                    break;
                }
                copy.copy_from_nonoverlapping(word.as_ptr(), word.len());
                *out.add(n as usize) = PWSTR(copy);
            }
            *at += 1;
            n += 1;
        }
        if !got.is_null() {
            unsafe { *got = n };
        }
        if n == count { S_OK } else { S_FALSE }
    }
    fn Skip(&self, count: u32) -> HRESULT {
        *self.at.lock().unwrap() += count as usize;
        S_OK
    }
    fn Reset(&self) -> Result<()> {
        *self.at.lock().unwrap() = 0;
        Ok(())
    }
    fn Clone(&self) -> Result<IEnumString> {
        Ok(Words { all: self.all.clone(), at: Mutex::new(*self.at.lock().unwrap()) }.into())
    }
}

/// A line of the list under the address bar.
extern "system" fn suggested(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if m == WM_NOTIFY && (*(l.0 as *const NMHDR)).code == LVN_GETDISPINFOW {
            let room = (*(l.0 as *const NMLVDISPINFOW)).item.pszText.0;
            let done = DefSubclassProc(h, m, w, l);
            let item = &mut (*(l.0 as *mut NMLVDISPINFOW)).item;
            let text = item.pszText.0;
            if item.mask.0 & LVIF_TEXT.0 != 0 && !text.is_null() && placed(*text) {
                if text == room {
                    // Still inside the room given: the end moves with the words.
                    text.copy_from(text.add(1), item.pszText.len());
                } else {
                    item.pszText.0 = text.add(1);
                }
            }
            return done;
        }
        if m != WM_DRAWITEM {
            return DefSubclassProc(h, m, w, l);
        }
        let (d, t, scale) = (&*(l.0 as *const DRAWITEMSTRUCT), app().theme.get(), app().scale());
        let mut text = [0u16; 300];
        let mut item = LVITEMW { cchTextMax: text.len() as i32, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
        let n = SendMessageW(d.hwndItem, LVM_GETITEMTEXTW, Some(WPARAM(d.itemID as usize)), Some(LPARAM(&mut item as *mut _ as isize))).0 as usize;
        let on = d.itemState.0 & ODS_SELECTED.0 != 0;
        SetDCBrushColor(d.hDC, if on { t.hover } else { t.field });
        FillRect(d.hDC, &d.rcItem, HBRUSH(GetStockObject(DC_BRUSH).0));
        let old = SelectObject(d.hDC, app().fonts.borrow().small.into());
        SetTextColor(d.hDC, if on { t.over } else { t.ink });
        SetBkMode(d.hDC, TRANSPARENT);
        let mut r = RECT { left: d.rcItem.left + px(8, scale), ..d.rcItem };
        DrawTextW(d.hDC, &mut text[..n], &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(d.hDC, old);
        LRESULT(1)
    }
}

/// Enter and Esc in the address bar, and the first click that selects it all.
extern "system" fn address(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        match m {
            WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => {
                app().enter();
                return LRESULT(0);
            }
            WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => {
                app().editing.set(false);
                app().show_address();
                app().focus_page();
                return LRESULT(0);
            }
            // Alt+Enter: in a tab of its own.
            WM_SYSKEYDOWN if w.0 == VK_RETURN.0 as usize => {
                app().enter_beside();
                return LRESULT(0);
            }
            WM_PAINT if GetWindowTextLengthW(h) == 0 => {
                let done = DefSubclassProc(h, m, w, l);
                app().hint();
                return done;
            }
            // A line picked from the list, without the sign of its place.
            WM_SETTEXT if l.0 != 0 && placed(*(l.0 as *const u16)) => return DefSubclassProc(h, m, w, LPARAM(l.0 + 2)),
            // The beep of a single-line field.
            WM_CHAR | WM_SYSCHAR if w.0 == 13 || w.0 == 27 => return LRESULT(0),
            // Ctrl+Z comes as a character.
            WM_CHAR if w.0 == 26 && app().can_unwrite() => {
                app().unwrite();
                return LRESULT(0);
            }
            EM_UNDO | WM_UNDO if app().can_unwrite() => {
                app().unwrite();
                return LRESULT(1);
            }
            EM_CANUNDO if app().can_unwrite() => return LRESULT(1),
            WM_COPY | WM_CUT => app().clean_field(),
            // Not the control characters: Backspace, Ctrl+V, Ctrl+X, and Ctrl+Backspace (127).
            WM_CHAR if w.0 >= 32 && w.0 != 127 => return app().write(|| DefSubclassProc(h, m, w, l)),
            WM_CONTEXTMENU => {
                app().field_menu(l);
                return LRESULT(0);
            }
            WM_RBUTTONDOWN if GetFocus() != h => {
                let _ = SetFocus(Some(h));
                return LRESULT(0);
            }
            WM_LBUTTONDOWN if GetFocus() != h => {
                let _ = SetFocus(Some(h));
                return LRESULT(0);
            }
            _ => {}
        }
        DefSubclassProc(h, m, w, l)
    }
}

extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = APP.with(|a| a.get().copied()) else { return unsafe { DefWindowProcW(h, m, w, l) } };
    unsafe {
        match m {
            WM_PAINT => {
                a.paint();
                a.announce();
            }
            WM_GETOBJECT => return a.describe(h, w, l),
            WM_CONTEXTMENU if l.0 == -1 => a.menu(),
            WM_KILLFOCUS if IsChild(h, HWND(w.0 as _)).as_bool() => {
                a.ring.set(Hit::None);
                a.redraw();
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => {
                if let Some(c) = a.controller() {
                    engine::show(&c, w.0 != SIZE_MINIMIZED as usize);
                }
                a.arrange();
                a.save_soon();
            }
            WM_MOVE => {
                if let Some(c) = a.controller() {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
                a.save_soon();
            }
            WM_ACTIVATE => {
                a.away.set(w.0 & 0xffff == 0);
                a.redraw();
                return DefWindowProcW(h, m, w, l);
            }
            WM_GETMINMAXINFO => {
                let s = a.scale();
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(480, s), y: px(320, s) };
            }
            WM_NCCALCSIZE if w.0 != 0 => {
                let r = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                if a.full.get() {
                    return LRESULT(0);
                }
                let top = r.top;
                DefWindowProcW(h, m, w, l);
                r.top = top + if IsZoomed(h).as_bool() { edge(a.dpi()) } else { 0 };
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let base = DefWindowProcW(h, m, w, l);
                if base.0 != HTCLIENT as isize {
                    return base;
                }
                let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
                let _ = ScreenToClient(h, &mut p);
                let layout = a.layout.borrow();
                let hit = layout.hit(p.x, p.y, a.active.get());
                let on = match hit {
                    Hit::Min => HTMINBUTTON,
                    Hit::Max => HTMAXBUTTON,
                    Hit::Close => HTCLOSE,
                    _ if p.y < edge(a.dpi()) / 2 && !IsZoomed(h).as_bool() => HTTOP,
                    Hit::None if p.y < layout.strip => HTCAPTION,
                    _ => HTCLIENT,
                };
                return LRESULT(on as isize);
            }
            WM_NCMOUSEMOVE => {
                a.point(caption(w));
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                return DefWindowProcW(h, m, w, l);
            }
            WM_NCLBUTTONDOWN if caption(w) != Hit::None => a.down.set(caption(w)),
            WM_NCLBUTTONUP if caption(w) != Hit::None => {
                if a.down.replace(Hit::None) == caption(w) {
                    let max = if IsZoomed(h).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                    let cmd = match caption(w) { Hit::Min => SC_MINIMIZE, Hit::Max => max, _ => SC_CLOSE };
                    let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                }
            }
            WM_MOUSEMOVE => {
                let hit = a.hit(l);
                let x = l.0 as i16 as i32;
                if let (Some((start, side)), Hit::Tab(from)) = (a.grab.get(), a.down.get()) {
                    if from == a.active.get() && w.0 & 1 != 0 && (a.held.get().is_some() || (x - start).abs() > px(4, a.scale())) {
                        let last = a.layout.borrow().tabs.last().copied().unwrap_or_default();
                        let held = (x - side).clamp(0, last.x);
                        a.held.set(Some(held));
                        // The others make room when its middle is over their place.
                        let to = ((held + last.w / 2) / last.w.max(1)) as usize;
                        let mut tabs = a.tabs.borrow_mut();
                        if from != to && from.max(to) < tabs.len() {
                            // A quick hand skips places: the tabs in between keep their order.
                            let moved = tabs.remove(from);
                            tabs.insert(to, moved);
                            a.active.set(to);
                            a.down.set(Hit::Tab(to));
                            a.dragged.set(true);
                        }
                        drop(tabs);
                        a.stir();
                    }
                }
                a.point(hit);
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => a.point(Hit::None),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let hit = a.hit(l);
                if a.ring.get() != Hit::None {
                    a.leave();
                }
                a.down.set(hit);
                SetCapture(h);
                let x = l.0 as i16 as i32;
                a.grab.set(a.layout.borrow().rect(hit).map(|r| (x, x - r.x)));
                match hit {
                    Hit::Tab(i) if i != a.active.get() => a.select(i),
                    _ => a.redraw(),
                }
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let (down, hit) = (a.down.replace(Hit::None), a.hit(l));
                if a.dragged.replace(false) {
                    a.save_soon();
                } else if down == hit {
                    a.click(hit);
                }
                a.redraw();
            }
            // Let go, or taken away by another window: the tab slides to its place.
            WM_CAPTURECHANGED => {
                a.grab.set(None);
                a.held.set(None);
                a.stir();
            }
            WM_MBUTTONUP => {
                if let Hit::Tab(i) | Hit::CloseTab(i) = a.hit(l) {
                    a.close_at(i);
                }
            }
            WM_RBUTTONUP => {
                if let Hit::Tab(i) | Hit::CloseTab(i) = a.hit(l) {
                    let mut at = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
                    let _ = ClientToScreen(h, &mut at);
                    a.tab_menu(i, at);
                }
            }
            // The extra buttons of a mouse or keyboard (APPCOMMAND_BROWSER_BACKWARD is 1, and so on).
            WM_APPCOMMAND => {
                a.run(match (l.0 >> 16) as u32 & 0xfff {
                    1 => Cmd::Back,
                    2 => Cmd::Forward,
                    3 => Cmd::Reload,
                    4 => Cmd::Stop,
                    5 => Cmd::Address,
                    6 => Cmd::Bookmarks,
                    _ => return DefWindowProcW(h, m, w, l),
                });
                return LRESULT(1);
            }
            WM_COMMAND => {
                let (id, code) = (w.0 & 0xffff, (w.0 >> 16) as u32);
                if l.0 == a.edit.0 as isize {
                    if code == EN_SETFOCUS {
                        a.start_editing();
                    } else if code == EN_CHANGE && a.editing.get() {
                        // The field draws only the new letter, and leaves the hint under it. Only then:
                        // clearing it at every letter makes the text flicker.
                        let empty = GetWindowTextLengthW(a.edit) == 0;
                        if a.hinted.replace(empty) || empty {
                            let _ = InvalidateRect(Some(a.edit), None, true);
                        }
                        a.suggest();
                    } else if code == EN_KILLFOCUS && !a.away.get() && a.editing.replace(false) {
                        a.show_address();
                    }
                } else if let Some((cmd, name)) = MENU.get(id.wrapping_sub(MENU_ID)) {
                    if !name.is_empty() {
                        a.run(*cmd);
                    }
                }
            }
            WM_NOTIFY => {
                let n = &mut *(l.0 as *mut NMTTDISPINFOW);
                if n.hdr.hwndFrom == a.tip && n.hdr.code == TTN_GETDISPINFOW {
                    thread_local!(static TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) });
                    SendMessageW(a.tip, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(px(420, a.scale()) as isize)));
                    TEXT.with(|t| {
                        *t.borrow_mut() = wide(&a.tip_text());
                        n.lpszText = PWSTR(t.borrow_mut().as_mut_ptr());
                    });
                }
            }
            WM_CTLCOLOREDIT => {
                let (dc, t) = (HDC(w.0 as _), a.theme.get());
                SetTextColor(dc, t.ink);
                SetBkColor(dc, t.field);
                return LRESULT(a.field.get().0 as isize);
            }
            WM_TIMER if w.0 == SAVE => {
                let _ = KillTimer(Some(h), SAVE);
                a.unsaved.set(false);
                a.save_session();
            }
            WM_TIMER if w.0 == TICK => a.tick(),
            WM_TIMER if w.0 == LEAVE => a.leave_pages(true),
            WM_TIMER if w.0 == AGAIN => {
                let _ = KillTimer(Some(h), AGAIN);
                a.start_engine();
            }
            WM_TIMER if w.0 == ASK => {
                let _ = KillTimer(Some(h), ASK);
                a.ask();
            }
            WM_OFFERS => a.take_offers(),
            WM_LISTS => a.take_lists(),
            WM_KNOWN => a.take_known(),
            WM_TONE => a.take_tone(),
            WM_FRAME => a.frame(),
            WM_LATER => {
                let next = a.later.borrow_mut().pop_front();
                match next {
                    Some(Later::Do(cmd)) => a.run(cmd),
                    Some(Later::Close(id)) => {
                        let at = a.tabs.borrow().iter().position(|t| t.id == id);
                        if let Some(i) = at {
                            a.close_tab(i);
                        }
                    }
                    Some(Later::Leave) => a.leave_pages(false),
                    Some(Later::Notify(id, q)) => a.notifications(id, q),
                    Some(Later::EngineGone(life)) => if life == a.life.get() { a.engine_gone() },
                    Some(Later::PageGone(id, life)) => if life == a.life.get() { a.page_gone(id) },
                    Some(Later::Import) => a.import(),
                    Some(Later::Pick(id, place, from)) => a.pick_login(id, place, &from),
                    Some(Later::Offer) => a.offer_password(),
                    Some(Later::Passwords(name)) => a.import_passwords(&name),
                    Some(Later::Export) => a.export(),
                    Some(Later::Open(words)) => a.open_links(&words),
                    Some(Later::Browser(on)) => a.browser(on),
                    Some(Later::Press(node)) => a.press(node),
                    Some(Later::Focus(node)) => a.focus(node),
                    None => {}
                }
            }
            WM_COPYDATA => {
                // Any program can send this: it is a list of addresses and nothing more.
                let d = &*(l.0 as *const COPYDATASTRUCT);
                if d.dwData != OPEN || d.cbData > 1 << 16 || d.lpData.is_null() || a.args.private {
                    return LRESULT(0);
                }
                let text = String::from_utf8_lossy(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize));
                a.later(Later::Open(text.lines().map(String::from).collect()));
                return LRESULT(1);
            }
            WM_SETTINGCHANGE => {
                a.dress();
                if w.0 == SPI_SETDESKWALLPAPER.0 as usize {
                    // The old one fades into the new.
                    a.look_at_desktop(Duration::from_millis(1500));
                }
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                a.resize_text();
            }
            WM_SETFOCUS => {
                // Coming back to the window means coming back to the page, or to what was being typed.
                if a.ring.get() != Hit::None {
                    a.redraw();
                } else if a.editing.get() || a.blank() {
                    let _ = SetFocus(Some(a.edit));
                } else if let Some(c) = a.controller() {
                    let _ = c.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
            WM_ENDSESSION if w.0 != 0 => a.save_session(),
            WM_CLOSE => {
                let loads = a.loads.borrow().clone();
                if loads.iter().any(engine::running) && !a.sure("C'è un download in corso: chiudendo si interrompe.\n\nChiudere lo stesso?") {
                    return LRESULT(0);
                }
                a.close(&[], true);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// Waits for the screen on a thread of its own, so the window never does. Asleep unless something moves.
fn clock(hwnd: HWND) -> mpsc::Sender<()> {
    let (ask, asked) = mpsc::channel();
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        while asked.recv().is_ok() {
            let from = Instant::now();
            // Without a screen to wait for it answers at once.
            if unsafe { DwmFlush() }.is_err() || from.elapsed() < Duration::from_micros(500) {
                std::thread::sleep(Duration::from_millis(4));
            }
            let _ = unsafe { PostMessageW(Some(HWND(to as _)), WM_FRAME, WPARAM(0), LPARAM(0)) };
        }
    });
    ask
}

fn edge(scale: i32) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CYSIZEFRAME, scale as u32) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, scale as u32) }
}

fn caption(w: WPARAM) -> Hit {
    match w.0 as u32 {
        HTMINBUTTON => Hit::Min,
        HTMAXBUTTON => Hit::Max,
        HTCLOSE => Hit::Close,
        _ => Hit::None,
    }
}
