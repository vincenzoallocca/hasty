//! The passwords: one file that only this Windows account can open (DPAPI). It is read when a page
//! asks for a login or the list is opened, and let go at once: nothing stays in memory in between.
//! No password is ever put in a notice, a log or an error.

use crate::store::{now, write_whole, Store};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io};
use windows::{
    core::PCWSTR,
    Win32::{Foundation::{LocalFree, HLOCAL}, Security::Cryptography::*},
};

const FILE: &str = "password.dat";
/// Longer than any site takes; a page could send anything.
pub const LONGEST: usize = 2000;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
pub struct Login {
    /// Scheme, host and port, as `site` gives them.
    pub site: String,
    pub user: String,
    pub pass: String,
    /// Seconds since 1970 of the last use or change; 0 when unknown.
    #[serde(default)]
    pub at: u64,
}

impl Drop for Login {
    fn drop(&mut self) {
        wipe(unsafe { self.pass.as_bytes_mut() });
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Vault {
    pub logins: Vec<Login>,
    /// Sites whose passwords are never to be offered for saving.
    #[serde(default)]
    pub never: Vec<String>,
}

/// Overwrites what held a secret; volatile, or the compiler would leave it out.
pub fn wipe(bytes: &mut [u8]) {
    bytes.iter_mut().for_each(|b| unsafe { std::ptr::write_volatile(b, 0) });
}

fn dpapi(bytes: &[u8], close: bool) -> io::Result<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if close {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)?;
        }
        let held = std::slice::from_raw_parts_mut(to.pbData, to.cbData as usize);
        let out = held.to_vec();
        wipe(held);
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(out)
    }
}

/// Opens what Windows closed for this account.
pub fn open(bytes: &[u8]) -> io::Result<Vec<u8>> {
    dpapi(bytes, false)
}

impl Vault {
    pub fn exists(store: &Store) -> bool {
        store.dir.join(FILE).exists()
    }

    /// Fails when the file is there but does not open: it must then be left as it is.
    pub fn load(store: &Store) -> io::Result<Vault> {
        let closed = match std::fs::read(store.dir.join(FILE)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vault::default()),
            r => r?,
        };
        let mut text = open(&closed)?;
        // The error of the JSON reader may quote what it read.
        let vault = serde_json::from_slice(&text).map_err(|_| io::Error::from(io::ErrorKind::InvalidData));
        wipe(&mut text);
        vault
    }

    pub fn save(&self, store: &Store) -> io::Result<()> {
        let mut text = serde_json::to_vec(self)?;
        let closed = dpapi(&text, true);
        wipe(&mut text);
        write_whole(&store.dir.join(FILE), &closed?)
    }

    /// Sets aside a file that no longer opens, so that a new one can begin.
    pub fn set_aside(store: &Store) -> io::Result<()> {
        std::fs::rename(store.dir.join(FILE), store.dir.join(format!("password-{}.bad", now())))
    }

    pub fn at(&self, site: &str, user: &str) -> Option<usize> {
        self.logins.iter().position(|l| same(&l.site, site) && l.user == user)
    }

    /// The ones for the page at `site`, last used first.
    pub fn fitting(&self, site: &str) -> Vec<&Login> {
        let mut found: Vec<&Login> = self.logins.iter().filter(|l| fits(&l.site, site)).collect();
        found.sort_by_key(|l| std::cmp::Reverse(l.at));
        found
    }

    /// Takes in what is new. Gives how many were, how many were already here, and those whose
    /// password is another one: which of the two is right is for the user to say.
    pub fn add(&mut self, mut new: Vec<Login>) -> (usize, usize, Vec<Login>) {
        // Of two in the same import, the later one.
        new.sort_by_key(|l| std::cmp::Reverse(l.at));
        let key = |l: &Login| (bare(&l.site).to_string(), l.user.clone());
        let mut have: HashMap<_, _> = self.logins.iter().enumerate().map(|(i, l)| (key(l), Some(i))).collect();
        let (mut added, mut known, mut other) = (0, 0, Vec::new());
        for l in new {
            match have.get(&key(&l)) {
                None => {
                    have.insert(key(&l), None);
                    self.logins.push(l);
                    added += 1;
                }
                Some(Some(i)) if self.logins[*i].pass != l.pass => {
                    have.insert(key(&l), None);
                    other.push(l);
                }
                Some(_) => known += 1,
            }
        }
        (added, known, other)
    }

    pub fn replace(&mut self, new: Vec<Login>) {
        for l in new {
            match self.at(&l.site, &l.user) {
                Some(i) => self.logins[i] = l,
                None => self.logins.push(l),
            }
        }
    }
}

/// `https://host[:port]` of a web address, and nothing for any other.
pub fn site(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let usual = match scheme.as_str() { "https" => ":443", "http" => ":80", _ => return None };
    let host = rest.split(['/', '?', '#', '\\']).next()?.rsplit('@').next()?.to_lowercase();
    let host = host.strip_suffix(usual).unwrap_or(&host);
    (!host.is_empty() && !host.contains(char::is_whitespace)).then(|| format!("{scheme}://{host}"))
}

fn bare(site: &str) -> &str {
    let host = site.split_once("://").map_or(site, |s| s.1);
    host.strip_prefix("www.").unwrap_or(host)
}

/// With or without `www.`, http or https: one site, whose logins are not to be kept twice.
pub fn same(a: &str, b: &str) -> bool {
    bare(a) == bare(b)
}

/// What was saved on a protected page is never given to one that is not.
fn fits(saved: &str, page: &str) -> bool {
    same(saved, page) && (page.starts_with("https:") || saved.starts_with("http:"))
}

/// Reads the file every browser exports. `None` when it has no columns for addresses and passwords;
/// otherwise the logins, and how many lines were of no use here (apps, empty passwords).
pub fn from_csv(text: &str) -> Option<(Vec<Login>, usize)> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next()?;
    // A spreadsheet set to Italian writes it back with semicolons.
    let comma = if first.contains(',') { ',' } else { ';' };
    let mut rows = table(text, comma).into_iter();
    let head: Vec<String> = rows.next()?.iter().map(|h| h.trim().to_lowercase()).collect();
    let column = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
    let (url, pass) = (column(&["url", "login_uri", "website", "origin", "hostname"])?, column(&["password", "login_password"])?);
    let user = column(&["username", "login_username", "user", "login", "email"]);
    let (mut out, mut no) = (Vec::new(), 0);
    for mut r in rows {
        let word = |i: usize| r.get(i).map_or("", String::as_str);
        match site(word(url)).filter(|_| (1..=LONGEST).contains(&word(pass).len())) {
            Some(site) => out.push(Login { site, user: user.map_or("", word).into(), pass: word(pass).into(), at: 0 }),
            None => no += 1,
        }
        r.iter_mut().for_each(|w| wipe(unsafe { w.as_bytes_mut() }));
    }
    Some((out, no))
}

fn table(text: &str, comma: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut word, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        match c {
            '"' if quoted && all.peek() == Some(&'"') => word.push(all.next().unwrap_or('"')),
            '"' if quoted => quoted = false,
            _ if quoted => word.push(c),
            '"' if word.is_empty() => quoted = true,
            '\r' if all.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut word));
                rows.push(std::mem::take(&mut row));
            }
            c if c == comma => row.push(std::mem::take(&mut word)),
            c => word.push(c),
        }
    }
    if !word.is_empty() || !row.is_empty() {
        row.push(word);
        rows.push(row);
    }
    rows.retain(|r| r.len() > 1);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login(site: &str, user: &str, pass: &str, at: u64) -> Login {
        Login { site: site.into(), user: user.into(), pass: pass.into(), at }
    }
    fn temp(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("hasty-vault-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::open(dir).unwrap()
    }

    #[test]
    fn the_file_is_closed_and_a_damaged_one_is_left_alone() {
        let s = temp("file");
        assert!(!Vault::exists(&s) && Vault::load(&s).unwrap().logins.is_empty());
        let v = Vault { logins: vec![login("https://a.it", "anna", "segretissima", 1)], never: vec!["https://b.it".into()] };
        v.save(&s).unwrap();
        let bytes = std::fs::read(s.dir.join(FILE)).unwrap();
        for word in ["segretissima", "anna", "a.it"] {
            assert!(!bytes.windows(word.len()).any(|w| w == word.as_bytes()), "{word} can be read in the file");
        }
        let back = Vault::load(&s).unwrap();
        assert!(back.logins == v.logins && back.never == v.never);
        std::fs::write(s.dir.join(FILE), "rovinato").unwrap();
        assert!(Vault::load(&s).is_err());
        Vault::set_aside(&s).unwrap();
        assert!(Vault::load(&s).unwrap().logins.is_empty() && std::fs::read_dir(&s.dir).unwrap().count() == 1);
        std::fs::remove_dir_all(s.dir).unwrap();
    }

    #[test]
    fn a_password_goes_only_to_its_own_site() {
        let is = |u: &str, s: &str| assert_eq!(site(u).as_deref(), Some(s), "{u}");
        is("https://A.it:443/x?y#z", "https://a.it");
        is("http://user:p@a.it:8080/", "http://a.it:8080");
        is("https://buona.it@cattiva.it/", "https://cattiva.it");
        is("https://buona.it\\@cattiva.it/", "https://buona.it");
        for no in ["android://x@app/", "file:///C:/a", "https://", "a.it", "about:srcdoc", "hasty://password/"] {
            assert_eq!(site(no), None, "{no}");
        }
        assert!(fits("https://www.a.it", "https://a.it") && fits("http://a.it", "https://a.it"));
        for (saved, page) in [("https://a.it", "http://a.it"), ("https://a.it", "https://b.a.it"), ("https://b.a.it", "https://a.it"), ("https://a.it", "https://a.it:8443"), ("https://a.it", "https://xa.it"), ("https://a.it", "https://a.it.evil.com")] {
            assert!(!fits(saved, page), "{saved} was given to {page}");
        }
    }

    #[test]
    fn nothing_twice_and_nothing_lost() {
        let mut v = Vault { logins: vec![login("https://a.it", "anna", "1", 5)], ..Default::default() };
        let (added, known, other) = v.add(vec![
            login("https://www.a.it", "anna", "1", 0), login("https://a.it", "bruno", "2", 0),
            login("https://c.it", "x", "vecchia", 1), login("https://c.it", "x", "nuova", 2),
        ]);
        assert_eq!((added, known, other.len()), (2, 2, 0));
        assert_eq!(v.logins.iter().find(|l| l.site == "https://c.it").unwrap().pass, "nuova");
        let (added, known, other) = v.add(vec![login("http://a.it", "anna", "diversa", 9)]);
        assert_eq!((added, known, other.len(), v.logins[0].pass.as_str()), (0, 0, 1, "1"), "not replaced without asking");
        v.replace(other);
        assert_eq!((v.logins.len(), v.logins[0].pass.as_str()), (3, "diversa"));
        assert_eq!(v.fitting("https://a.it").iter().map(|l| l.user.as_str()).collect::<Vec<_>>(), ["anna", "bruno"]);
    }

    #[test]
    fn the_files_browsers_export() {
        let chrome = "\u{feff}name,url,username,password,note\r\na.it,https://a.it/login,anna,\"p\"\"a, b\",\"due\nrighe\"\r\napp,android://k@com.app/,x,y,\r\nvuota,https://b.it/,z,,\r\n";
        let (got, no) = from_csv(chrome).unwrap();
        assert!(got.len() == 1 && no == 2 && got[0] == login("https://a.it", "anna", "p\"a, b", 0));
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\"\n\"https://c.it\",\"àè\",\"€ 1\",,\"https://c.it\",\"{1}\"";
        assert!(from_csv(firefox).unwrap().0[0] == login("https://c.it", "àè", "€ 1", 0));
        assert!(from_csv("url;username;password\nhttps://d.it;u;p,1").unwrap().0[0] == login("https://d.it", "u", "p,1", 0));
        assert!(from_csv("").is_none() && from_csv("nome,cognome\na,b").is_none());
        assert_eq!(from_csv("url,username,password\nhttps://a.it").unwrap().0.len(), 0);
    }
}
