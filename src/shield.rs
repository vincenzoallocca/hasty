//! Ad and tracker blocking: the lists every good blocker reads, matched by the library Brave uses.
//! They are downloaded once a day, compiled in a thread, and kept compiled in the data folder.
//! With the blocker off nothing here is loaded, downloaded or asked.

use crate::offers::Net;
use adblock::{
    lists::ParseOptions,
    engine::RegexDiscardPolicy,
    request::Request,
    resources::{MimeType, PermissionMask, Resource, ResourceType},
    url_parser::{set_domain_resolver, ResolvesDomain},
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

/// Rules of Hasty's own, beside those of the lists.
const OWN: &str = "www.youtube.com##+js(hasty-youtube)\n";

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
pub fn check(lists: Option<&Lists>, url: &str, from: &str, kind: &str) -> Verdict {
    let Some(lists) = lists else {
        return if kind != "popup" && known(url) && !known(from) { Verdict::Refuse } else { Verdict::Pass };
    };
    let Ok(asked) = Request::new(url, from, kind, "get") else { return Verdict::Pass };
    // Its host is refused whole: only what spares it, or takes its place, is still to be looked for.
    // Such a rule says nothing of windows.
    let whole = kind != "popup" && lists.hosts.hold(&asked.hostname, asked.is_third_party);
    let said = lists.engine.check_network_request_subset(&asked, whole, false);
    if !said.should_block() {
        return Verdict::Pass;
    }
    // "data:<type>;base64,<body>"
    said.redirect.as_deref().and_then(|r| r.strip_prefix("data:")?.split_once(";base64,"))
        .and_then(|(kind, body)| Some(Verdict::Instead(kind.into(), BASE64_STANDARD.decode(body).ok()?)))
        .unwrap_or(Verdict::Refuse)
}

/// Of `assets/scriptlets.js`, what the scriptlets noted in `script` need: what they share, them, and
/// the last line that runs them.
fn wanted(script: &str) -> String {
    if script.is_empty() {
        return String::new();
    }
    let (shared, _) = SCRIPTLETS.split_once("//@ ").unwrap_or((SCRIPTLETS, ""));
    let (_, run) = SCRIPTLETS.rsplit_once("//@ run\n").unwrap_or(("", ""));
    let all: Vec<_> = parts(SCRIPTLETS).filter(|p| p.0 != "run").map(|(_, names, body)| (names[0], body)).collect();
    let mut take: Vec<bool> = all.iter().map(|(name, _)| script.contains(&format!("S.push(['{name}',"))).collect();
    // Some are another one with more freedom.
    for i in 0..all.len() {
        if take[i] {
            for (j, (name, _)) in all.iter().enumerate() {
                take[j] |= all[i].1.contains(&format!("T['{name}']("));
            }
        }
    }
    let mut out = shared.to_string();
    for ((_, body), _) in all.iter().zip(take).filter(|(_, take)| *take) {
        out.push_str(body);
        out.push('\n');
    }
    out + run
}

/// What the pages at one address are given before they begin.
pub struct Dress {
    pub host: String,
    pub script: String,
    /// Rules that this site is spared, and whether the ones for every site apply.
    spared: HashSet<String>,
    general: bool,
}

/// The name by which the script asks a page whether it is already there: no site can guess it.
static ONCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    use std::hash::{BuildHasher, Hasher};
    format!("h{:x}", std::collections::hash_map::RandomState::new().build_hasher().finish())
});

pub fn dress(lists: &Lists, url: &str) -> Dress {
    let host = crate::rules::host(url).to_string();
    let r = lists.engine.url_cosmetic_resources(url);
    // In order: two pages with the same rules must get the same script, or each frame would have it
    // taken away and given again.
    let sorted = |v: &HashSet<String>| { let mut v: Vec<_> = v.iter().cloned().collect(); v.sort_unstable(); v };
    let hidden = serde_json::to_string(&sorted(&r.hide_selectors)).unwrap_or_else(|_| "[]".into());
    // Each of these is an object already written as JSON.
    let steps = sorted(&r.procedural_actions).join(",");
    // One line for each scriptlet and for each time it is asked for, among others that only guard them.
    let mut notes: Vec<_> = r.injected_script.lines().filter(|l| l.starts_with("function hasty_") || l.starts_with("hasty_")).collect();
    notes.sort_unstable();
    let notes = notes.join("\n");
    let scriptlets = wanted(&notes);
    // An empty frame has no host of its own, and belongs to the page that made it.
    let once = ONCE.as_str();
    let script = format!("(()=>{{let h='';try{{h=new URL(/^https?:$/.test(location.protocol)?location.href:self.origin).hostname}}catch(_){{}}if(h!=={})return;{{const e=new Event('{once}',{{cancelable:true}});if(!document.dispatchEvent(e))return;document.addEventListener(e.type,e=>e.preventDefault())}}const S=[];{notes}\ntry{{{scriptlets}}}catch(_){{}}\nconst G={},C={},P=[{steps}];{HIDE}}})()",
        serde_json::json!(host), !r.generichide, hidden);
    Dress { host, script, spared: r.exceptions, general: !r.generichide }
}

/// The rules for every site that concern these names of `class` and `id`: there are too many to give them all.
pub fn hides(lists: &Lists, dress: &Dress, classes: &[String], ids: &[String]) -> Vec<String> {
    if dress.general { lists.engine.hidden_class_id_selectors(classes, ids, &dress.spared) } else { Vec::new() }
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

/// Two lines out of three only refuse a whole host. Kept as whole rules they take most of the memory;
/// here each is a number, the hash of its name.
#[derive(Default)]
struct Hosts {
    always: Vec<u64>,
    /// Only for the pages of other sites.
    third: Vec<u64>,
}

/// Where `it`, `ads.it`, `www.ads.it`, ... begin in a host, and their hashes: FNV-1a from its end.
fn hashes(host: &str) -> impl Iterator<Item = (usize, u64)> + '_ {
    let b = host.as_bytes();
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    (0..b.len()).rev().filter_map(move |i| {
        h = (h ^ u64::from(b[i])).wrapping_mul(0x100_0000_01b3);
        (i == 0 || b[i - 1] == b'.').then_some((i, h))
    })
}

impl Hosts {
    fn hold(&self, host: &str, third: bool) -> bool {
        hashes(host).any(|(_, h)| self.always.binary_search(&h).is_ok() || third && self.third.binary_search(&h).is_ok())
    }

    /// `||host^`, alone or only for other sites: the host, and which of the two.
    fn read(line: &str) -> Option<(&str, bool)> {
        let (host, options) = line.strip_prefix("||")?.split_once('^')?;
        let third = match options { "" => false, "$third-party" | "$3p" => true, _ => return None };
        let plain = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b));
        plain.then_some((host, third))
    }
}

/// Which part of a host somebody registered: `giornale.it` of `www.giornale.it`, `a.co.uk` of `b.a.co.uk`.
/// The library's own table for this weighs 700 KB, this one 40 (`assets/suffixes.mjs`).
struct Suffixes([Vec<u32>; 3]);

impl Suffixes {
    fn new() -> Suffixes {
        let mut numbers = include_bytes!("../assets/suffixes.bin").chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        Suffixes(std::array::from_fn(|_| { let n = numbers.next().unwrap_or(0) as usize; numbers.by_ref().take(n).collect() }))
    }
}

impl ResolvesDomain for Suffixes {
    fn get_host_domain(&self, host: &str) -> (usize, usize) {
        let whole = (0, host.len());
        if host.rsplit('.').next().is_none_or(|last| last.is_empty() || last.bytes().all(|b| b.is_ascii_digit())) {
            return whole;
        }
        // How many names from the end anybody can have a site under: at least one.
        let (mut open, mut starts) = (1, Vec::with_capacity(8));
        for (i, (at, h)) in hashes(host).enumerate() {
            starts.push(at);
            let h = (h >> 32) as u32 ^ h as u32;
            let [names, parents, not] = [0, 1, 2].map(|k: usize| self.0[k].binary_search(&h).is_ok());
            if not {
                open = i;
                break;
            }
            open = if parents { i + 2 } else if names { i + 1 } else { open };
        }
        starts.get(open).map_or(whole, |at| (*at, host.len()))
    }
}

/// Whether a line asks for something that is not done here: it would only take up room.
fn idle(line: &str, known: &HashSet<&str>) -> bool {
    if let Some((_, call)) = line.split_once("##+js(") {
        let name = call.split([',', ')']).next().unwrap_or("").trim();
        return !known.contains(name.strip_suffix(".js").unwrap_or(name));
    }
    !line.contains("##") && !line.contains("#@") && line.rsplit_once('$').is_some_and(|(_, options)| options.split(',').any(|o| {
        matches!(o.split('=').next(), Some("removeparam" | "csp" | "permissions" | "uritransform" | "urlskip"))
    }))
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
    let scriptlets = parts(SCRIPTLETS).filter(|p| p.0 != "run").map(|(kind, names, _)| {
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
            "mp3" => (MimeType::AudioMp3, BASE64_STANDARD.decode(body).unwrap_or_default()),
            "mp4" => (MimeType::VideoMp4, BASE64_STANDARD.decode(body).unwrap_or_default()),
            "css" => (MimeType::TextCss, vec![]),
            _ => (MimeType::TextPlain, vec![]),
        };
        make(names, kind, &body, PermissionMask::default())
    });
    scriptlets.chain(stubs).collect()
}

/// Before the library is asked anything: it has no table of its own.
fn suffixes() {
    let _ = set_domain_resolver(Box::new(Suffixes::new()));
}

/// All that the blocker knows.
pub struct Lists {
    engine: Engine,
    hosts: Hosts,
}

/// How a file begins, with the number of its shape: another one is not read, but downloaded again.
const MARK: &[u8; 8] = b"hasty-3\n";

fn build<'a>(lists: impl Iterator<Item = (&'a str, bool)>) -> Lists {
    let lists: Vec<(String, bool)> = lists.map(|(text, trusted)| (meant(text), trusted)).chain([(OWN.into(), false)]).collect();
    let known: HashSet<&str> = parts(SCRIPTLETS).flat_map(|p| p.1).collect();
    suffixes();
    // `$badfilter` takes another line away: the hosts it speaks of are left to the library.
    let taken: HashSet<&str> = lists.iter().flat_map(|l| l.0.lines()).filter(|l| l.contains("badfilter")).filter_map(|l| l.strip_prefix("||")?.split('^').next()).collect();
    let (mut set, mut hosts) = (FilterSet::new(false), Hosts::default());
    for (text, trusted) in &lists {
        let mut rest = String::with_capacity(text.len());
        for line in text.lines() {
            match Hosts::read(line).filter(|(host, _)| !taken.contains(host)) {
                Some((host, third)) => if third { &mut hosts.third } else { &mut hosts.always }.extend(hashes(host).last().map(|(_, h)| h)),
                None if idle(line, &known) => {}
                None => { rest.push_str(line); rest.push('\n'); }
            }
        }
        set.add_filter_list(rest, ParseOptions { permissions: if *trusted { TRUSTED } else { PermissionMask::default() }, ..Default::default() });
    }
    for all in [&mut hosts.always, &mut hosts.third] {
        all.sort_unstable();
        all.dedup();
        all.shrink_to_fit();
    }
    Lists { engine: ready(Engine::new_with_filter_set(set)), hosts }
}

fn ready(mut engine: Engine) -> Engine {
    engine.use_resources(resources());
    // Those of a page are wanted again by the next one of its site, or not at all.
    engine.set_regex_discard_policy(RegexDiscardPolicy { cleanup_interval: Duration::from_secs(20), discard_unused_time: Duration::from_secs(60) });
    engine
}

impl Lists {
    fn save(&self) -> Vec<u8> {
        let mut out = MARK.to_vec();
        for all in [&self.hosts.always, &self.hosts.third] {
            out.extend((all.len() as u64).to_le_bytes());
            out.extend(all.iter().flat_map(|h| h.to_le_bytes()));
        }
        out.extend(self.engine.serialize());
        out
    }

    fn read(file: &[u8]) -> Option<Lists> {
        let mut rest = file.strip_prefix(MARK)?;
        let mut numbers = || {
            let (n, after) = rest.split_first_chunk::<8>()?;
            let (all, after) = after.split_at_checked(usize::try_from(u64::from_le_bytes(*n)).ok()?.checked_mul(8)?)?;
            rest = after;
            Some(all.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or_default())).collect::<Vec<_>>())
        };
        let hosts = Hosts { always: numbers()?, third: numbers()? };
        suffixes();
        let mut engine = Engine::default();
        engine.deserialize(rest).ok()?;
        Some(Lists { engine: ready(engine), hosts })
    }
}

fn load(file: &Path) -> Option<Lists> {
    Lists::read(&fs::read(file).ok()?)
}

/// Where the thread leaves the lists for the window.
pub type Slot = Arc<Mutex<Option<Lists>>>;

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
            let _ = fs::create_dir_all(&dir).and_then(|()| crate::store::write_whole(&file, &e.save()));
        }
        give(e);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://giornale.it/notizia";

    fn lists() -> Lists {
        let trusted = "giornale.it##+js(trusted-set, a.b, json:1)\ngiornale.it##+js(aopr, adsShown)\ngiornale.it##+js(sconosciuto, x)\n||video.it/ima.js$script,redirect=google-ima.js\n||pop.it^$popup\n!#if env_firefox\n||solo-firefox.it^\n!#else\n||solo-chromium.it^\n!#endif";
        let plain = "||ads.it^\n||terzi.it^$third-party\n||ritirato.it^\n||ritirato.it^$badfilter\n@@||ads.it/buono.js$script\n##.pubblicita\n##div[data-ad]\ngiornale.it##.riquadro\ngiornale.it#@#.pubblicita\ngiornale.it##+js(trusted-set, c, json:2)\ngiornale.it##.post:has-text(Sponsorizzato)";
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
        fs::write(&file, lists().save()).unwrap();
        let e = load(&file).unwrap();
        fs::remove_file(&file).unwrap();
        let ask = |url, kind| check(Some(&e), url, PAGE, kind);
        assert_eq!(ask("https://x.ads.it/a.js", "script"), Verdict::Refuse);
        assert_eq!(ask("https://ads.it/buono.js", "script"), Verdict::Pass);
        assert_eq!(ask("https://giornale.it/a.js", "script"), Verdict::Pass);
        assert!(matches!(ask("https://video.it/ima.js", "script"), Verdict::Instead(kind, body) if kind == "application/javascript" && body.starts_with(b"(")));
        assert_eq!((ask("https://x.ads.it/", "popup"), ask("https://xads.it/a.js", "script"), ask("https://ads.it.evil.it/a.js", "script")), (Verdict::Pass, Verdict::Pass, Verdict::Pass));
        assert_eq!((ask("https://terzi.it/a.js", "script"), check(Some(&e), "https://terzi.it/a.js", "https://www.terzi.it/", "script")), (Verdict::Refuse, Verdict::Pass));
        assert_eq!(ask("https://ritirato.it/a.js", "script"), Verdict::Pass, "another list took the rule away");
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
        assert_eq!(d.script, dress(&e, PAGE).script, "the same page gets the same script, letter by letter");
        assert!(hides(&e, &d, &names, &[]).is_empty(), "the site is spared this rule");
        let other = dress(&e, "https://altro.it/");
        assert!(!other.script.contains(".riquadro") && !other.script.contains("//@"), "no scriptlets where none is asked for");
        assert_eq!(hides(&e, &other, &names, &[]), [".pubblicita"]);
    }

    #[test]
    fn a_host_is_cut_where_somebody_registered_it() {
        let all = Suffixes::new();
        for (host, want) in [("www.giornale.it", "giornale.it"), ("giornale.it", "giornale.it"), ("a.b.bbc.co.uk", "bbc.co.uk"), ("co.uk", "co.uk"), ("tizio.github.io", "tizio.github.io"), ("x.tizio.github.io", "tizio.github.io"),
            ("a.b.c.ck", "b.c.ck"), ("www.ck", "www.ck"), ("a.www.ck", "www.ck"), ("192.168.1.1", "192.168.1.1"), ("localhost", "localhost"), ("a.giornale.example", "giornale.example")] {
            let (from, to) = all.get_host_domain(host);
            assert_eq!(&host[from..to], want, "{host}");
        }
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
