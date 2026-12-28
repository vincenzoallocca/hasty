//! Ad and tracker blocking: the lists every good blocker reads, matched by the library Brave uses.
//! They are downloaded once a day, compiled in a thread, and kept compiled in the data folder.
//! With the blocker off nothing here is loaded, downloaded or asked.

use crate::offers::Net;
use adblock::{
    lists::ParseOptions,
    request::Request,
    resources::{MimeType, PermissionMask, Resource, ResourceType},
    Engine, FilterSet,
};
use base64::{engine::Engine as _, prelude::BASE64_STANDARD};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN},
    UI::WindowsAndMessaging::PostMessageW,
};

/// The lists, and whether their authors may use the scriptlets that change what a site answers.
const LISTS: [(&str, bool); 8] = [
    ("https://easylist.to/easylist/easylist.txt", false),
    ("https://easylist.to/easylist/easyprivacy.txt", false),
    ("https://easylist-downloads.adblockplus.org/easylistitaly.txt", false),
    ("https://ublockorigin.github.io/uAssets/filters/filters.min.txt", true),
    ("https://ublockorigin.github.io/uAssets/filters/privacy.min.txt", true),
    ("https://ublockorigin.github.io/uAssets/filters/quick-fixes.min.txt", true),
    ("https://ublockorigin.github.io/uAssets/filters/unbreak.min.txt", true),
    ("https://ublockorigin.github.io/uAssets/filters/badware.min.txt", true),
];
const DAY: Duration = Duration::from_secs(24 * 3600);
const TRUSTED: PermissionMask = PermissionMask::from_bits(1);

/// What the page runs: written here, so that a list only ever chooses among these and gives them words.
const SCRIPTLETS: &str = include_str!("../assets/scriptlets.js");
const HIDE: &str = include_str!("../assets/hide.js");
/// What is answered in the place of a refused script or picture when a site would break without it.
const STUBS: &str = include_str!("../assets/stubs.js");

/// Refused until the lists are here: the largest networks.
const HOSTS: &[&str] = &[
    // Ads
    "2mdn.net", "adform.net", "adnxs.com", "adroll.com", "ads-twitter.com", "adsafeprotected.com",
    "adsrvr.org", "adsymptotic.com", "adtechus.com", "adthrive.com", "advertising.com",
    "amazon-adsystem.com", "bidswitch.net", "bidr.io", "casalemedia.com", "contextweb.com",
    "criteo.com", "criteo.net", "doubleclick.net", "doubleverify.com", "emxdgt.com", "exoclick.com",
    "gumgum.com", "googleadservices.com", "googlesyndication.com", "indexww.com", "lijit.com",
    "media.net", "mgid.com", "moatads.com", "onetag-sys.com", "openx.net", "outbrain.com",
    "popads.net", "propellerads.com", "pubmatic.com", "quantserve.com", "revcontent.com",
    "rubiconproject.com", "serving-sys.com", "sharethrough.com", "smaato.net", "smartadserver.com",
    "sonobi.com", "spotxchange.com", "stackadapt.com", "taboola.com", "teads.tv", "tribalfusion.com",
    "triplelift.com", "turn.com", "yieldmo.com", "zedo.com", "33across.com", "3lift.com",
    "adcolony.com", "applovin.com", "seedtag.com", "clickio.com", "4dex.io", "a-mo.net", "adhese.com",
    // Trackers
    "agkn.com", "bluekai.com", "bounceexchange.com", "branch.io", "chartbeat.com", "chartbeat.net",
    "clarity.ms", "comscore.com", "crazyegg.com", "crwdcntrl.net", "demdex.net", "everesttech.net",
    "exelator.com", "eyeota.net", "fullstory.com", "google-analytics.com", "heapanalytics.com",
    "hotjar.com", "id5-sync.com", "imrworldwide.com", "krxd.net", "liadm.com", "mathtag.com",
    "mixpanel.com", "mouseflow.com", "mxpnl.com", "ml314.com", "nr-data.net", "omtrdc.net",
    "permutive.com", "quantcount.com", "rlcdn.com", "scorecardresearch.com", "segment.io",
    "sitescout.com", "tapad.com", "tremorhub.com", "zemanta.com", "zeotap.com", "webtrekk.net",
];

fn known(url: &str) -> bool {
    let host = crate::rules::host(url);
    HOSTS.iter().any(|h| host.strip_suffix(h).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
}

#[derive(PartialEq, Debug)]
pub enum Verdict {
    Pass,
    Refuse,
    /// Its type and its body, given instead.
    Instead(String, Vec<u8>),
}

/// Whether `url`, asked for by the page `from` as a `kind` of thing, is let through.
pub fn check(lists: Option<&Engine>, url: &str, from: &str, kind: &str) -> Verdict {
    let Some(lists) = lists else {
        return if kind != "popup" && known(url) && !known(from) { Verdict::Refuse } else { Verdict::Pass };
    };
    let Ok(asked) = Request::new(url, from, kind, "get") else { return Verdict::Pass };
    let said = lists.check_network_request(&asked);
    if !said.should_block() {
        return Verdict::Pass;
    }
    // "data:<type>;base64,<body>"
    said.redirect.as_deref().and_then(|r| r.strip_prefix("data:")?.split_once(";base64,"))
        .and_then(|(kind, body)| Some(Verdict::Instead(kind.into(), BASE64_STANDARD.decode(body).ok()?)))
        .unwrap_or(Verdict::Refuse)
}

/// What the pages at one address are given before they begin.
pub struct Dress {
    pub host: String,
    pub script: String,
    /// Rules that this site is spared, and whether the ones for every site apply.
    spared: HashSet<String>,
    general: bool,
}

pub fn dress(lists: &Engine, url: &str) -> Dress {
    let host = crate::rules::host(url).to_string();
    let r = lists.url_cosmetic_resources(url);
    let json = |v: &HashSet<String>| serde_json::to_string(v).unwrap_or_else(|_| "[]".into());
    // Each of these is an object already written as JSON.
    let steps = r.procedural_actions.iter().map(String::as_str).collect::<Vec<_>>().join(",");
    let scriptlets = if r.injected_script.is_empty() { "" } else { SCRIPTLETS };
    // An empty frame has no host of its own, and belongs to the page that made it.
    let script = format!("(()=>{{let h='';try{{h=new URL(/^https?:$/.test(location.protocol)?location.href:self.origin).hostname}}catch(_){{}}if(h!=={})return;const S=[];{}\n{scriptlets}\nconst G={},C={},P=[{steps}];{HIDE}}})()",
        serde_json::json!(host), r.injected_script, !r.generichide, json(&r.hide_selectors));
    Dress { host, script, spared: r.exceptions, general: !r.generichide }
}

/// The rules for every site that concern these names of `class` and `id`: there are too many to give them all.
pub fn hides(lists: &Engine, dress: &Dress, classes: &[String], ids: &[String]) -> Vec<String> {
    if dress.general { lists.hidden_class_id_selectors(classes, ids, &dress.spared) } else { Vec::new() }
}

/// The parts of a list meant for this browser: some lines stand between `!#if` and `!#endif`.
fn meant(text: &str) -> String {
    let one = |word: &str| {
        let (no, name) = word.trim().strip_prefix('!').map_or((false, word.trim()), |n| (true, n));
        matches!(name, "env_chromium" | "ext_ublock" | "true") != no
    };
    let holds = |what: &str| what.split("||").any(|all| all.split("&&").all(one));
    let (mut out, mut inside) = (String::with_capacity(text.len()), Vec::<bool>::new());
    for line in text.lines() {
        if let Some(what) = line.strip_prefix("!#if ") {
            inside.push(holds(what));
        } else if line.starts_with("!#else") {
            if let Some(last) = inside.last_mut() {
                *last = !*last;
            }
        } else if line.starts_with("!#endif") {
            inside.pop();
        } else if inside.iter().all(|on| *on) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Each `//@ kind name other-names` line of the file, with what follows it.
fn parts(file: &str) -> impl Iterator<Item = (&str, Vec<&str>, &str)> {
    file.split("//@ ").skip(1).filter_map(|p| {
        let (head, body) = p.split_once('\n')?;
        let mut words = head.split_whitespace();
        Some((words.next()?, words.collect(), body.trim()))
    })
}

fn resources() -> Vec<Resource> {
    let make = |names: Vec<String>, kind, body: &[u8], permission| {
        let mut names = names.into_iter();
        Resource { name: names.next().unwrap_or_default(), aliases: names.collect(), kind: ResourceType::Mime(kind), content: BASE64_STANDARD.encode(body), dependencies: vec![], permission }
    };
    // A rule only notes which scriptlet it wants: `assets/scriptlets.js` then runs what was noted.
    let scriptlets = parts(SCRIPTLETS).map(|(kind, names, _)| {
        let call = format!("function hasty_{}(...a){{S.push(['{}',a])}}", names[0].replace(['-', '.'], "_"), names[0]);
        make(names.iter().map(|n| format!("{n}.js")).collect(), MimeType::ApplicationJavascript, call.as_bytes(), if kind == "trusted" { TRUSTED } else { PermissionMask::default() })
    });
    let stubs = parts(STUBS).map(|(kind, names, body)| {
        let names = names.into_iter().map(String::from).collect();
        let (kind, body) = match kind {
            "js" => (MimeType::ApplicationJavascript, body.as_bytes().to_vec()),
            "gif" => (MimeType::ImageGif, BASE64_STANDARD.decode(body).unwrap_or_default()),
            "html" => (MimeType::TextHtml, body.as_bytes().to_vec()),
            "json" => (MimeType::ApplicationJson, body.as_bytes().to_vec()),
            "xml" => (MimeType::TextXml, body.as_bytes().to_vec()),
            "css" => (MimeType::TextCss, vec![]),
            _ => (MimeType::TextPlain, vec![]),
        };
        make(names, kind, &body, PermissionMask::default())
    });
    scriptlets.chain(stubs).collect()
}

fn build<'a>(lists: impl Iterator<Item = (&'a str, bool)>) -> Engine {
    let mut set = FilterSet::new(false);
    for (text, trusted) in lists {
        set.add_filter_list(meant(text), ParseOptions { permissions: if trusted { TRUSTED } else { PermissionMask::default() }, ..Default::default() });
    }
    let mut e = Engine::new_with_filter_set(set);
    e.use_resources(resources());
    e
}

fn load(file: &Path) -> Option<Engine> {
    let mut e = Engine::default();
    e.deserialize(&fs::read(file).ok()?).ok()?;
    e.use_resources(resources());
    Some(e)
}

pub use adblock::Engine as Lists;

/// Where the thread leaves the lists for the window.
pub type Slot = Arc<Mutex<Option<Engine>>>;

/// Brings the lists to `slot` and posts `message`: those kept, unless the window looked for them
/// `last` ago and they are the same, and then new ones if a day has gone by. Without Internet the
/// old ones go on, and it is tried again.
pub fn start(dir: PathBuf, last: Option<Duration>, hwnd: HWND, message: u32, slot: Slot) {
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        let give = |e| {
            *slot.lock().unwrap() = Some(e);
            let _ = unsafe { PostMessageW(Some(HWND(to as _)), message, WPARAM(0), LPARAM(0)) };
        };
        let file = dir.join("blocco.dat");
        let age = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        // Another window may have brought newer ones since.
        let same = last.is_some_and(|last| age.is_none_or(|age| age >= last));
        let kept = same || load(&file).map(give).is_some();
        if kept && age.is_some_and(|age| age < DAY) {
            return;
        }
        if kept {
            // Somebody is reading a page meanwhile. The first time instead they are waited for.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        }
        let Some(net) = Net::open() else { return };
        let texts: Vec<Option<String>> = LISTS.iter().map(|(url, _)| {
            let text = String::from_utf8(net.get(url, 16 << 20, 20_000)?).ok()?;
            // Not a page that says the list is somewhere else.
            text.starts_with(['!', '[']).then_some(text)
        }).collect();
        let whole = texts.iter().all(Option::is_some);
        if !whole && (kept || texts.iter().all(Option::is_none)) {
            return;
        }
        let e = build(texts.iter().zip(LISTS).filter_map(|(t, (_, trusted))| Some((t.as_deref()?, trusted))));
        if whole {
            let _ = fs::create_dir_all(&dir).and_then(|()| crate::store::write_whole(&file, &e.serialize()));
        }
        give(e);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://giornale.it/notizia";

    fn lists() -> Engine {
        let trusted = "giornale.it##+js(trusted-set, a.b, json:1)\ngiornale.it##+js(aopr, adsShown)\ngiornale.it##+js(sconosciuto, x)\n||video.it/ima.js$script,redirect=google-ima.js\n||pop.it^$popup\n!#if env_firefox\n||solo-firefox.it^\n!#else\n||solo-chromium.it^\n!#endif";
        let plain = "||ads.it^\n@@||ads.it/buono.js$script\n##.pubblicita\n##div[data-ad]\ngiornale.it##.riquadro\ngiornale.it#@#.pubblicita\ngiornale.it##+js(trusted-set, c, json:2)\ngiornale.it##.post:has-text(Sponsorizzato)";
        build([(plain, false), (trusted, true)].into_iter())
    }

    #[test]
    fn the_short_list_works_until_the_others_come() {
        let refuses = |url, from| check(None, url, from, "script") == Verdict::Refuse;
        assert!(refuses("https://a.b.doubleclick.net:443/x", PAGE) && !refuses("https://notdoubleclick.net/", PAGE));
        assert!(!refuses("https://giornale.it/?u=https://a.doubleclick.net/", PAGE) && !refuses("https://doubleclick.net.giornale.it/", PAGE));
        assert!(!refuses("https://doubleclick.net/x", "https://www.doubleclick.net/"), "its own site still works");
    }

    #[test]
    fn rules_refuse_spare_and_replace() {
        // Kept on disk and read again, as it is every day.
        let file = std::env::temp_dir().join(format!("hasty-blocco-{}.dat", std::process::id()));
        fs::write(&file, lists().serialize()).unwrap();
        let e = load(&file).unwrap();
        fs::remove_file(&file).unwrap();
        let ask = |url, kind| check(Some(&e), url, PAGE, kind);
        assert_eq!(ask("https://x.ads.it/a.js", "script"), Verdict::Refuse);
        assert_eq!(ask("https://ads.it/buono.js", "script"), Verdict::Pass);
        assert_eq!(ask("https://giornale.it/a.js", "script"), Verdict::Pass);
        assert!(matches!(ask("https://video.it/ima.js", "script"), Verdict::Instead(kind, body) if kind == "application/javascript" && body.starts_with(b"(")));
        assert_eq!((ask("https://pop.it/", "popup"), ask("https://pop.it/", "image")), (Verdict::Refuse, Verdict::Pass));
        assert_eq!((ask("https://solo-firefox.it/", "image"), ask("https://solo-chromium.it/", "image")), (Verdict::Pass, Verdict::Refuse));
        fs::write(&file, b"rovinato").unwrap();
        assert!(load(&file).is_none());
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_page_gets_its_own_rules_and_only_known_scriptlets() {
        let (e, names) = (lists(), ["pubblicita".to_string()]);
        let d = dress(&e, PAGE);
        assert!(d.host == "giornale.it" && d.script.contains(".riquadro") && d.script.contains("div[data-ad]") && d.script.contains("Sponsorizzato"));
        assert!(d.script.contains(r#"("adsShown")"#) && d.script.contains(r#"("a.b", "json:1")"#));
        assert!(!d.script.contains("json:2"), "a list that is not trusted used a trusted scriptlet");
        assert!(!d.script.contains("sconosciuto"));
        assert!(hides(&e, &d, &names, &[]).is_empty(), "the site is spared this rule");
        let other = dress(&e, "https://altro.it/");
        assert!(!other.script.contains(".riquadro") && !other.script.contains("//@"), "no scriptlets where none is asked for");
        assert_eq!(hides(&e, &other, &names, &[]), [".pubblicita"]);
    }

    #[test]
    fn each_name_is_there_once() {
        let mut seen = HashSet::new();
        for r in resources() {
            assert!(!r.content.is_empty() || matches!(r.kind, ResourceType::Mime(MimeType::TextPlain | MimeType::TextCss)), "{} is empty", r.name);
            for n in std::iter::once(r.name).chain(r.aliases) {
                assert!(!n.is_empty() && seen.insert(n.clone()), "{n} is there twice");
            }
        }
    }
}
