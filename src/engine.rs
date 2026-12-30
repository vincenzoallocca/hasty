//! The only file that talks to the web engine (WebView2). The rest of the browser sees tabs
//! by number and the few functions here, so another engine means another version of this file.

use crate::{app::app, shield::Verdict};
use std::path::Path;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, Result, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{Foundation::*, System::Com::IStream, UI::{Input::KeyboardAndMouse::*, Shell::SHCreateMemStream}},
};

pub type Env = ICoreWebView2Environment;
pub type View = ICoreWebView2;
pub type Controller = ICoreWebView2Controller;

/// A page that asked for a new window, waiting for its tab.
pub struct Opener(ICoreWebView2NewWindowRequestedEventArgs, ICoreWebView2Deferral);

impl Opener {
    fn answer(&self, view: Option<&View>) {
        unsafe {
            if let Some(view) = view {
                let _ = self.0.SetNewWindow(view);
            }
        }
    }
}

/// The page that asked is kept waiting until this, whatever happened to its new tab.
impl Drop for Opener {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.SetHandled(true);
            let _ = self.1.Complete();
        }
    }
}

/// A site that wants to send notifications, waiting for an answer.
pub struct Question(ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral);

impl Question {
    pub fn site(&self) -> String {
        text(|p| unsafe { self.0.Uri(p) })
    }
    pub fn clicked(&self) -> bool {
        flag(|b| unsafe { self.0.IsUserInitiated(b) })
    }
    /// Kept for the next times; `None` refuses only this one.
    pub fn answer(&self, yes: Option<bool>) -> Result<()> {
        unsafe {
            self.0.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?.SetSavesInProfile(yes.is_some())?;
            self.0.SetState(if yes == Some(true) { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })
        }
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        let _ = unsafe { self.1.Complete() };
    }
}

fn text(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    match get(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

fn flag(get: impl FnOnce(*mut BOOL) -> Result<()>) -> bool {
    let mut b = BOOL(0);
    get(&mut b).is_ok() && b.as_bool()
}

/// Back and Forward show the page as it was, at once, instead of loading it again. The engine can but
/// leaves it off. Two pages for two minutes: each costs some 40 MB, and six, its own measure, far more.
/// The names are the engine's own, not promised to anyone: only who chose the fast mode has them, and if
/// the engine drops them the pages load again.
const KEPT: &str = "--enable-features=BackForwardCache,BackForwardCacheSize:cache_size/2/foreground_cache_size/2,BackForwardCacheTimeToLiveControl:time_to_live_seconds/120";

/// The engine installed on this computer, or none.
pub fn version() -> Option<String> {
    let v = text(|p| unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), p) });
    (!v.is_empty()).then_some(v)
}

/// `kept` turns on what `KEPT` says. All the windows open on one `data` must say the same.
pub fn start(data: &Path, kept: bool) -> Result<()> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        let scheme = CoreWebView2CustomSchemeRegistration::new("hasty".into());
        scheme.set_treat_as_secure(true);
        scheme.set_has_authority_component(true);
        options.set_scheme_registrations(vec![Some(scheme.into())]);
        if kept {
            options.set_additional_browser_arguments(KEPT.into());
        }
        let options: ICoreWebView2EnvironmentOptions = options.into();
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data),
            &options,
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|done, env| {
                if let Some(env) = &env {
                    // Windows updates the engine by itself, but a running one stays as it is.
                    let _ = env.add_NewBrowserVersionAvailable(&NewBrowserVersionAvailableEventHandler::create(Box::new(|_, _| {
                        app().on_new_engine();
                        Ok(())
                    })), &mut 0);
                }
                app().engine_ready(done.and_then(|()| env.ok_or_else(|| E_POINTER.into())));
                Ok(())
            })),
        )
    }
}

/// Makes the page area of tab `id`; `App::tab_ready` hears about it.
pub fn open(env: &Env, hwnd: HWND, id: u32, profile: &str, private: bool, opener: Option<Opener>) -> Result<()> {
    unsafe {
        let env: ICoreWebView2Environment10 = env.cast()?;
        let options = env.CreateCoreWebView2ControllerOptions()?;
        options.SetProfileName(&HSTRING::from(profile))?;
        options.SetIsInPrivateModeEnabled(private)?;
        env.CreateCoreWebView2ControllerWithOptions(
            hwnd,
            &options,
            &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |done, ctl| {
                let made = done.and_then(|()| ctl.ok_or_else(|| E_POINTER.into())).and_then(|c: Controller| {
                    let view = c.CoreWebView2()?;
                    connect(id, &c, &view)?;
                    Ok((c, view))
                });
                if let Some(o) = &opener {
                    o.answer(made.as_ref().ok().map(|(_, v)| v));
                }
                app().tab_ready(id, made, opener.is_some());
                Ok(())
            })),
        )
    }
}

fn connect(id: u32, ctl: &Controller, view: &View) -> Result<()> {
    let mut t = 0i64;
    let life = app().life.get();
    unsafe {
        let settings = view.Settings()?;
        settings.SetIsStatusBarEnabled(true)?;
        settings.SetAreHostObjectsAllowed(false)?;
        view.add_SourceChanged(&SourceChangedEventHandler::create(Box::new(move |v, _| {
            if let Some(v) = v {
                app().on_address(id, text(|p| v.Source(p)));
            }
            Ok(())
        })), &mut t)?;
        view.add_HistoryChanged(&HistoryChangedEventHandler::create(Box::new(move |v, _| {
            if let Some(v) = v {
                app().on_moves(id, flag(|b| v.CanGoBack(b)), flag(|b| v.CanGoForward(b)));
            }
            Ok(())
        })), &mut t)?;
        view.add_DocumentTitleChanged(&DocumentTitleChangedEventHandler::create(Box::new(move |v, _| {
            if let Some(v) = v {
                app().on_title(id, text(|p| v.DocumentTitle(p)));
            }
            Ok(())
        })), &mut t)?;
        view.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |v, args| {
            let (mut trip, mut kind) = (0, COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT);
            if let Some(a) = args {
                a.NavigationId(&mut trip)?;
                a.cast::<ICoreWebView2NavigationStartingEventArgs3>()?.NavigationKind(&mut kind)?;
                if let Some(v) = v {
                    app().on_dress(id, &v, &text(|p| a.Uri(p)), true);
                }
            }
            app().on_leaving(id, trip, kind == COREWEBVIEW2_NAVIGATION_KIND_NEW_DOCUMENT);
            Ok(())
        })), &mut t)?;
        view.add_ContentLoading(&ContentLoadingEventHandler::create(Box::new(move |v, args| {
            for js in app().scripts(id) {
                let _ = v.as_ref().map(|v| v.ExecuteScript(&js, None));
            }
            app().on_arriving(id, args.is_some_and(|a| flag(|b| a.IsErrorPage(b))));
            Ok(())
        })), &mut t)?;
        view.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |v, args| {
            let (mut ok, mut trip, mut why, mut code) = (false, 0, COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN, 0);
            if let Some(a) = args {
                ok = flag(|b| a.IsSuccess(b));
                a.NavigationId(&mut trip)?;
                a.WebErrorStatus(&mut why)?;
                a.cast::<ICoreWebView2NavigationCompletedEventArgs2>()?.HttpStatusCode(&mut code)?;
            }
            if !app().on_loaded(id, trip, ok, if matches!(code, 404 | 410) { crate::rules::LOST } else if ok || code != 0 { "" } else { fault(why) }) {
                // Another address was entered meanwhile: this is the old one giving way.
                return Ok(());
            }
            if let Some(v) = v {
                // A page that was refused, stopped or turned into a download never arrived.
                app().on_address(id, text(|p| v.Source(p)));
            }
            Ok(())
        })), &mut t)?;
        view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                if app().verdict(id, &text(|p| args.Uri(p)), "", "popup") != Verdict::Pass {
                    args.SetHandled(true)?;
                } else if flag(|b| args.IsUserInitiated(b)) {
                    app().open_from_page(id, Opener(args.clone(), args.GetDeferral()?));
                } else {
                    // A window nobody clicked for.
                    args.SetHandled(true)?;
                }
            }
            Ok(())
        })), &mut t)?;
        view.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(a) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
            a.PermissionKind(&mut kind)?;
            // The engine asks for the others by itself; this one it refuses without a word.
            if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                app().later(crate::app::Later::Notify(id, Question(a.clone(), a.GetDeferral()?)));
            }
            Ok(())
        })), &mut t)?;
        view.add_WindowCloseRequested(&WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            app().later(crate::app::Later::Close(id));
            Ok(())
        })), &mut t)?;
        view.add_ContainsFullScreenElementChanged(&ContainsFullScreenElementChangedEventHandler::create(Box::new(move |v, _| {
            if let Some(v) = v {
                app().on_full_screen(id, flag(|b| v.ContainsFullScreenElement(b)));
            }
            Ok(())
        })), &mut t)?;
        view.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
            if let Some(a) = args {
                a.ProcessFailedKind(&mut kind)?;
            }
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                app().later(crate::app::Later::EngineGone(life));
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                app().later(crate::app::Later::PageGone(id, life));
            }
            Ok(())
        })), &mut t)?;
        view.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |v, args| {
            if let (Some(a), Some(v)) = (args, v) {
                // Only the browser's own pages may ask for anything.
                let said = text(|p| a.TryGetWebMessageAsString(p));
                let from = text(|p| a.Source(p));
                if from.starts_with("hasty://") {
                    app().on_message(id, &said);
                }
                heard(id, &said, &from, Place::Page(v));
            }
            Ok(())
        })), &mut t)?;
        view.AddScriptToExecuteOnDocumentCreated(WATCH, None)?;
        view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(LOGIN), None)?;
        view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(app().press_script()), None)?;
        if let Ok(v) = view.cast::<ICoreWebView2_4>() {
            v.add_FrameCreated(&FrameCreatedEventHandler::create(Box::new(move |_, args| {
                args.map_or(Ok(()), |a| listen(id, &a.Frame()?))
            })), &mut t)?;
        }
        ctl.add_ZoomFactorChanged(&ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
            let mut z = 1.0;
            if let Some(c) = c {
                c.ZoomFactor(&mut z)?;
                app().on_zoom(id, (z * 100.0).round() as i32);
            }
            Ok(())
        })), &mut t)?;
        view.add_FrameNavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |v, args| {
            if let (Some(v), Some(a)) = (v, args) {
                let url = text(|p| a.Uri(p));
                if app().verdict(id, &url, "", "subdocument") == Verdict::Pass {
                    app().on_dress(id, &v, &url, false);
                } else {
                    a.SetCancel(true)?;
                }
            }
            Ok(())
        })), &mut t)?;
        view.AddWebResourceRequestedFilter(w!("hasty://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT)?;
        view.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |v, args| {
            if let (Some(a), Some(env)) = (args, app().env()) {
                let url = text(|p| a.Request().and_then(|r| r.Uri(p)));
                if url.starts_with("hasty://") {
                    if let (Some(v), "permessi") = (v, crate::rules::host(&url)) {
                        // The engine gives these only later: the page waits for them.
                        let wait = a.GetDeferral()?;
                        let late = wait.clone();
                        return permits(&v, move |list| {
                            app().permits.replace(list);
                            let _ = serve(&env, &a, &url);
                            let _ = wait.Complete();
                        }).inspect_err(|_| { let _ = late.Complete(); });
                    }
                    return serve(&env, &a, &url);
                }
                let mut what = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                a.ResourceContext(&mut what)?;
                // Sponsored links pass through these hosts: a page somebody opened is let through.
                // Frames say DOCUMENT too; they are refused as they start (FrameNavigationStarting).
                if what != COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                    let kind = WATCHED.iter().find(|k| k.0 == what).map_or("other", |k| k.1);
                    // A frame's own requests count as its own, not as the page's.
                    let from = text(|p| a.Request().and_then(|r| r.Headers()).and_then(|h| h.GetHeader(w!("Referer"), p)));
                    match app().verdict(id, &url, &from, kind) {
                        Verdict::Pass => {}
                        Verdict::Refuse => a.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?)?,
                        Verdict::Instead(kind, body) => {
                            let body = SHCreateMemStream(Some(&body));
                            a.SetResponse(&env.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), &HSTRING::from(format!("Content-Type: {kind}\r\nAccess-Control-Allow-Origin: *")))?)?
                        }
                    }
                }
            }
            Ok(())
        })), &mut t)?;
        ctl.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(a) = args else { return Ok(()) };
            let (mut kind, mut vk) = (COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP, 0);
            a.KeyEventKind(&mut kind)?;
            a.VirtualKey(&mut vk)?;
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                // The engine's own search opens with the last words looked for: better than ours.
                if let Some(cmd) = keys(vk).filter(|c| *c != crate::rules::Cmd::Find) {
                    a.SetHandled(true)?;
                    // The engine waits for this handler: do the work after it.
                    app().later(crate::app::Later::Do(cmd));
                }
            }
            Ok(())
        })), &mut t)?;
        if let Ok(v) = view.cast::<ICoreWebView2_4>() {
            v.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(move |v, args| {
                if let Some(load) = args.and_then(|a| a.DownloadOperation().ok()) {
                    let mut t = 0i64;
                    let _ = load.add_StateChanged(&StateChangedEventHandler::create(Box::new(|load, _| {
                        let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                        if let Some(load) = load.filter(|l| l.State(&mut state).is_ok() && state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED) {
                            app().on_saved(text(|p| load.ResultFilePath(p)).into());
                        }
                        Ok(())
                    })), &mut t);
                    app().on_load(load);
                }
                // The address led to a file: the page on screen is still the old one.
                if let Some(v) = v {
                    app().on_download(id);
                    app().on_address(id, text(|p| v.Source(p)));
                }
                Ok(())
            })), &mut t)?;
        }
        if let Ok(v) = view.cast::<ICoreWebView2_8>() {
            v.add_IsDocumentPlayingAudioChanged(&IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v.and_then(|v| v.cast::<ICoreWebView2_8>().ok()) {
                    app().on_audio(id, flag(|b| v.IsDocumentPlayingAudio(b)));
                }
                Ok(())
            })), &mut t)?;
        }
        if let Ok(v) = view.cast::<ICoreWebView2_14>() {
            v.add_ServerCertificateErrorDetected(&ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    app().on_bad_certificate(&text(|p| a.RequestUri(p)));
                }
                Ok(())
            })), &mut t)?;
        }
        if let Ok(v) = view.cast::<ICoreWebView2_15>() {
            v.add_FaviconChanged(&FaviconChangedEventHandler::create(Box::new(move |v, _| {
                let Some(v) = v.and_then(|v| v.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                if text(|p| v.FaviconUri(p)).is_empty() {
                    app().on_icon(id, None);
                    return Ok(());
                }
                v.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &GetFaviconCompletedHandler::create(Box::new(move |done, png: Option<IStream>| {
                    app().on_icon(id, png.filter(|_| done.is_ok()));
                    Ok(())
                })))
            })), &mut t)?;
        }
    }
    Ok(())
}

/// The engine's own error page speaks of proxies and DNS: the same in plain words, for the
/// faults somebody can do something about.
fn fault(why: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    match why {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "Non trovo questo sito. Controlla com'è scritto l'indirizzo; se non si aprono nemmeno gli altri siti, manca Internet.",
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "Manca Internet. Controlla il Wi-Fi o il cavo, poi premi Ricarica.",
        // A connection refused has no name of its own.
        COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE | COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT | COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => {
            "Questa pagina adesso non si apre. Premi Ricarica tra qualche minuto; se non si aprono nemmeno gli altri siti, controlla Internet."
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => {
            "Il sito non riesce a dimostrare chi è: non scriverci password o dati, torna indietro. Controlla anche data e ora del PC."
        }
        _ => "",
    }
}

pub type Load = ICoreWebView2DownloadOperation;

pub fn running(load: &Load) -> bool {
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
    unsafe { load.State(&mut state) }.is_ok() && state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS
}

/// Percent. Set from here it stays through navigations and is not reported back.
pub fn zoom(ctl: &Controller, percent: i32) {
    let (mut now, new) = (0.0, percent as f64 / 100.0);
    unsafe {
        if ctl.ZoomFactor(&mut now).is_ok() && (now - new).abs() > 0.001 {
            let _ = ctl.SetZoomFactor(new);
        }
    }
}

/// The colour under the page, seen until it draws: white flashed at every new tab in a dark window.
pub fn ground(ctl: &Controller, c: COLORREF) {
    if let Ok(ctl) = ctl.cast::<ICoreWebView2Controller2>() {
        let _ = unsafe { ctl.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: c.0 as u8, G: (c.0 >> 8) as u8, B: (c.0 >> 16) as u8 }) };
    }
}

/// The page may have a `print` of its own, and a PDF has none.
pub fn print(view: &View) -> Result<()> {
    unsafe { view.cast::<ICoreWebView2_16>()?.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER) }
}

/// What a site asked for, in words and in the engine's number; the site; whether it was let.
pub type Permit = (&'static str, i32, String, bool);

/// Reads every answer kept for the sites of this profile; `done` is called later, and always once.
fn permits(view: &View, done: impl FnOnce(Vec<Permit>) + 'static) -> Result<()> {
    unsafe {
        view.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile4>()?.GetNonDefaultPermissionSettings(
            &GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, all| {
                let read = |all: ICoreWebView2PermissionSettingCollectionView| -> Result<Vec<Permit>> {
                    let mut n = 0;
                    all.Count(&mut n)?;
                    (0..n).map(|i| {
                        let p = all.GetValueAtIndex(i)?;
                        let (mut kind, mut state) = (COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION, COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                        p.PermissionKind(&mut kind)?;
                        p.PermissionState(&mut state)?;
                        let name = match kind {
                            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "Microfono",
                            COREWEBVIEW2_PERMISSION_KIND_CAMERA => "Fotocamera",
                            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "Posizione",
                            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "Notifiche",
                            COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "Sensori di movimento",
                            COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "Leggere gli appunti",
                            COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "Più download insieme",
                            COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "Modificare i file",
                            COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => "Riproduzione automatica",
                            COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "Caratteri installati",
                            COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "Strumenti MIDI",
                            COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "Disporre le finestre sugli schermi",
                            _ => "Altro permesso",
                        };
                        Ok((name, kind.0, text(|t| p.PermissionOrigin(t)), state == COREWEBVIEW2_PERMISSION_STATE_ALLOW))
                    }).collect()
                };
                done(all.and_then(|all| read(all).ok()).unwrap_or_default());
                Ok(())
            })),
        )
    }
}

/// Changes one answer: 0 asks again, 1 allows, 2 refuses (the engine's own numbers).
pub fn permit(view: &View, kind: i32, site: &str, state: i32) -> Result<()> {
    let page = view.clone();
    unsafe {
        view.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile4>()?.SetPermissionState(
            COREWEBVIEW2_PERMISSION_KIND(kind), &HSTRING::from(site), COREWEBVIEW2_PERMISSION_STATE(state.clamp(0, 2)),
            &SetPermissionStateCompletedHandler::create(Box::new(move |done| {
                tell(&page, if done.is_ok() { "Salvato. Se il sito è aperto, ricaricalo." } else { "Non sono riuscito a cambiare questo permesso." });
                Ok(())
            })),
        )
    }
}

/// Answers a request for one of the browser's own pages.
fn serve(env: &Env, args: &ICoreWebView2WebResourceRequestedEventArgs, url: &str) -> Result<()> {
    let (html, policy) = app().own_page(url);
    let headers = format!("Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {policy}");
    unsafe {
        let body = SHCreateMemStream(Some(html.as_bytes()));
        args.SetResponse(&env.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), &HSTRING::from(headers))?)
    }
}

/// What the blocker looks at. Style sheets and fonts are left to the engine: they are many, they hold
/// the page up, and they are hardly ever ads.
const WATCHED: [(COREWEBVIEW2_WEB_RESOURCE_CONTEXT, &str); 9] = [
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, "script"), (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, "image"),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, "xmlhttprequest"), (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, "xmlhttprequest"),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, "media"), (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING, "ping"),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE, "xmlhttprequest"), (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT, "other"),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER, "other"),
];

/// Starts or stops hearing of each request of a page. Off, not one comes here.
pub fn guard(view: &View, on: bool) -> Result<()> {
    unsafe {
        let v = view.cast::<ICoreWebView2_22>()?;
        for (what, _) in WATCHED {
            if on {
                v.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("http*"), what, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
            } else {
                v.RemoveWebResourceRequestedFilterWithRequestSourceKinds(w!("http*"), what, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
            }
        }
        Ok(())
    }
}

/// Gives the pages to come a script; `App::on_dressed` hears the name it goes by, or that it was refused.
/// Asked for as a page starts, it is nearly always there before the page's own; a site that answers at once
/// can come first, so it is given again as the page begins (`App::scripts`). Never hold the page for that answer:
/// the engine gives it only once the page goes on.
pub fn wear(id: u32, view: &View, dress: std::rc::Rc<crate::shield::Dress>) -> Result<()> {
    let (v, js) = (view.clone(), HSTRING::from(&dress.script));
    unsafe {
        view.AddScriptToExecuteOnDocumentCreated(&js, &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |done, name| {
            app().on_dressed(id, &v, &dress, done.is_ok().then_some(name));
            Ok(())
        })))
    }
}

pub fn undress(view: &View, name: &str) {
    let _ = unsafe { view.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(name)) };
}

/// An answer for the page or the frame that asked.
pub fn reply(place: &Place, what: &serde_json::Value) {
    let what = HSTRING::from(what.to_string());
    let _ = unsafe {
        match place {
            Place::Page(v) => v.PostWebMessageAsJson(&what),
            Place::Frame(f) => f.cast::<ICoreWebView2Frame2>().and_then(|f| f.PostWebMessageAsJson(&what)),
        }
    };
}

/// Opens the engine's search box over the page.
pub fn find(env: &Env, view: &View) -> Result<()> {
    unsafe {
        let options = env.cast::<ICoreWebView2Environment15>()?.CreateFindOptions()?;
        view.cast::<ICoreWebView2_28>()?.Find()?.Start(&options, &FindStartCompletedHandler::create(Box::new(|_| Ok(()))))
    }
}

/// Whether the click that is opening a page wants it behind: Ctrl, or the wheel button.
/// shortcut: the engine does not say which button it was, so this asks Windows for a press since
/// the last call; `App::tick` calls it too, to forget old ones.
pub fn behind() -> bool {
    let key = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) };
    let wheel = key(VK_MBUTTON) != 0;
    (wheel || key(VK_CONTROL) < 0) && key(VK_SHIFT) >= 0
}

/// The line picked in the address bar's list, if any.
pub fn chosen(list: &windows::Win32::UI::Shell::IAutoCompleteDropDown) -> String {
    let mut flags = 0;
    let line = text(|p| unsafe { list.GetDropDownStatus(&mut flags, p) });
    line.trim_start_matches(|c| crate::app::placed(c as u32 as u16)).to_string()
}

/// Whether the address bar's list is open.
pub fn dropped(list: &windows::Win32::UI::Shell::IAutoCompleteDropDown) -> bool {
    let mut flags = 0;
    text(|p| unsafe { list.GetDropDownStatus(&mut flags, p) });
    flags & windows::Win32::UI::Shell::ACDD_VISIBLE != 0
}

/// The shortcut being pressed now, if it is one of ours.
pub fn keys(vk: u32) -> Option<crate::rules::Cmd> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    crate::rules::shortcut(vk, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU))
}

/// The profile's own switches; they are kept by the engine and shared by its tabs.
pub fn apply(view: &View, s: &crate::store::Settings) -> Result<()> {
    unsafe {
        // Hasty keeps the passwords itself; the engine still fills those it had saved before.
        let p = view.cast::<ICoreWebView2_13>()?.Profile()?;
        p.SetPreferredColorScheme(COREWEBVIEW2_PREFERRED_COLOR_SCHEME(s.look.clamp(0, 2)))?;
        p.cast::<ICoreWebView2Profile3>()?
            .SetPreferredTrackingPreventionLevel(COREWEBVIEW2_TRACKING_PREVENTION_LEVEL(s.tracking.clamp(0, 3)))?;
        p.cast::<ICoreWebView2Profile6>()?.SetIsPasswordAutosaveEnabled(false)
    }
}

/// What the engine itself remembers of the pages opened.
pub fn clear_history(view: &View) -> Result<()> {
    unsafe {
        view.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?.ClearBrowsingData(
            COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY,
            &ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(()))),
        )
    }
}

pub fn clear_data(view: &View) -> Result<()> {
    unsafe {
        view.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?.ClearBrowsingDataAll(
            &ClearBrowsingDataCompletedHandler::create(Box::new(|done| {
                app().notice(if done.is_ok() { "Cookie, cache e dati dei siti cancellati. Le password salvate in Hasty sono rimaste." } else { "Non sono riuscito a cancellare i dati dei siti." });
                Ok(())
            })),
        )
    }
}

/// A line for the page on screen, which must be one of the browser's own.
pub fn tell(view: &View, line: &str) {
    if text(|p| unsafe { view.Source(p) }).starts_with("hasty://") {
        let _ = unsafe { view.PostWebMessageAsString(&HSTRING::from(line)) };
    }
}

/// An answer with parts, for a page of the browser's own.
pub fn answer(view: &View, what: &serde_json::Value) {
    if text(|p| unsafe { view.Source(p) }).starts_with("hasty://") {
        let _ = unsafe { view.PostWebMessageAsJson(&HSTRING::from(what.to_string())) };
    }
}

pub fn navigate(view: &View, url: &str) -> Result<()> {
    unsafe { view.Navigate(&HSTRING::from(url)) }
}

pub fn show(ctl: &Controller, on: bool) {
    unsafe {
        let _ = ctl.SetIsVisible(on);
        if let Ok(v) = ctl.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_19>()) {
            let _ = v.SetMemoryUsageTargetLevel(if on { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW });
        }
    }
}

/// Runs in every frame before the page does. It tells `heard` two things the engine keeps to itself:
/// that the user wrote something, and, every 20 seconds, that a microphone, a camera, a shared screen,
/// a call or a video in its own window is in use. It keeps nothing alive.
const WATCH: PCWSTR = w!(r"(()=>{const w=window.chrome&&chrome.webview;if(!w)return;const say=w.postMessage.bind(w);
const on=['keydown','beforeinput','input','change','paste','drop'],wrote=e=>{if(!e.isTrusted||e.type==='keydown'&&(e.key.length!==1||e.ctrlKey||e.metaKey))return;for(const t of on)removeEventListener(t,wrote,true);say('hasty:scritto')};
for(const t of on)addEventListener(t,wrote,{capture:true,passive:true});
let live=[],timer=0;const beat=()=>{live=live.filter(f=>f());if(live.length)say('hasty:usa');else{clearInterval(timer);timer=0}};
const use=f=>{live.push(f);if(!timer){timer=setInterval(beat,20000)}beat()};
const media=window.MediaDevices&&MediaDevices.prototype;
for(const n of ['getUserMedia','getDisplayMedia'])if(media&&media[n])media[n]=new Proxy(media[n],{apply(f,me,a){const p=Reflect.apply(f,me,a);p.then(s=>{for(const t of s.getTracks()){const r=new WeakRef(t);use(()=>r.deref()?.readyState==='live')}},()=>{});return p}});
if(window.RTCPeerConnection)window.RTCPeerConnection=new Proxy(RTCPeerConnection,{construct(f,a,n){const c=Reflect.construct(f,a,n),r=new WeakRef(c);c.addEventListener('connectionstatechange',()=>{const c=r.deref();if(c&&c.connectionState==='connected')use(()=>r.deref()?.connectionState==='connected')});return c}});
addEventListener('enterpictureinpicture',e=>{const v=e.target;use(()=>document.pictureInPictureElement===v)},true)})()");

/// The fields of a login: every password field that can be seen, the one to fill, and the user's name.
/// `last` is a password field that may since have become plain text, to show what is in it.
macro_rules! fields { () => { "const seen=e=>!e.disabled&&e.getClientRects().length>0&&getComputedStyle(e).visibility!=='hidden';
const find=last=>{const old=e=>e.autocomplete.includes('current-password'),strange=e=>/new-password|one-time/.test(e.autocomplete),texts=r=>[...r.querySelectorAll('input')].filter(e=>e!==last&&/^(text|email|tel)$/.test(e.type)&&seen(e));
let all=[...document.querySelectorAll('input[type=password]')].filter(seen);if(!all.length&&last&&last.isConnected&&seen(last))all=[last];
const p=all.length===1&&!strange(all[0])?all[0]:all.find(old)||null,any=p||all[all.length-1];let u;
if(any){const t=texts(any.form||document);u=t.find(e=>/username|email/.test(e.autocomplete))||t.filter(e=>e.compareDocumentPosition(any)&4).pop()}
else u=texts(document).find(e=>e.autocomplete.includes('username')||/^(username|user_?id|login|identifier)/i.test(e.name||e.id));
return {all,p,u:u||null}};" } }

/// Runs in every web page: asks for a login when it sees where one goes, and says what the user sent.
/// The answer never comes back this way, where the page could listen: see `fill`.
/// shortcut: fields inside a shadow root are not seen; look for them there when a site that matters needs it.
const LOGIN: &str = concat!("(()=>{const w=window.chrome&&chrome.webview;if(!w||!/^https?:$/.test(location.protocol))return;const say=w.postMessage.bind(w);", fields!(), "
let last=null,picked=false;const done=new WeakSet;
const ask=()=>{const f=find(last),e=f.p||f.u;if(!e||done.has(e)||e.value)return;done.add(e);say('hasty:chiede '+JSON.stringify({u:f.u?f.u.value:''}))};
const look=()=>{if(window.top===window)ask()};
document.addEventListener('DOMContentLoaded',look);addEventListener('load',()=>{look();setTimeout(look,1500)});
addEventListener('focusin',e=>{const t=e.target;if(!e.isTrusted||t.localName!=='input')return;if(t.type==='password')last=t;ask()},true);
const take=()=>{const f=find(last),full=f.all.filter(e=>e.value),p=full[full.length-1];if(!p){if(f.u&&f.u.value)say('hasty:utente '+f.u.value);return}
say('hasty:accede '+JSON.stringify({u:f.u?f.u.value:'',p:p.value}));for(const t of [700,2000,5000])setTimeout(()=>{if(!p.isConnected||!seen(p))say('hasty:entrato')},t)};
addEventListener('submit',e=>{if(e.isTrusted)take()},true);
addEventListener('keydown',e=>{if(e.isTrusted&&e.key==='Enter'&&e.target.localName==='input')take()},true);
addEventListener('click',e=>{if(!e.isTrusted||!e.target.closest)return;if(e.target.closest('button,input[type=submit],[role=button]'))return take();
const t=e.target;if(t.localName!=='input'||t.value&&picked)return;const f=find(last);if(t===f.p||t===f.u){picked=true;say('hasty:sceglie')}},true)})()");

/// The page, or the frame inside it, that asked for a login.
pub enum Place { Page(View), Frame(ICoreWebView2Frame) }

/// Writes a login where it was asked for. The words go inside a script that first checks where it is:
/// a page that took the other's place meanwhile gets nothing. `over` also replaces what is written there.
pub fn fill(place: &Place, site: &str, user: &str, pass: &str, over: bool) -> Result<()> {
    let js = format!("(()=>{{if(location.origin!=={})return;{}const f=find(),put=(e,v)=>{{if(!e||!v||e.value&&!{over}||e.value===v)return;Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);for(const t of ['input','change'])e.dispatchEvent(new Event(t,{{bubbles:true}}))}};put(f.u,{});put(f.p,{})}})()",
        serde_json::json!(site), fields!(), serde_json::json!(user), serde_json::json!(pass));
    match place {
        Place::Page(v) => ask(v, &js, |_| {}),
        Place::Frame(f) => unsafe { f.cast::<ICoreWebView2Frame2>()?.ExecuteScript(&HSTRING::from(js), &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())))) },
    }
}

/// Whether the page still shows a field for a password: then the login has not gone through.
pub fn still_asks(view: &View, then: impl FnOnce(bool) + 'static) -> Result<()> {
    ask(view, concat!("(()=>{", fields!(), "return find().all.length>0})()"), move |yes| then(yes != false))
}

/// What a page says through the scripts. Any page can say the same by itself: the first two only
/// keep its tab, "nomi" only tells it which rules concern it, and the others only ever get it a login
/// of the site it is on, `from`.
fn heard(id: u32, what: &str, from: &str, place: Place) {
    match what {
        "hasty:scritto" => return app().on_wrote(id),
        "hasty:usa" => return app().on_use(id),
        "hasty:sceglie" => return app().later(crate::app::Later::Pick(id, place, from.into())),
        "hasty:entrato" => return app().on_entered(id),
        _ => {}
    }
    if let Some(names) = what.strip_prefix("hasty:nomi ") {
        app().on_names(id, &place, from, names);
    } else if let Some(user) = what.strip_prefix("hasty:utente ") {
        app().on_user(id, from, user);
    } else if let Some((asks, said)) = what.strip_prefix("hasty:chiede ").map(|s| (true, s)).or(what.strip_prefix("hasty:accede ").map(|s| (false, s))) {
        let Ok(m) = serde_json::from_str::<serde_json::Value>(said) else { return };
        let (user, pass) = (m["u"].as_str().unwrap_or(""), m["p"].as_str().unwrap_or(""));
        if asks { app().on_asks(place, from, user) } else { app().on_login(id, from, user, pass) }
    }
}

/// Listens to a frame and to those inside it, which the page's own event leaves out.
fn listen(id: u32, frame: &ICoreWebView2Frame) -> Result<()> {
    let mut t = 0i64;
    app().on_frame(id, frame);
    unsafe {
        frame.cast::<ICoreWebView2Frame2>()?.add_WebMessageReceived(&FrameWebMessageReceivedEventHandler::create(Box::new(move |f, args| {
            if let (Some(a), Some(f)) = (args, f) {
                heard(id, &text(|p| a.TryGetWebMessageAsString(p)), &text(|p| a.Source(p)), Place::Frame(f));
            }
            Ok(())
        })), &mut t)?;
        // Never listen here to its NavigationStarting: the engine then forgets that the frame was refused.
        frame.cast::<ICoreWebView2Frame2>()?.add_ContentLoading(&FrameContentLoadingEventHandler::create(Box::new(move |f, _| {
            if let Some(f) = f.and_then(|f| f.cast::<ICoreWebView2Frame2>().ok()) {
                for js in app().scripts(id) {
                    let _ = f.ExecuteScript(&js, None);
                }
            }
            Ok(())
        })), &mut t)?;
        frame.cast::<ICoreWebView2Frame7>()?.add_FrameCreated(&FrameChildFrameCreatedEventHandler::create(Box::new(move |_, args| {
            args.map_or(Ok(()), |a| listen(id, &a.Frame()?))
        })), &mut t)
    }
}

pub type Frame = ICoreWebView2Frame;

pub fn gone(frame: &Frame) -> bool {
    let mut b = BOOL(0);
    unsafe { frame.IsDestroyed(&mut b) }.is_err() || b.as_bool()
}

/// Runs what was asked for with a command in the page and in its frames, those of other sites too.
pub fn everywhere(view: &View, frames: &[Frame], js: &str) {
    let js = HSTRING::from(js);
    let _ = unsafe { view.ExecuteScript(&js, None) };
    for f in frames.iter().filter(|f| !gone(f)) {
        let _ = f.cast::<ICoreWebView2Frame2>().and_then(|f| unsafe { f.ExecuteScript(&js, None) });
    }
}

/// Asks the page without it counting as a click, as ExecuteScript would.
fn ask(view: &View, js: &str, then: impl FnOnce(serde_json::Value) + 'static) -> Result<()> {
    let call = serde_json::json!({ "expression": js, "returnByValue": true }).to_string();
    unsafe {
        view.CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &HSTRING::from(call), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, answer| {
            then(serde_json::from_str::<serde_json::Value>(&answer).map(|mut v| v["result"]["value"].take()).unwrap_or_default());
            Ok(())
        })))
    }
}

/// What a page is about to lose if it is unloaded.
#[derive(Default)]
pub struct Left {
    /// Something written, a warning it would give, or a PDF: it may not be unloaded.
    pub holds: bool,
    pub scroll: (i64, i64),
    /// Its journey: the addresses and the place of the one on screen.
    pub been: (Vec<String>, usize),
}

/// True when the page would warn before being left. Pages nobody has clicked have no say.
macro_rules! warns { () => { "(()=>{const asks=w=>{let yes=false;try{if(w.navigator.userActivation.hasBeenActive){const e=w.document.createEvent('BeforeUnloadEvent');e.initEvent('beforeunload',false,true);w.dispatchEvent(e);yes=e.defaultPrevented||e.returnValue!==''}for(let i=0;i<w.length;i++)yes=asks(w[i])||yes}catch(_){}return yes};return asks(window)})()" } }

/// Looks at what the page holds, then pauses it. `App::on_asleep` hears how it went. `wrote`: the user
/// has written in it. A field with text is not enough: pages fill and tick their own.
pub fn sleep(id: u32, view: &View, wrote: bool) -> Result<()> {
    // Any text at all counts: frameworks copy what is typed into the default value. A site allowed to
    // notify stays awake (null): asleep it could not.
    const LOOK: &str = concat!("(()=>{try{if(self.Notification&&Notification.permission==='granted')return null;const plain=/^(hidden|submit|button|reset|image|range|color)$/;const typed=r=>{for(const e of r.querySelectorAll('*')){if(e.shadowRoot&&typed(e.shadowRoot))return true;const n=e.localName;if(n==='textarea'){if(e.value)return true}else if(n==='input'){if(e.type==='checkbox'||e.type==='radio'){if(e.checked!==e.defaultChecked)return true}else if(!plain.test(e.type)&&e.value)return true}else if(n==='select'){for(const o of e.options)if(o.selected&&!o.defaultSelected&&o.index>0)return true}else if(n==='iframe'){let d=null;try{d=e.contentDocument}catch(_){}if(d?typed(d):e.offsetWidth>20&&e.offsetHeight>20)return true}else if(e.isContentEditable&&e.textContent.trim())return true}return false};return [document.contentType==='application/pdf'||WROTE&&typed(document)||", warns!(), ",Math.round(scrollX),Math.round(scrollY)]}catch(_){return [true,0,0]}})()");
    let (v, paused) = (view.clone(), view.cast::<ICoreWebView2_3>()?);
    ask(view, &LOOK.replace("WROTE", if wrote { "true" } else { "false" }), move |a| {
        if a.is_null() {
            return app().on_asleep(id, false, Left::default());
        }
        let mut left = Left { holds: a[0].as_bool().unwrap_or(true), scroll: (a[1].as_i64().unwrap_or(0), a[2].as_i64().unwrap_or(0)), ..Default::default() };
        let _ = unsafe {
            v.CallDevToolsProtocolMethod(w!("Page.getNavigationHistory"), w!("{}"), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, answer| {
                let h: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
                left.been.0 = h["entries"].as_array().into_iter().flatten().map(|e| e["url"].as_str().unwrap_or("").to_string()).collect();
                left.been.1 = h["currentIndex"].as_u64().unwrap_or(0) as usize;
                paused.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |done, ok| {
                    app().on_asleep(id, done.is_ok() && ok, left);
                    Ok(())
                })))
            })))
        };
    })
}

/// Takes a page that loads again back to where it was, as it grows, until it is whole or the user moves.
pub fn scroll(view: &View, (x, y): (i64, i64)) -> Result<()> {
    ask(view, &format!("(()=>{{let go=true;const stop=()=>go=false,on=['wheel','keydown','pointerdown','touchstart'],end=Date.now()+15000;for(const t of on)addEventListener(t,stop,{{capture:true,passive:true}});const step=()=>{{if(go&&document.body&&Math.abs(scrollY-{y})>1)scrollTo({{left:{x},top:{y},behavior:'instant'}});if(go&&Date.now()<end&&document.readyState!=='complete')setTimeout(step,60);else if(go&&end)setTimeout(()=>{{if(go&&Math.abs(scrollY-{y})>1)scrollTo({{left:{x},top:{y},behavior:'instant'}});for(const t of on)removeEventListener(t,stop,true)}},400)}};step()}})()"), |_| {})
}

/// Goes to `url` in the place of the page on screen, which leaves no step behind it.
pub fn replace(view: &View, url: &str) -> Result<()> {
    // No site may open a file of the computer by itself.
    if url.starts_with("file:") {
        return navigate(view, url);
    }
    ask(view, &format!("location.replace({})", serde_json::json!(url)), |_| {})
}

/// Asks the page whether it would warn before being left; `App::on_warns` hears the answer. The
/// engine closes a page without asking it, and its own way of asking has already left the page
/// when it is allowed to: closing many tabs could not be called off.
/// shortcut: a frame from another site is not asked; it would take following every frame made.
pub fn warns(id: u32, view: &View) -> Result<()> {
    let _ = unsafe { view.cast::<ICoreWebView2_3>()?.Resume() };
    ask(view, warns!(), move |yes| app().on_warns(id, yes == true))
}

pub fn mute(view: &View, on: bool) {
    if let Ok(v) = view.cast::<ICoreWebView2_8>() {
        let _ = unsafe { v.SetIsMuted(on) };
    }
}

pub fn downloads(view: &View) {
    if let Ok(v) = view.cast::<ICoreWebView2_9>() {
        let _ = unsafe { v.OpenDefaultDownloadDialog() };
    }
}

pub fn hard_reload(view: &View) {
    unsafe {
        let _ = view.CallDevToolsProtocolMethod(w!("Page.reload"), w!("{\"ignoreCache\":true}"), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))));
    }
}

/// Process number and what it is for.
pub fn processes(env: &Env) -> Vec<(u32, &'static str)> {
    let list = || -> Result<Vec<_>> {
        unsafe {
            let all = env.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
            let mut n = 0;
            all.Count(&mut n)?;
            (0..n).map(|i| {
                let p = all.GetValueAtIndex(i)?;
                let (mut pid, mut kind) = (0, COREWEBVIEW2_PROCESS_KIND_UTILITY);
                p.ProcessId(&mut pid)?;
                p.Kind(&mut kind)?;
                Ok((pid as u32, match kind {
                    COREWEBVIEW2_PROCESS_KIND_BROWSER => "Coordinamento",
                    COREWEBVIEW2_PROCESS_KIND_RENDERER => "Pagine",
                    COREWEBVIEW2_PROCESS_KIND_GPU => "Grafica",
                    _ => "Rete, audio e servizi",
                }))
            }).collect()
        }
    };
    list().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_says_what_to_do_and_a_stop_is_not_one() {
        for why in [COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED, COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN, COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED] {
            assert!(fault(why).to_lowercase().contains("controlla"), "{}", why.0);
        }
        assert!([COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED, COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED].iter().all(|w| fault(*w).is_empty()));
    }
}
