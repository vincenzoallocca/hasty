//! Everything kept on disk, one small file each, in the profile's folder.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub search: String,
    /// Minutes before a background tab sleeps; 0 turns it off.
    pub sleep_after: u64,
    /// 0 balanced, 1 saves memory, 2 keeps pages ready: see `rules::rest`.
    pub mode: i32,
    pub restore: bool,
    pub block_ads: bool,
    /// The engine's own tracking prevention: 0 off, 1 basic, 2 balanced, 3 strict.
    pub tracking: i32,
    /// Offer to keep the passwords typed in the sites.
    pub save_passwords: bool,
    /// The page that brings passwords from other browsers has had its chance.
    pub import_seen: bool,
    pub history: bool,
    /// The words typed in the bar go to the search engine, which offers how to complete them.
    pub suggest: bool,
    /// Addresses lose what they carry only to follow who opens them: see `rules::clean`.
    pub clean: bool,
    /// 0 follows Windows, 1 light, 2 dark: the engine's own numbers.
    pub look: i32,
    /// Sites whose pages keep their ads, subdomains included.
    pub allow: Vec<String>,
    /// The first start's page may still come up.
    pub welcome: bool,
    /// The desktop's, as last seen: the first window has its colours at once.
    pub tone: crate::tone::Tone,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search: SEARCH[0].1.into(),
            sleep_after: 5,
            mode: 0,
            restore: true,
            block_ads: true,
            tracking: 2,
            save_passwords: true,
            import_seen: false,
            history: true,
            suggest: true,
            clean: true,
            look: 0,
            allow: Vec::new(),
            welcome: true,
            tone: Default::default(),
        }
    }
}

pub const SEARCH: [(&str, &str); 4] = [
    ("Google", "https://www.google.com/search?q={q}"),
    ("DuckDuckGo", "https://duckduckgo.com/?q={q}"),
    ("Bing", "https://www.bing.com/search?q={q}"),
    ("Ecosia", "https://www.ecosia.org/search?q={q}"),
];

/// Where each of `SEARCH` answers with what it offers, all in the same form.
pub const SUGGEST: [&str; 4] = [
    "https://www.google.com/complete/search?client=firefox&ie=utf-8&oe=utf-8&q={q}",
    "https://duckduckgo.com/ac/?type=list&q={q}",
    "https://www.bing.com/osjson.aspx?query={q}",
    "https://ac.ecosia.org/autocomplete?type=list&q={q}",
];

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Page {
    pub url: String,
    #[serde(default)]
    pub title: String,
    /// Seconds since 1970; 0 when unknown.
    #[serde(default)]
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<Page>,
    pub active: usize,
    /// Left, top, right, bottom, then 1 when maximised.
    pub window: Option<[i32; 5]>,
}

#[derive(Clone)]
pub struct Store {
    pub dir: PathBuf,
}

const HISTORY_MAX: usize = 5000;

/// The history is also read in a thread, which may shorten it: a visit written meanwhile would be lost.
static HISTORY: Mutex<()> = Mutex::new(());

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The data folder. Until it was called Hasty the browser kept it under another name: it is
/// moved whole, and used where it is while an older copy of the program holds it.
pub fn home(local: &Path) -> PathBuf {
    let (new, old) = (local.join("Hasty"), local.join("HASTE Browser"));
    if !new.exists() && old.exists() && fs::rename(&old, &new).is_err() && !new.exists() {
        return old;
    }
    new
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn load<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        self.read(name).unwrap_or_default()
    }

    /// Fails when the file is there but cannot be read now: whoever writes it back must stop.
    pub fn read<T: DeserializeOwned + Default>(&self, name: &str) -> io::Result<T> {
        let path = self.dir.join(name);
        let Some(text) = bytes(&path)? else { return Ok(T::default()) };
        Ok(serde_json::from_slice(&text).unwrap_or_else(|_| {
            // Keep a file that makes no sense: the next save would replace it.
            let _ = fs::rename(&path, path.with_extension("bad"));
            T::default()
        }))
    }

    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> io::Result<()> {
        let (path, text) = (self.dir.join(name), serde_json::to_vec_pretty(value)?);
        // Moving the window or going back to a tab asks for it often: the same words need no wait for the disk.
        if fs::read(&path).is_ok_and(|old| old == text) {
            return Ok(());
        }
        write_whole(&path, &text)
    }

    pub fn add_visit(&self, page: &Page) -> io::Result<()> {
        let mut line = serde_json::to_vec(page)?;
        line.push(b'\n');
        let _one = HISTORY.lock();
        // One write per line, so two windows never mix theirs.
        fs::OpenOptions::new().create(true).append(true).open(self.dir.join("history.jsonl"))?.write_all(&line)
    }

    /// Newest first, each address once.
    pub fn history(&self) -> Vec<Page> {
        self.read_history().unwrap_or_default()
    }

    /// The latest pages, for who needs only a few: the whole history takes tens of milliseconds.
    pub fn recent(&self) -> Vec<Page> {
        const END: u64 = 64 * 1024;
        let end = || {
            let mut f = fs::File::open(self.dir.join("history.jsonl"))?;
            let cut = f.metadata()?.len().saturating_sub(END);
            f.seek(SeekFrom::Start(cut))?;
            let mut text = Vec::new();
            f.read_to_end(&mut text)?;
            // The first line is only the end of one, and says nothing.
            io::Result::Ok((distinct(&text.split(|b| *b == b'\n').collect::<Vec<_>>()), cut > 0))
        };
        let (list, more) = end().unwrap_or_default();
        if more && list.len() < 24 { self.history() } else { list }
    }

    pub fn has_history(&self) -> bool {
        fs::metadata(self.dir.join("history.jsonl")).is_ok_and(|m| m.len() > 0)
    }

    pub fn read_history(&self) -> io::Result<Vec<Page>> {
        let _one = HISTORY.lock();
        let text = bytes(&self.dir.join("history.jsonl"))?.unwrap_or_default();
        let lines: Vec<&[u8]> = text.split(|b| *b == b'\n').filter(|l| !l.is_empty()).collect();
        let list = distinct(&lines);
        if lines.len() > HISTORY_MAX * 2 {
            let _ = self.write_history(&list);
        }
        Ok(list)
    }

    pub fn write_history(&self, newest_first: &[Page]) -> io::Result<()> {
        let mut out = Vec::new();
        for p in newest_first.iter().rev() {
            serde_json::to_writer(&mut out, p)?;
            out.push(b'\n');
        }
        write_whole(&self.dir.join("history.jsonl"), &out)
    }
}

/// Newest first, each address once.
fn distinct(lines: &[&[u8]]) -> Vec<Page> {
    let mut seen = std::collections::HashSet::new();
    lines.iter().rev().filter_map(|l| serde_json::from_slice::<Page>(l).ok()).filter(|p| seen.insert(p.url.clone())).take(HISTORY_MAX).collect()
}

fn bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// A crash or a full disk leaves the old file in place, never half of the new one.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let done = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

/// The bookmark file every browser reads and writes.
pub fn bookmarks_to_html(list: &[Page]) -> String {
    let mut s = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    for p in list {
        s += &format!("    <DT><A HREF=\"{}\" ADD_DATE=\"{}\">{}</A>\n", escape(&p.url), p.at, escape(&p.title));
    }
    s + "</DL><p>\n"
}

pub fn bookmarks_from_html(html: &str) -> Vec<Page> {
    let mut out = Vec::new();
    // Same length as `html`: only ASCII letters change, so offsets match.
    let low = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = low[at..].find("<a ") {
        let start = at + i;
        let Some(end) = low[start..].find('>').map(|e| start + e) else { break };
        let Some(close) = low[end..].find("</a>").map(|e| end + e) else { break };
        at = close;
        let tag = &html[start..end];
        if let Some(url) = attribute(tag, "href") {
            if url.starts_with("http://") || url.starts_with("https://") {
                let at = attribute(tag, "add_date").and_then(|d| d.parse().ok()).unwrap_or(0);
                out.push(Page { url, title: unescape(html[end + 1..close].trim()), at });
            }
        }
    }
    out
}

/// The bookmarks of the browsers found on this computer, by name. Their bookmark files are the
/// only ones opened, and only to be read; one that is missing, held or damaged counts as absent.
pub fn other_browsers(local: &Path) -> Vec<(&'static str, Vec<Page>)> {
    let read = |(name, folder)| {
        let mut profiles: Vec<PathBuf> = fs::read_dir(local.join(folder)).ok()?.flatten().map(|d| d.path())
            .filter(|p| p.file_name().is_some_and(|n| n == "Default" || n.to_string_lossy().starts_with("Profile "))).collect();
        profiles.sort();
        let mut list = Vec::new();
        // The second file holds what Chrome keeps in the Google account.
        for path in profiles.iter().flat_map(|p| [p.join("Bookmarks"), p.join("AccountBookmarks")]) {
            let json: serde_json::Value = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            json["roots"].as_object().into_iter().flat_map(|r| r.values()).for_each(|r| gather(r, &mut list));
        }
        let mut seen = std::collections::HashSet::new();
        list.retain(|p| seen.insert(p.url.clone()));
        (!list.is_empty()).then_some((name, list))
    };
    [("Chrome", "Google/Chrome/User Data"), ("Edge", "Microsoft/Edge/User Data")].into_iter().filter_map(read).collect()
}

/// The web pages in one folder of a Chromium bookmark file, and in the folders inside it.
/// The JSON reader stops at 128 levels, so this does too.
fn gather(node: &serde_json::Value, out: &mut Vec<Page>) {
    let url = node["url"].as_str().unwrap_or("");
    if url.starts_with("http://") || url.starts_with("https://") {
        // Microseconds since 1601.
        let at = node["date_added"].as_str().and_then(|d| d.parse::<u64>().ok()).map_or(0, |d| (d / 1_000_000).saturating_sub(11_644_473_600));
        out.push(Page { url: url.into(), title: node["name"].as_str().unwrap_or("").into(), at });
    }
    node["children"].as_array().into_iter().flatten().for_each(|c| gather(c, out));
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let i = low.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[i..].find('"')?;
    Some(unescape(&tag[i..i + len]))
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("hasty-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::open(dir).unwrap()
    }
    fn page(url: &str) -> Page {
        Page { url: url.into(), title: "t".into(), at: 1 }
    }

    #[test]
    fn the_data_follows_the_new_name() {
        let s = temp("home");
        assert_eq!(home(&s.dir), s.dir.join("Hasty"), "nothing to move");
        let old = s.dir.join("HASTE Browser");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("a"), "1").unwrap();
        assert_eq!(home(&s.dir), s.dir.join("Hasty"));
        assert!(!old.exists() && s.dir.join("Hasty/a").exists());
        fs::create_dir(&old).unwrap();
        home(&s.dir);
        assert!(old.exists() && s.dir.join("Hasty/a").exists(), "what is there is never replaced");
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_set_aside_not_overwritten() {
        let s = temp("bad");
        fs::write(s.dir.join("settings.json"), "{ half").unwrap();
        assert_eq!(s.load::<Settings>("settings.json"), Settings::default());
        assert_eq!(fs::read_to_string(s.dir.join("settings.bad")).unwrap(), "{ half");
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn the_latest_pages_are_those_of_the_whole_history() {
        let s = temp("recent");
        assert!(s.recent().is_empty() && !s.has_history());
        for i in 0..3000 {
            s.add_visit(&page(&format!("https://a/{}", i % 2900))).unwrap();
        }
        let (some, all) = (s.recent(), s.history());
        assert!(s.has_history() && some.len() > 24 && some.len() < all.len() && some[..] == all[..some.len()]);
        // One page opened again and again leaves few others at the end.
        for _ in 0..3000 {
            s.add_visit(&page("https://b/")).unwrap();
        }
        assert_eq!(s.recent().len(), 2901);
        s.write_history(&[]).unwrap();
        assert!(!s.has_history());
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn a_file_in_use_is_not_an_empty_one() {
        let s = temp("busy");
        // A folder in its place cannot be read as a file, like a file another program holds.
        fs::create_dir(s.dir.join("preferiti.json")).unwrap();
        fs::create_dir(s.dir.join("history.jsonl")).unwrap();
        assert!(s.read::<Vec<Page>>("preferiti.json").is_err() && s.read_history().is_err());
        assert!(s.read::<Vec<Page>>("missing.json").unwrap().is_empty());
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn old_settings_get_defaults_for_new_keys() {
        let s = temp("old");
        fs::write(s.dir.join("settings.json"), r#"{"sleep_after": 9}"#).unwrap();
        let got: Settings = s.load("settings.json");
        assert_eq!((got.sleep_after, got.block_ads, got.tone), (9, true, Default::default()));
        let new = Settings { tone: crate::tone::Tone { hue: 212, vivid: 70 }, ..got };
        s.save("settings.json", &new).unwrap();
        assert_eq!(s.load::<Settings>("settings.json"), new);
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn history_is_newest_first_once_each_and_survives_a_torn_line() {
        let s = temp("history");
        for u in ["https://a", "https://b", "https://a"] {
            s.add_visit(&page(u)).unwrap();
        }
        fs::OpenOptions::new().append(true).open(s.dir.join("history.jsonl")).unwrap().write_all(b"{\"url\":\"ht").unwrap();
        let urls: Vec<_> = s.history().into_iter().map(|p| p.url).collect();
        assert_eq!(urls, ["https://a", "https://b"]);
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn history_is_trimmed() {
        let s = temp("trim");
        let many: Vec<_> = (0..HISTORY_MAX * 2 + 1).map(|i| page(&format!("https://a/{i}"))).collect();
        s.write_history(&many).unwrap();
        assert_eq!(s.history().len(), HISTORY_MAX);
        let left = fs::read_to_string(s.dir.join("history.jsonl")).unwrap().lines().count();
        assert_eq!(left, HISTORY_MAX);
        assert_eq!(s.history()[0].url, "https://a/0", "order survives the rewrite");
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn other_browsers_are_read_and_nothing_else() {
        let s = temp("others");
        let put = |path: &str, text: &str| {
            let path = s.dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        assert!(other_browsers(&s.dir).is_empty(), "no browser, no offer");
        let chrome = "Google/Chrome/User Data";
        put(&format!("{chrome}/Default/Bookmarks"), r#"{"roots":{"bookmark_bar":{"type":"folder","name":"Barra","children":[
            {"type":"url","name":"<img src=x onerror=alert(1)>","url":"https://a.it/","date_added":"13411267200000000"},
            {"type":"folder","name":"Dentro","children":[{"type":"url","name":"b","url":"http://b.it/"},{"type":"url","name":"copia","url":"https://a.it/"}]},
            {"type":"url","name":"no","url":"javascript:alert(1)"},{"type":"url","name":"no","url":"file:///C:/x"},{"type":"url","name":"no","url":"chrome://settings/"},
            {"type":"url","name":7,"url":["https://no.it/"]},null,3]},"other":{"children":"none"},"synced":null},"version":1}"#);
        put(&format!("{chrome}/Profile 2/AccountBookmarks"), r#"{"roots":{"other":{"children":[{"url":"https://c.it/","name":"c","date_added":"x"}]}}}"#);
        put(&format!("{chrome}/System Profile/Bookmarks"), r#"{"roots":{"other":{"children":[{"url":"https://no.it/"}]}}}"#);
        put("Microsoft/Edge/User Data/Default/Bookmarks", "{\"roots\":{\"bookmark_bar\":{\"chil");
        // Held by another program: a folder in its place cannot be read either.
        fs::create_dir_all(s.dir.join("Microsoft/Edge/User Data/Profile 1/Bookmarks")).unwrap();
        let found = other_browsers(&s.dir);
        assert_eq!(found.len(), 1, "Edge has nothing that can be read");
        assert_eq!(found[0].0, "Chrome");
        let got: Vec<_> = found[0].1.iter().map(|p| (p.url.as_str(), p.at)).collect();
        assert_eq!(got, [("https://a.it/", 1_766_793_600), ("http://b.it/", 0), ("https://c.it/", 0)]);
        put("Microsoft/Edge/User Data/Default/Bookmarks", &format!("{}1{}", "{\"roots\":".repeat(5000), "}".repeat(5000)));
        assert_eq!(other_browsers(&s.dir).len(), 1, "a file made to exhaust the stack is only a damaged one");
        fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn bookmarks_round_trip_and_refuse_scripts() {
        let list = vec![Page { url: "https://a.it/?x=1&y=\"2\"".into(), title: "Città <b> & 'co'".into(), at: 7 }];
        assert_eq!(bookmarks_from_html(&bookmarks_to_html(&list)), list);
        assert!(bookmarks_from_html("<A HREF=\"javascript:alert(1)\">x</A>").is_empty());
        assert!(bookmarks_from_html("<a href=\"https://a").is_empty());
    }
}
