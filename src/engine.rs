//! The only file that talks to the web engine (WebView2). The rest of the browser sees tabs
//! by number and the few functions here, so another engine means another version of this file.

use crate::app::app;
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
            let _ = self.0.SetHandled(true);
            let _ = self.1.Complete();
        }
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

pub fn start(data: &Path) -> Result<()> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        let scheme = CoreWebView2CustomSchemeRegistration::new("haste".into());
        scheme.set_treat_as_secure(true);
        scheme.set_has_authority_component(true);
        options.set_scheme_registrations(vec![Some(scheme.into())]);
        options.set_are_browser_extensions_enabled(true);
        let options: ICoreWebView2EnvironmentOptions = options.into();
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data),
            &options,
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|done, env| {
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
        view.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, _| {
            app().on_progress(id, 1);
            Ok(())
        })), &mut t)?;
        view.add_ContentLoading(&ContentLoadingEventHandler::create(Box::new(move |_, _| {
            app().on_progress(id, 2);
            Ok(())
        })), &mut t)?;
        view.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let ok = args.is_some_and(|a| flag(|b| a.IsSuccess(b)));
            app().on_loaded(id, ok);
            Ok(())
        })), &mut t)?;
        view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                if flag(|b| args.IsUserInitiated(b)) {
                    app().open_from_page(id, Opener(args.clone(), args.GetDeferral()?));
                } else {
                    // A window nobody clicked for.
                    args.SetHandled(true)?;
                }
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
                app().later(crate::app::Later::EngineGone);
            }
            Ok(())
        })), &mut t)?;
        view.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                // Only the browser's own pages may ask for anything.
                if text(|p| a.Source(p)).starts_with("haste://") {
                    app().on_message(id, &text(|p| a.TryGetWebMessageAsString(p)));
                }
            }
            Ok(())
        })), &mut t)?;
        view.AddWebResourceRequestedFilter(w!("haste://*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT)?;
        view.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let (Some(a), Some(env)) = (args, app().env()) {
                let url = text(|p| a.Request().and_then(|r| r.Uri(p)));
                let (html, policy) = app().own_page(&url);
                let body = SHCreateMemStream(Some(html.as_bytes()));
                let headers = format!("Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {policy}");
                a.SetResponse(&env.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), &HSTRING::from(headers))?)?;
            }
            Ok(())
        })), &mut t)?;
        ctl.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(a) = args else { return Ok(()) };
            let (mut kind, mut vk) = (COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP, 0);
            a.KeyEventKind(&mut kind)?;
            a.VirtualKey(&mut vk)?;
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                if let Some(cmd) = keys(vk) {
                    a.SetHandled(true)?;
                    // The engine waits for this handler: do the work after it.
                    app().later(crate::app::Later::Do(cmd));
                }
            }
            Ok(())
        })), &mut t)?;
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

/// The shortcut being pressed now, if it is one of ours.
pub fn keys(vk: u32) -> Option<crate::rules::Cmd> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    crate::rules::shortcut(vk, down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU))
}

/// The profile's own switches; they are kept by the engine and shared by its tabs.
pub fn apply(view: &View, s: &crate::store::Settings) -> Result<()> {
    unsafe {
        let p = view.cast::<ICoreWebView2_13>()?.Profile()?;
        p.SetPreferredColorScheme(COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO)?;
        p.cast::<ICoreWebView2Profile3>()?
            .SetPreferredTrackingPreventionLevel(COREWEBVIEW2_TRACKING_PREVENTION_LEVEL(s.tracking.clamp(0, 3)))?;
        p.cast::<ICoreWebView2Profile6>()?.SetIsPasswordAutosaveEnabled(s.passwords)
    }
}

/// Adds the shield to the profile, or turns it on or off when it is already there.
pub fn shield(view: &View, dir: &Path, on: bool) -> Result<()> {
    let dir = HSTRING::from(dir);
    unsafe {
        let p: ICoreWebView2Profile7 = view.cast::<ICoreWebView2_13>()?.Profile()?.cast()?;
        let profile = p.clone();
        p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |done, list| {
            done?;
            let Some(list) = list else { return Ok(()) };
            let mut n = 0;
            list.Count(&mut n)?;
            let enable = |x: &ICoreWebView2BrowserExtension, on: bool| {
                x.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))))
            };
            for i in 0..n {
                let x = list.GetValueAtIndex(i)?;
                if text(|p| x.Name(p)) == crate::shield::NAME {
                    return if flag(|b| x.IsEnabled(b)) == on { Ok(()) } else { enable(&x, on) };
                }
            }
            if on {
                profile.AddBrowserExtension(&dir, &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(|done, _| {
                    if let Err(e) = done {
                        app().notice(&format!("Il blocco pubblicità non è partito: {}", e.message()));
                    }
                    Ok(())
                })))?;
            }
            Ok(())
        })))
    }
}

pub fn clear_data(view: &View) -> Result<()> {
    unsafe {
        view.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?.ClearBrowsingDataAll(
            &ClearBrowsingDataCompletedHandler::create(Box::new(|done| {
                app().notice(if done.is_ok() { "Cookie, cache e dati dei siti cancellati." } else { "Non sono riuscito a cancellare i dati dei siti." });
                Ok(())
            })),
        )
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

/// Looks for typed text first, then pauses the page. `App::on_asleep` hears how it went.
pub fn sleep(id: u32, view: &View) -> Result<()> {
    let paused = view.cast::<ICoreWebView2_3>()?;
    let look = w!("(()=>{try{for(const e of document.querySelectorAll('input,textarea,select,[contenteditable]')){if(e.isContentEditable){if(e.textContent.trim())return 1}else if(e.type==='hidden')continue;else if(e.type==='checkbox'||e.type==='radio'){if(e.checked!==e.defaultChecked)return 1}else if(e.tagName==='SELECT'){for(const o of e.options)if(o.selected!==o.defaultSelected&&e.selectedIndex>0)return 1}else if(e.value!==e.defaultValue)return 1}for(const f of document.querySelectorAll('iframe'))if(f.offsetWidth>300&&f.offsetHeight>100)return 2;return 0}catch(_){return 1}})()");
    unsafe {
        view.ExecuteScript(look, &ExecuteScriptCompletedHandler::create(Box::new(move |done, answer| {
            // Text inside another site's frame cannot be seen, so a large frame counts as typed text.
            let typed = done.is_err() || answer != "0";
            paused.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |done, ok| {
                app().on_asleep(id, done.is_ok() && ok, typed);
                Ok(())
            })))
        })))
    }
}

pub fn mute(view: &View) -> bool {
    let Ok(v) = view.cast::<ICoreWebView2_8>() else { return false };
    let muted = !flag(|b| unsafe { v.IsMuted(b) });
    unsafe { v.SetIsMuted(muted).is_ok() && muted }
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
