//! Decisions with no Windows in them: what the address bar means, which key does what,
//! and when a tab in the background gives its memory back.

use crate::store::{SEARCH, SUGGEST};
use std::net::IpAddr;

/// Turns what was typed into an address, or into a search. `template` holds `{q}`.
pub fn resolve(input: &str, template: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    for scheme in ["http://", "https://", "hasty://", "file://", "about:", "view-source:", "mailto:"] {
        if lower.starts_with(scheme) && s.len() > scheme.len() {
            return Some(s.replace(' ', "%20"));
        }
    }
    if s.as_bytes()[0].is_ascii_alphabetic() && matches!(s.get(1..3), Some(":\\" | ":/")) {
        return Some(format!("file:///{}", encode(&s.replace('\\', "/"), b":/")));
    }
    if !s.contains(char::is_whitespace) {
        let authority = s.split(['/', '?', '#']).next().unwrap_or("");
        let host = host_of_authority(authority);
        // A name and password in front of the host is how fake addresses are made: search it.
        if !authority.contains('@') {
            if host == "localhost" || host.ends_with(".localhost") || host.parse::<IpAddr>().is_ok() {
                return Some(format!("http://{s}"));
            }
            let suffix = host.rsplit('.').next().unwrap_or("");
            let named = host.contains('.')
                && !host.contains("..")
                && !host.starts_with('.')
                && suffix.chars().count() > 1
                && !suffix.chars().all(|c| c.is_ascii_digit())
                && host.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
            if named {
                return Some(format!("https://{s}"));
            }
        }
    }
    Some(template.replace("{q}", &encode(s, b"")))
}

/// The same for an address another program hands over: a web page or a file of this computer,
/// never the browser's own pages.
pub fn from_outside(input: &str, template: &str) -> Option<String> {
    resolve(input, template).filter(|url| {
        let low = url.to_ascii_lowercase();
        low.starts_with("http://") || low.starts_with("https://") || low.starts_with("file:///") && low.get(9..11) == Some(":/")
    })
}

fn host_of_authority(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => host,
        Some(_) => "",
        None => authority,
    }
}

/// The host of a full address, without name, password or port.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    host_of_authority(authority.rsplit('@').next().unwrap_or(""))
}

pub fn encode(s: &str, keep: &[u8]) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || keep.contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The sites written in a list, however they were copied: `https://www.a.it/x, b.it` gives `a.it` and `b.it`.
pub fn sites(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.to_lowercase().split([',', ';', ' ', '\n']).filter(|w| !w.is_empty()) {
        let full = if word.contains("://") { word.to_string() } else { format!("https://{word}") };
        let site = host(&full).trim_start_matches("www.").to_string();
        if site.contains('.') && !site.starts_with('.') && !site.ends_with('.') && !out.contains(&site) {
            out.push(site);
        }
    }
    out
}

/// Whether the page at `url` belongs to one of `sites`, or to a subdomain of one.
pub fn among(url: &str, sites: &[String]) -> bool {
    let host = host(url);
    sites.iter().any(|s| host.strip_suffix(s.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
}

/// What an address carries only to follow who opens it: names of whole parameters, besides `utm_…`.
pub const TRACKERS: &[&str] = &[
    "fbclid", "gclid", "gclsrc", "dclid", "gbraid", "wbraid", "msclkid", "yclid", "ttclid", "twclid", "li_fat_id", "igsh", "igshid",
    "mc_cid", "mc_eid", "_hsenc", "_hsmi", "mkt_tok", "vero_id", "oly_anon_id", "oly_enc_id", "wickedid",
];

/// The address without them; what stays is the same letter by letter. `assets/press.js` does the same in the pages.
pub fn clean(url: &str) -> String {
    let (rest, mark) = url.find('#').map_or((url, ""), |i| url.split_at(i));
    let Some((page, query)) = rest.split_once('?') else { return url.into() };
    let site = host(url);
    let shares = ["youtube.com", "youtu.be", "spotify.com"].iter().any(|s| site.strip_suffix(s).is_some_and(|r| r.is_empty() || r.ends_with('.')));
    let name = |p: &str| p.split('=').next().unwrap_or("").to_ascii_lowercase();
    // A signed address stops working if anything is taken away.
    if query.split('&').any(|p| { let n = name(p); n.ends_with("signature") || n == "sig" || n == "hmac" }) {
        return url.into();
    }
    let kept: Vec<&str> = query.split('&').filter(|p| { let n = name(p); !(n.starts_with("utm_") || TRACKERS.contains(&n.as_str()) || shares && n == "si") }).collect();
    if kept.len() == query.split('&').count() {
        return url.into();
    }
    format!("{page}{}{}{mark}", if kept.is_empty() { "" } else { "?" }, kept.join("&"))
}

/// Whether two addresses are the same page, wherever in it they lead.
pub fn same_page(a: &str, b: &str) -> bool {
    let bare = |u: &str| u.split('#').next().unwrap_or("").trim_end_matches('/').to_string();
    bare(a) == bare(b)
}

/// What is said of a page its site no longer has.
pub const LOST: &str = "Questa pagina non c'è più.";

/// Where a copy of it may be; nothing for what only this computer or its network can open.
pub fn archived(url: &str) -> Option<String> {
    let site = host(url);
    let web = url.starts_with("http://") || url.starts_with("https://");
    let near = !site.contains('.') || site.parse::<IpAddr>().is_ok() || ["localhost", "local", "lan", "home", "internal", "arpa"].contains(&site.rsplit('.').next().unwrap_or(""));
    (web && !near && !among(url, &["archive.org".into()])).then(|| format!("https://web.archive.org/web/2/{}", url.split('#').next().unwrap_or("")))
}

/// What the address bar shows while it is not being edited.
pub fn pretty(url: &str) -> &str {
    let s = url.strip_prefix("https://").unwrap_or(url);
    match s.strip_suffix('/') {
        Some(bare) if !bare.trim_start_matches("http://").contains('/') => bare,
        _ => s,
    }
}

/// Known addresses that hold every word typed, in the address or the title; those whose
/// address begins with the text come first. `known` is (address as shown, title, whether it is the
/// words of a past search).
pub fn suggest(known: &[(String, String, bool)], typed: &str) -> Vec<String> {
    let typed = typed.trim().to_lowercase();
    let words: Vec<&str> = typed.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, &String)> = known
        .iter()
        .filter_map(|(url, title, _)| {
            let (u, t) = (url.to_lowercase(), title.to_lowercase());
            let first = u.strip_prefix("www.").unwrap_or(&u).starts_with(&typed);
            words.iter().all(|w| u.contains(w) || t.contains(w)).then_some((!first, url))
        })
        .collect();
    // Stable: bookmarks, then the newest, stay in that order.
    found.sort_by_key(|f| f.0);
    let mut out: Vec<String> = Vec::new();
    for (_, url) in found {
        // The same words may be both a site and a past search.
        if out.len() < 8 && !out.contains(url) {
            out.push(url.clone());
        }
    }
    out
}

/// The known site whose name begins with `typed`: what is missing of the name, and the site as it
/// was visited. The one with most pages seen wins, then the first. A past search is never a site,
/// even when it looks like one (`package.json`).
pub fn finish<'a>(known: &'a [(String, String, bool)], typed: &str) -> Option<(&'a str, &'a str)> {
    if typed.len() < 2 || typed.contains(['/', ':']) || typed.contains(char::is_whitespace) {
        return None;
    }
    let mut found: Vec<(&str, &str, usize)> = Vec::new();
    for (address, _, _) in known.iter().filter(|k| !k.2) {
        let site = address.split(['/', '?', '#']).next().unwrap_or("");
        let name = if typed.starts_with("www.") { site } else { site.strip_prefix("www.").unwrap_or(site) };
        if name.len() <= typed.len() || !name.get(..typed.len()).is_some_and(|n| n.eq_ignore_ascii_case(typed)) {
            continue;
        }
        if let Some(f) = found.iter_mut().find(|f| f.0 == name) {
            f.2 += 1;
        } else if resolve(site, "").is_some_and(|u| u.strip_prefix("https://") == Some(site)) {
            // Only a site that its bare name leads to: not `http://`, not an address of numbers.
            found.push((name, site, 1));
        }
    }
    // Of equals `max_by_key` takes the last.
    found.iter().rev().max_by_key(|f| f.2).map(|f| (&f.0[typed.len()..], f.1))
}

/// Where to ask how `typed` may go on, when it is a search. An address is its site's business only.
pub fn ask(typed: &str, template: &str) -> Option<String> {
    let t = typed.trim();
    if !(2..=100).contains(&t.chars().count()) || t.contains(['@', '\\']) || t.contains("://") {
        return None;
    }
    let words = encode(t, b"");
    if resolve(t, template)? != template.replace("{q}", &words) {
        return None;
    }
    SEARCH.iter().zip(SUGGEST).find(|(e, _)| e.1 == template).map(|(_, s)| s.replace("{q}", &words))
}

/// What an engine answers, `["words", ["offer", …], …]`, without what could not be typed.
pub fn offered(answer: &[u8]) -> Vec<String> {
    let all: serde_json::Value = serde_json::from_slice(answer).unwrap_or_default();
    let list = all.get(1).and_then(|l| l.as_array()).into_iter().flatten().filter_map(|o| o.as_str());
    list.filter(|o| !o.trim().is_empty() && o.chars().count() <= 100 && !o.contains(char::is_control)).map(String::from).collect()
}

/// The list under the bar: what this computer knows first, then the engine's offers. Those for
/// earlier words stay while they still fit, so the list does not come and go at every letter.
pub fn blend(mut mine: Vec<String>, typed: &str, (asked, offers): &(String, Vec<String>)) -> Vec<String> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return mine;
    }
    let mut more: Vec<&String> = offers.iter().filter(|o| asked.to_lowercase() == typed || o.to_lowercase().starts_with(&typed)).collect();
    more.retain(|o| o.to_lowercase() != typed);
    if !more.is_empty() {
        mine.truncate(4);
    }
    for o in more {
        if mine.len() < 8 && !mine.iter().any(|m| m.to_lowercase() == o.to_lowercase()) {
            mine.push(o.clone());
        }
    }
    mine
}

/// The words that were searched, when `url` is a page of results.
pub fn searched(url: &str) -> Option<String> {
    let query = SEARCH.iter().find_map(|e| url.strip_prefix(&e.1[..=e.1.find('?')?]))?;
    let words = query.split('#').next()?.split('&').find_map(|p| p.strip_prefix("q="))?;
    let (raw, mut out, mut i) = (words.as_bytes(), Vec::new(), 0);
    while i < raw.len() {
        let code = raw.get(i + 1..i + 3).filter(|_| raw[i] == b'%').and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(code.unwrap_or(if raw[i] == b'+' { b' ' } else { raw[i] }));
        i += if code.is_some() { 3 } else { 1 };
    }
    let out = String::from_utf8(out).ok()?;
    let out = out.trim();
    (!out.is_empty() && out.chars().count() <= 100 && !out.contains(char::is_control)).then(|| out.to_string())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    NewTab, CloseTab, ReopenTab, NextTab, PrevTab, GoTab(usize), LastTab,
    NewWindow, PrivateWindow, Address, Back, Forward, Reload, HardReload, Stop,
    Star, History, Bookmarks, Downloads, Settings, Memory, FullScreen, DevTools,
    SleepOthers, Mute, Quit, Print, Find, TabList, Menu, Help, Passwords, Shield,
    /// 1 larger, -1 smaller, 0 as the site made it.
    Zoom(i8),
    /// The films of the page: 1 faster, -1 slower.
    Speed(i8),
    /// Gives back the right click and copying to a page that takes them away.
    Unlock,
    /// From the page to the tabs, to the bar, and round again; true goes the other way.
    Area(bool),
}

/// Keyboard shortcuts, the same ones every Windows browser uses.
pub fn shortcut(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<Cmd> {
    use Cmd::*;
    let c = char::from_u32(vk).unwrap_or(' ');
    Some(match (ctrl, shift, alt) {
        // AltGr arrives as Ctrl+Alt and types characters: never a shortcut.
        (true, _, true) => return None,
        (true, false, _) => match c {
            'T' => NewTab, 'W' => CloseTab, 'N' => NewWindow, 'L' | 'E' | 'K' => Address,
            'R' => Reload, 'D' => Star, 'H' => History, 'J' => Downloads,
            '1'..='8' => GoTab(vk as usize - '1' as usize), '9' => LastTab,
            '\t' | '\x22' => NextTab, '\x21' => PrevTab, '\x73' => CloseTab, '\x74' => HardReload,
            '\u{bc}' => Settings, 'F' => Find,
            '\u{bb}' | '\x6b' => Zoom(1), '\u{bd}' | '\x6d' => Zoom(-1), '0' | '\x60' => Zoom(0),
            _ => return None,
        },
        (true, true, _) => match c {
            'T' => ReopenTab, 'N' => PrivateWindow, 'O' => Bookmarks, '\t' => PrevTab,
            'R' => HardReload, 'M' => Mute, 'Q' => Quit, 'W' => Quit, 'I' => DevTools, 'A' => TabList, 'B' => Shield,
            '\u{bb}' => Zoom(1), '\u{be}' => Speed(1), '\u{bc}' => Speed(-1),
            _ => return None,
        },
        (false, false, true) => match c {
            '\x25' => Back, '\x27' => Forward, 'D' => Address, _ => return None,
        },
        (false, true, false) if c == '\x1b' => Memory,
        (false, true, false) if c == '\x75' => Area(true),
        (false, false, false) => match c {
            '\x70' => Help, '\x74' => Reload, '\x75' => Area(false), '\x79' => Menu, '\x7a' => FullScreen, '\x7b' => DevTools,
            '\u{a6}' => Back, '\u{a7}' => Forward,
            _ => return None,
        },
        _ => return None,
    })
}

/// The zoom after `now`, in the steps every browser uses (percent).
pub fn zoom(now: i32, step: i8) -> i32 {
    const STEPS: [i32; 15] = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 300, 500];
    match step {
        0 => 100,
        1.. => STEPS.into_iter().find(|s| *s > now).unwrap_or(500),
        _ => STEPS.into_iter().rev().find(|s| *s < now).unwrap_or(25),
    }
}

/// How much memory the computer has left.
#[derive(Clone, Copy, PartialEq, PartialOrd, Default, Debug)]
pub enum Room { Critical, Low, #[default] Ample }

/// `free` in hundredths of the whole. Getting out of a level takes more than getting into it: the
/// memory a tab gives back would otherwise be enough to stop, and the next page to start again.
pub fn room(free: u64, was: Room) -> Room {
    let within = |level, less, more| free < if was <= level { more } else { less };
    if within(Room::Critical, 10, 15) { Room::Critical } else if within(Room::Low, 20, 25) { Room::Low } else { Room::Ample }
}

/// `Settings::mode`, besides 0: balanced.
pub const SAVER: i32 = 1;
pub const FAST: i32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rest {
    Keep,
    Sleep,
    Unload,
    /// Unloaded only because memory is short: the longest unseen first, and no more than needed.
    Give,
}

/// What a background tab should do. Unloading loses the page, so it only follows a sleep
/// the engine accepted, and never touches a tab with typed text or sound. Sleeping saves work
/// but little memory (measured: 2%); unloading is what gives memory back. The saver unloads when
/// the balanced mode only suspends; the fast one unloads only when memory is about to end.
pub fn rest(idle_min: u64, asleep: bool, audio: bool, typed: bool, room: Room, sleep_after: u64, mode: i32) -> Rest {
    if audio || sleep_after == 0 {
        return Rest::Keep;
    }
    let (sleep, unload, give) = match mode {
        SAVER => ((sleep_after / 2).max(1), sleep_after.max(2), 1),
        FAST => (sleep_after * 3, u64::MAX, if room == Room::Critical { sleep_after } else { u64::MAX }),
        _ => (sleep_after, sleep_after.max(5) * 3, sleep_after),
    };
    if !asleep {
        return if idle_min >= sleep || room == Room::Critical && idle_min >= 1 { Rest::Sleep } else { Rest::Keep };
    }
    if typed {
        Rest::Keep
    } else if idle_min >= unload {
        Rest::Unload
    } else if room < Room::Ample && idle_min >= give {
        Rest::Give
    } else {
        Rest::Keep
    }
}

/// Where a tab has been, for the part its engine has forgotten: an unloaded page comes back
/// with no journey behind it. The nearest address is the last of each list.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Trail { pub past: Vec<String>, pub next: Vec<String> }

impl Trail {
    /// The whole journey, with the engine's own part of it: `all` its addresses, `at` the one on screen.
    pub fn with(&self, all: &[String], at: usize) -> Trail {
        let real = |u: &&String| !u.is_empty() && *u != "about:blank";
        let past = self.past.iter().chain(all.iter().take(at).filter(real)).cloned().collect::<Vec<_>>();
        let next = all.iter().skip(at + 1).rev().filter(real).chain(&self.next).cloned().collect::<Vec<_>>();
        let last = |v: Vec<String>| v[v.len().saturating_sub(50)..].to_vec();
        Trail { past: last(past), next: last(next) }
    }

    /// One step, from the page `here`: where to, and the trail once there.
    pub fn step(&self, back: bool, here: &str) -> Option<(String, Trail)> {
        let mut t = self.clone();
        let (from, to) = if back { (&mut t.past, &mut t.next) } else { (&mut t.next, &mut t.past) };
        let url = from.pop()?;
        to.push(here.into());
        Some((url, t))
    }
}

/// Whether something that has just fallen is started again: three times in a minute, then no more.
pub fn again(falls: &mut Vec<u64>, now: u64) -> bool {
    falls.retain(|t| now.saturating_sub(*t) < 60);
    falls.push(now);
    falls.len() <= 3
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "https://s.example/?q={q}";

    #[test]
    fn clean_addresses() {
        for (dirty, want) in [
            ("https://a.it/x?utm_source=n&id=3&fbclid=Z#p", "https://a.it/x?id=3#p"),
            ("https://a.it/x?UTM_Medium=n", "https://a.it/x"),
            ("https://a.it/?q=caff%C3%A8+utm_source&b=&c", "https://a.it/?q=caff%C3%A8+utm_source&b=&c"),
            ("https://a.it/x?my_gclid=1&utmost=2", "https://a.it/x?my_gclid=1&utmost=2"),
            ("https://a.it/x#?utm_source=n", "https://a.it/x#?utm_source=n"),
            ("https://youtu.be/abc?si=xyz&t=12", "https://youtu.be/abc?t=12"),
            ("https://notyoutu.be/abc?si=xyz", "https://notyoutu.be/abc?si=xyz"),
            ("https://b.it/f?utm_source=n&X-Amz-Signature=9", "https://b.it/f?utm_source=n&X-Amz-Signature=9"),
            ("https://a.it/perché?gclid=1&è=1", "https://a.it/perché?è=1"),
        ] {
            assert_eq!(clean(dirty), want);
        }
    }

    #[test]
    fn pages_already_open_and_pages_gone() {
        assert!(same_page("https://a.it/", "https://a.it") && same_page("https://a.it/x#uno", "https://a.it/x#due"));
        assert!(!same_page("https://a.it/x", "https://a.it/x?p=2") && !same_page("https://a.it/x", "https://a.it/X"));
        assert_eq!(archived("https://a.it/x?p=2#z").as_deref(), Some("https://web.archive.org/web/2/https://a.it/x?p=2"));
        for near in ["http://127.0.0.1/x", "http://[::1]/x", "http://localhost/x", "http://nas/x", "http://nas.local/x", "https://web.archive.org/web/2/x", "file:///C:/x", "hasty://aiuto/", ""] {
            assert_eq!(archived(near), None, "{near}");
        }
    }

    #[test]
    fn addresses_and_searches() {
        let r = |s: &str| resolve(s, S).unwrap();
        assert_eq!(r("haste.it"), "https://haste.it");
        assert_eq!(r(" haste.it/a b "), "https://s.example/?q=haste.it%2Fa%20b");
        assert_eq!(r("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(r("192.168.1.1"), "http://192.168.1.1");
        assert_eq!(r("[::1]:80"), "http://[::1]:80");
        assert_eq!(r("perché"), "https://s.example/?q=perch%C3%A9");
        assert_eq!(r("3.14"), "https://s.example/?q=3.14");
        assert_eq!(r("città.it"), "https://città.it");
        assert_eq!(r("C:\\a b\\c.pdf"), "file:///C:/a%20b/c.pdf");
        assert_eq!(r("HTTP://X.it"), "HTTP://X.it");
        assert!(resolve("  ", S).is_none());
    }

    #[test]
    fn nothing_typed_runs_as_script_or_hides_its_host() {
        for s in ["javascript:alert(1)", "data:text/html,x", "bank.it@evil.com", "vbscript:x"] {
            assert!(resolve(s, S).unwrap().starts_with("https://s.example/?q="), "{s}");
        }
        assert_eq!(host("https://bank.it@evil.com:8/x"), "evil.com");
        assert_eq!(host("https://a.it?x=://b"), "a.it");
    }

    #[test]
    fn another_program_opens_only_pages_and_files() {
        let r = |s: &str| from_outside(s, S);
        assert_eq!(r("https://a.it/x y").unwrap(), "https://a.it/x%20y");
        assert_eq!(r("C:\\a b.html").unwrap(), "file:///C:/a%20b.html");
        assert!(r("javascript:alert(1)").unwrap().starts_with("https://s.example/?q="));
        for s in ["hasty://impostazioni/", "HASTY://memoria/", "about:blank", "view-source:https://a.it", "mailto:a@b.it", "file://server/x", "file:////server/x", "file:///é", ""] {
            assert_eq!(r(s), None, "{s}");
        }
    }

    #[test]
    fn non_ascii_input_never_splits_a_character() {
        for s in ["é", "éé", "aé", "日本語", "a日", "🦀.rs"] {
            assert!(resolve(s, S).is_some());
        }
    }

    #[test]
    fn keys() {
        assert_eq!(shortcut('T' as u32, true, false, false), Some(Cmd::NewTab));
        assert_eq!(shortcut('T' as u32, true, true, false), Some(Cmd::ReopenTab));
        assert_eq!(shortcut('E' as u32, true, false, true), None, "AltGr+E types €");
        assert_eq!(shortcut('3' as u32, true, false, false), Some(Cmd::GoTab(2)));
        assert_eq!(shortcut('A' as u32, false, false, false), None);
        assert_eq!(shortcut(0x74, false, false, false), Some(Cmd::Reload));
        assert_eq!([false, true].map(|shift| shortcut(0x75, false, shift, false)), [false, true].map(|back| Some(Cmd::Area(back))));
    }

    #[test]
    fn zoom_steps() {
        assert_eq!((zoom(100, 1), zoom(100, -1), zoom(130, 1), zoom(130, -1)), (110, 90, 150, 125));
        assert_eq!((zoom(500, 1), zoom(25, -1), zoom(300, 0)), (500, 25, 100));
        assert_eq!(shortcut(0xbb, true, false, false), Some(Cmd::Zoom(1)));
        assert_eq!(shortcut('0' as u32, true, false, false), Some(Cmd::Zoom(0)));
    }

    #[test]
    fn background_tabs() {
        use Room::*;
        assert_eq!(rest(4, false, false, false, Ample, 5, 0), Rest::Keep);
        assert_eq!(rest(5, false, false, false, Ample, 5, 0), Rest::Sleep);
        assert_eq!(rest(1, false, false, false, Critical, 5, 0), Rest::Sleep);
        assert_eq!(rest(14, true, false, false, Ample, 5, 0), Rest::Keep);
        assert_eq!(rest(15, true, false, false, Ample, 5, 0), Rest::Unload);
        assert_eq!(rest(5, true, false, false, Low, 5, 0), Rest::Give);
        // The saver: suspended at half the wait, gone at the whole.
        assert_eq!([1, 2].map(|m| rest(m, false, false, false, Ample, 5, SAVER)), [Rest::Keep, Rest::Sleep]);
        assert_eq!([4, 5].map(|m| rest(m, true, false, false, Ample, 5, SAVER)), [Rest::Keep, Rest::Unload]);
        assert_eq!([14, 15].map(|m| rest(m, false, false, false, Ample, 5, FAST)), [Rest::Keep, Rest::Sleep]);
        assert_eq!([Ample, Low, Critical].map(|r| rest(999, true, false, false, r, 5, FAST)), [Rest::Keep, Rest::Keep, Rest::Give]);
        for mode in 0..3 {
            assert_eq!(rest(999, true, false, true, Critical, 5, mode), Rest::Keep, "typed text is never lost");
            assert_eq!(rest(999, false, true, false, Critical, 5, mode), Rest::Keep, "music goes on");
            assert_eq!(rest(999, false, false, false, Critical, 0, mode), Rest::Keep, "turned off");
        }
    }

    #[test]
    fn memory_going_up_and_down_a_little_changes_nothing() {
        use Room::*;
        let mut was = Ample;
        let seen: Vec<Room> = [22, 19, 21, 24, 19, 25, 24, 9, 12, 14, 15, 24, 25].map(|free| { was = room(free, was); was }).into();
        assert_eq!(seen, [Ample, Low, Low, Low, Low, Ample, Ample, Critical, Critical, Critical, Low, Low, Ample]);
    }

    #[test]
    fn trail_of_an_unloaded_tab() {
        let v = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let t = Trail::default().with(&v("about:blank a b c d e"), 3);
        assert_eq!(t, Trail { past: v("a b"), next: v("e d") }, "on c");
        let (url, t) = t.step(true, "c").unwrap();
        assert_eq!((url.as_str(), &t), ("b", &Trail { past: v("a"), next: v("e d c") }));
        let (url, t) = t.step(false, "b").unwrap();
        assert_eq!((url.as_str(), &t), ("c", &Trail { past: v("a b"), next: v("e d") }));
        assert_eq!(t.with(&v("c x"), 1), Trail { past: v("a b c"), next: v("e d") }, "unloaded twice");
        assert_eq!(Trail::default().step(true, "a"), None);
        assert_eq!(Trail::default().with(&vec!["u".to_string(); 90], 89).past.len(), 50);
    }

    #[test]
    fn falls() {
        let mut f = Vec::new();
        assert_eq!([100, 101, 102, 103, 150].map(|t| again(&mut f, t)), [true, true, true, false, false]);
        assert!(again(&mut f, 211), "a minute of quiet, and it is tried again");
    }

    #[test]
    fn suggestions() {
        let known: Vec<_> = [("it.wikipedia.org/wiki/Napoli", "Napoli"), ("www.wikihow.it", "Guide"), ("haste.it", "HASTE Collective")].map(|(a, b)| (a.to_string(), b.to_string(), false)).into();
        assert_eq!(suggest(&known, "wiki"), ["www.wikihow.it", "it.wikipedia.org/wiki/Napoli"]);
        assert_eq!(suggest(&known, "collective"), ["haste.it"]);
        assert_eq!(suggest(&known, "NAPOLI wiki"), ["it.wikipedia.org/wiki/Napoli"]);
        assert!(suggest(&known, " ").is_empty() && suggest(&known, "zzz").is_empty());
    }

    #[test]
    fn only_searches_are_sent_to_the_engine() {
        let google = SEARCH[0].1;
        assert_eq!(ask(" perché il ", google).unwrap(), "https://www.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&q=perch%C3%A9%20il");
        for (_, template) in SEARCH {
            assert!(ask("meteo", template).unwrap().ends_with("q=meteo") || template.contains("bing"));
        }
        for kept in ["m", " ", "haste.it", "https://a.it/x y", "localhost:3000", "192.168.1.1", "C:\\a b", "C:/a", "io@a.it", "x://y z", "hasty://aiuto/", &"a".repeat(101)] {
            assert_eq!(ask(kept, google), None, "{kept}");
        }
        assert_eq!(ask("meteo", S), None, "an engine nobody knows");
    }

    #[test]
    fn offers_join_what_is_known() {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(offered(r#"["me",["meteo","perché"," ","a\u0000b",3],[],{"x":1}]"#.as_bytes()), ["meteo", "perché"]);
        assert!([&b""[..], b"<html>", b"{}", b"[1]", b"[1,2]", b"[\"\xff\"]"].iter().all(|b| offered(b).is_empty()));
        let got = ("me".to_string(), list(&["Meteo", "me", "mela", "amen"]));
        assert_eq!(blend(list(&["meteo.it"]), "me", &got), ["meteo.it", "Meteo", "mela", "amen"]);
        assert_eq!(blend(vec![], "MET", &got), ["Meteo"], "still good one letter later");
        assert_eq!(blend(list(&["meteo"]), "met", &got), ["meteo"], "never twice");
        assert!(blend(vec![], " ", &got).is_empty() && blend(vec![], "x", &got).is_empty());
        let many: Vec<_> = (0..8).map(|n| format!("m{n}")).collect();
        assert_eq!(blend(many.clone(), "x", &got), many);
        assert_eq!(blend(many, "me", &got), ["m0", "m1", "m2", "m3", "Meteo", "mela", "amen"]);
    }

    #[test]
    fn a_known_site_is_finished() {
        let known: Vec<_> = ["yoga.it", "www.youtube.com/a", "www.youtube.com/b", "youth", "http://yotta.it", "127.0.0.1", "localhost:3000", "città.it"].map(|u| (u.to_string(), String::new(), false)).into();
        assert_eq!(finish(&known, "yo"), Some(("utube.com", "www.youtube.com")), "the one seen most");
        assert_eq!(finish(&known, "YOG"), Some(("a.it", "yoga.it")));
        assert_eq!(finish(&known, "www.y"), Some(("outube.com", "www.youtube.com")));
        assert_eq!(finish(&known, "cit"), Some(("tà.it", "città.it")));
        for none in ["", "y", "ww", "yout ", "youtube.com", "youth", "yot", "ht", "12", "lo", "youtube.com/", "citt\u{e8}", "zz"] {
            assert_eq!(finish(&known, none), None, "{none}");
        }
    }

    #[test]
    fn a_past_search_is_offered_but_never_finished() {
        let search = |w: &str| (w.to_string(), String::new(), true);
        let mut known = vec![search("package.json"), search("amazon.it")];
        assert_eq!((finish(&known, "pa"), finish(&known, "am")), (None, None));
        assert_eq!(suggest(&known, "pa"), ["package.json"]);
        known.push(("amazon.it".into(), "Amazon".into(), false));
        assert_eq!(finish(&known, "am"), Some(("azon.it", "amazon.it")), "visited too");
        assert_eq!(suggest(&known, "am"), ["amazon.it"], "offered once");
    }

    #[test]
    fn past_searches() {
        for (_, template) in SEARCH {
            assert_eq!(searched(&resolve("perché 100% + è", template).unwrap()).unwrap(), "perché 100% + è");
        }
        assert_eq!(searched("https://www.google.com/search?sca=1&q=meteo+napoli&x=2#a").unwrap(), "meteo napoli");
        assert_eq!(searched("https://www.google.com/search?q=100%&x").unwrap(), "100%");
        for none in ["https://www.google.com/search?q=", "https://www.google.com/search?q=%ff", "https://www.google.com/search?q=a%0ab", "https://a.it/?q=x", "https://www.google.com/"] {
            assert_eq!(searched(none), None, "{none}");
        }
    }

    #[test]
    fn allowed_sites() {
        let list = sites("https://www.Giornale.it/a?b, meteo.it;meteo.it  parola https://x:y@z.it:8/ .it a.");
        assert_eq!(list, ["giornale.it", "meteo.it", "z.it"]);
        assert!(among("https://giornale.it/x", &list) && among("http://video.meteo.it/", &list));
        assert!(!among("https://nongiornale.it/", &list) && !among("https://giornale.it.evil.com/", &list) && !among("https://evil.com/?https://meteo.it/", &list));
        assert!(!among("https://giornale.it/", &[]) && sites(" , ").is_empty());
    }

    #[test]
    fn shown_address() {
        assert_eq!(pretty("https://haste.it/"), "haste.it");
        assert_eq!(pretty("https://haste.it/a/"), "haste.it/a/");
        assert_eq!(pretty("http://haste.it/"), "http://haste.it");
    }
}
