//! The passwords of the other browsers on this computer, read only after a click on their name.
//!
//! Two ways, both the owner's own. Chromium's files are opened with the key Windows keeps for this
//! account; where the browser has closed them for itself alone (App-Bound Encryption, "v20") they are
//! counted and left there. Firefox's are opened by Firefox's own library.
//! Nothing here is loaded until it is asked for.

use crate::vault::{self, site, Login};
use std::{
    ffi::{c_char, c_void, CString},
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows::{
    core::{w, HSTRING, PCSTR, PCWSTR},
    Win32::{
        Foundation::HMODULE,
        Security::Cryptography::*,
        System::{LibraryLoader::*, Registry::*},
    },
};

/// Names as the buttons show them.
pub const ALL: [&str; 5] = ["Google Chrome", "Mozilla Firefox", "Microsoft Edge", "Opera", "Brave"];

pub struct Found {
    pub logins: Vec<Login>,
    /// Closed by their browser, or by a main password.
    pub locked: usize,
}

fn folder(var: &str) -> PathBuf {
    std::env::var_os(var).unwrap_or_default().into()
}

/// Where a Chromium browser keeps its profiles; `None` for Firefox.
fn roots(name: &str) -> Option<Vec<PathBuf>> {
    let (local, roaming) = (folder("LOCALAPPDATA"), folder("APPDATA"));
    Some(match name {
        "Google Chrome" => vec![local.join("Google/Chrome/User Data")],
        "Microsoft Edge" => vec![local.join("Microsoft/Edge/User Data")],
        "Brave" => vec![local.join("BraveSoftware/Brave-Browser/User Data")],
        "Opera" => vec![roaming.join("Opera Software/Opera Stable"), roaming.join("Opera Software/Opera GX Stable")],
        _ => return None,
    })
}

/// The files with logins under a Chromium folder. Opera's first profile is the folder itself.
fn files(root: &Path) -> Vec<PathBuf> {
    let inside = fs::read_dir(root).into_iter().flatten().flatten().map(|d| d.path()).filter(|p| p.is_dir());
    let mut all: Vec<PathBuf> = inside.chain([root.to_path_buf()]).flat_map(|p| [p.join("Login Data"), p.join("Login Data For Account")]).filter(|p| p.is_file()).collect();
    all.sort();
    all
}

fn firefox() -> Vec<PathBuf> {
    fs::read_dir(folder("APPDATA").join("Mozilla/Firefox/Profiles")).into_iter().flatten().flatten().map(|d| d.path())
        .filter(|p| p.join("key4.db").is_file() && (p.join("logins.json").is_file() || p.join("logins.db").is_file())).collect()
}

/// Whether the browser has kept logins here; none of its files is opened.
pub fn here(name: &str) -> bool {
    roots(name).map_or_else(|| !firefox().is_empty(), |r| r.iter().any(|r| !files(r).is_empty()))
}

/// `None` when nothing could be read.
pub fn read(name: &str) -> Option<Found> {
    match roots(name) {
        None => from_firefox(),
        Some(r) => r.iter().filter_map(|r| chromium(r, files(r))).reduce(|mut a, mut b| {
            a.logins.append(&mut b.logins);
            Found { logins: a.logins, locked: a.locked + b.locked }
        }),
    }
}

/// What the engine itself had saved for Hasty, before Hasty kept passwords.
pub fn engine(data: &Path, profile: &str) -> Option<Found> {
    let root = data.join("EBWebView");
    chromium(&root, vec![root.join(profile).join("Login Data")])
}

// ---- Chromium ----

fn chromium(root: &Path, files: Vec<PathBuf>) -> Option<Found> {
    let state: serde_json::Value = serde_json::from_slice(&fs::read(root.join("Local State")).ok()?).ok()?;
    let closed = base64(state["os_crypt"]["encrypted_key"].as_str()?);
    let mut key = vault::open(closed.strip_prefix(b"DPAPI")?).ok()?;
    let mut found = Found { logins: Vec::new(), locked: 0 };
    let mut any = false;
    for file in files {
        any |= query(&file, "SELECT origin_url, username_value, password_value, max(date_created, date_last_used) FROM logins WHERE blacklisted_by_user=0 AND scheme=0", |r| {
            let (Some(site), closed) = (site(&r.text(0)), r.bytes(2)) else { return };
            if closed.is_empty() {
                return;
            }
            match closed.strip_prefix(b"v10").and_then(|c| aes(&key, c)).and_then(|p| String::from_utf8(p).ok()) {
                // Microseconds since 1601.
                Some(pass) if !pass.is_empty() => found.logins.push(Login { site, user: r.text(1), pass, at: (r.number(3).max(0) as u64 / 1_000_000).saturating_sub(11_644_473_600) }),
                Some(_) => {}
                None => found.locked += 1,
            }
        }).is_some();
    }
    vault::wipe(&mut key);
    any.then_some(found)
}

/// AES-256-GCM: twelve bytes of nonce, the text, sixteen of tag.
fn aes(key: &[u8], closed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = closed.split_at_checked(12)?;
    let (text, tag) = rest.split_at_checked(rest.len().checked_sub(16)?)?;
    let how = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: 1,
        pbNonce: nonce.as_ptr() as _,
        cbNonce: 12,
        pbTag: tag.as_ptr() as _,
        cbTag: 16,
        ..Default::default()
    };
    let (mut handle, mut out, mut n) = (BCRYPT_KEY_HANDLE::default(), vec![0; text.len()], 0);
    unsafe {
        BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, None, key, 0).ok().ok()?;
        let done = BCryptDecrypt(handle, Some(text), Some(&how as *const _ as _), None, Some(&mut out), &mut n, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(handle);
        done.ok().ok()?;
    }
    Some(out)
}

/// Both alphabets, with or without padding; what is not a letter of either is skipped.
fn base64(s: &str) -> Vec<u8> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}

// ---- The SQLite that comes with Windows ----

/// A function of a library, by name. The type is the caller's word.
unsafe fn find<F: Copy>(lib: HMODULE, name: &str) -> Option<F> {
    let name = CString::new(name).ok()?;
    unsafe { GetProcAddress(lib, PCSTR(name.as_ptr() as _)) }.map(|f| unsafe { std::mem::transmute_copy(&f) })
}

type Handle = *mut c_void;

struct Row {
    line: Handle,
    blob: unsafe extern "system" fn(Handle, i32) -> *const u8,
    size: unsafe extern "system" fn(Handle, i32) -> i32,
    int: unsafe extern "system" fn(Handle, i32) -> i64,
}

impl Row {
    fn bytes(&self, i: i32) -> Vec<u8> {
        unsafe {
            let p = (self.blob)(self.line, i);
            if p.is_null() { Vec::new() } else { std::slice::from_raw_parts(p, (self.size)(self.line, i).max(0) as usize).to_vec() }
        }
    }
    fn text(&self, i: i32) -> String {
        String::from_utf8(self.bytes(i)).unwrap_or_default()
    }
    fn number(&self, i: i32) -> i64 {
        unsafe { (self.int)(self.line, i) }
    }
}

/// Runs one question on a file that its browser may be holding: only read, and without its locks.
fn query(file: &Path, sql: &str, mut each: impl FnMut(&Row)) -> Option<()> {
    if !file.is_file() {
        return None;
    }
    unsafe {
        let lib = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let open: unsafe extern "system" fn(*const c_char, *mut Handle, i32, *const c_char) -> i32 = find(lib, "sqlite3_open_v2")?;
        let prepare: unsafe extern "system" fn(Handle, *const c_char, i32, *mut Handle, *mut *const c_char) -> i32 = find(lib, "sqlite3_prepare_v2")?;
        let step: unsafe extern "system" fn(Handle) -> i32 = find(lib, "sqlite3_step")?;
        let finish: unsafe extern "system" fn(Handle) -> i32 = find(lib, "sqlite3_finalize")?;
        let close: unsafe extern "system" fn(Handle) -> i32 = find(lib, "sqlite3_close")?;
        let mut row = Row { line: null_mut(), blob: find(lib, "sqlite3_column_blob")?, size: find(lib, "sqlite3_column_bytes")?, int: find(lib, "sqlite3_column_int64")? };
        let path = crate::rules::encode(&file.to_string_lossy().replace('\\', "/"), b"/:");
        let (path, sql) = (CString::new(format!("file:///{path}?immutable=1")).ok()?, CString::new(sql).ok()?);
        let mut db = null_mut();
        const READ_ONLY_URI: i32 = 0x41;
        let mut done = 0;
        if open(path.as_ptr(), &mut db, READ_ONLY_URI, null()) == 0 && prepare(db, sql.as_ptr(), -1, &mut row.line, null_mut()) == 0 {
            const ROW: i32 = 100;
            loop {
                done = step(row.line);
                if done != ROW {
                    break;
                }
                each(&row);
            }
            finish(row.line);
        }
        close(db);
        const DONE: i32 = 101;
        (done == DONE).then_some(())
    }
}

// ---- Firefox ----

#[repr(C)]
struct Item {
    kind: u32,
    data: *mut u8,
    len: u32,
}

#[repr(C)]
struct Gcm {
    iv: *const u8,
    iv_len: u32,
    iv_bits: u32,
    aad: *const u8,
    aad_len: u32,
    tag_bits: u32,
}

/// Firefox's own library, as its installer placed it.
fn library() -> Option<HMODULE> {
    let mut path = [0u16; 520];
    let found = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|root| {
        let mut size = size_of_val(&path) as u32;
        unsafe { RegGetValueW(root, w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\firefox.exe"), w!("Path"), RRF_RT_REG_SZ, None, Some(path.as_mut_ptr() as _), Some(&mut size)) }.is_ok()
    });
    let dir = PathBuf::from(unsafe { PCWSTR(path.as_ptr()).to_string() }.ok().filter(|_| found)?);
    // It stays loaded until Hasty closes: unloading it under its own threads is not safe.
    unsafe { LoadLibraryExW(&HSTRING::from(dir.join("nss3.dll").as_path()), None, LOAD_WITH_ALTERED_SEARCH_PATH) }.ok().filter(|_| dir.is_absolute())
}

fn from_firefox() -> Option<Found> {
    let lib = library()?;
    let mut all = Found { logins: Vec::new(), locked: 0 };
    let mut any = false;
    for p in firefox() {
        any |= unsafe { profile(lib, &p, &mut all) }.is_some();
    }
    any.then_some(all)
}

unsafe fn profile(lib: HMODULE, dir: &Path, all: &mut Found) -> Option<()> {
    unsafe {
        let start: unsafe extern "C" fn(*const c_char) -> i32 = find(lib, "NSS_Init")?;
        let stop: unsafe extern "C" fn() -> i32 = find(lib, "NSS_Shutdown")?;
        let slot: unsafe extern "C" fn() -> Handle = find(lib, "PK11_GetInternalKeySlot")?;
        let free_slot: unsafe extern "C" fn(Handle) = find(lib, "PK11_FreeSlot")?;
        let check: unsafe extern "C" fn(Handle, *const c_char) -> i32 = find(lib, "PK11_CheckUserPassword")?;
        let keys: unsafe extern "C" fn(Handle, *const c_char, Handle) -> Handle = find(lib, "PK11_ListFixedKeysInSlot")?;
        let free_key: unsafe extern "C" fn(Handle) = find(lib, "PK11_FreeSymKey")?;
        let decrypt: unsafe extern "C" fn(Handle, u32, *mut Item, *mut u8, *mut u32, u32, *const u8, u32) -> i32 = find(lib, "PK11_Decrypt")?;
        let sdr: unsafe extern "C" fn(*const Item, *mut Item, Handle) -> i32 = find(lib, "PK11SDR_Decrypt")?;
        let free_item: unsafe extern "C" fn(*mut Item, i32) = find(lib, "SECITEM_ZfreeItem")?;

        // Read only, and so it may be open in Firefox meanwhile.
        if start(CString::new(format!("sql:{}", dir.to_string_lossy())).ok()?.as_ptr()) != 0 {
            return None;
        }
        let slot = slot();
        let mut done = None;
        if check(slot, c"".as_ptr()) != 0 {
            // A main password: only its owner's Firefox should hear it.
            all.locked += 1;
            done = Some(());
        } else {
            let prefs = fs::read_to_string(dir.join("prefs.js")).unwrap_or_default();
            // Firefox is moving its logins to a database; the old file stays behind, no longer true.
            if prefs.contains("\"signon.storage.rust.active\", true") || !dir.join("logins.json").is_file() {
                let key = keys(slot, c"as-logins-key".as_ptr(), null_mut());
                done = query(&dir.join("logins.db"), "SELECT origin, secFields, max(timeLastUsed, timePasswordChanged) FROM loginsL WHERE is_deleted=0 AND httpRealm IS NULL \
                    UNION ALL SELECT origin, secFields, max(timeLastUsed, timePasswordChanged) FROM loginsM WHERE is_overridden=0 AND httpRealm IS NULL", |r| {
                    let Some(site) = site(&r.text(0)) else { return };
                    let open = || {
                        // A JWE: header..nonce.text.tag, the key being Firefox's own.
                        let whole = r.text(1);
                        let mut part = whole.split('.');
                        let (head, _, iv) = (part.next()?, part.next()?, base64(part.next()?));
                        let mut text = base64(part.next()?);
                        text.extend(base64(part.next()?));
                        let mut how = Gcm { iv: iv.as_ptr(), iv_len: iv.len() as u32, iv_bits: iv.len() as u32 * 8, aad: head.as_ptr(), aad_len: head.len() as u32, tag_bits: 128 };
                        let mut how = Item { kind: 0, data: &mut how as *mut _ as _, len: size_of::<Gcm>() as u32 };
                        let (mut out, mut n) = (vec![0u8; text.len() + 16], 0);
                        const AES_GCM: u32 = 0x1087;
                        if key.is_null() || decrypt(key, AES_GCM, &mut how, out.as_mut_ptr(), &mut n, out.len() as u32, text.as_ptr(), text.len() as u32) != 0 {
                            return None;
                        }
                        let read = serde_json::from_slice::<serde_json::Value>(out.get(..n as usize)?).ok();
                        vault::wipe(&mut out);
                        let read = read?;
                        Some((read["u"].as_str()?.to_string(), read["p"].as_str()?.to_string()))
                    };
                    keep(all, site, open(), r.number(2));
                });
                if !key.is_null() {
                    free_key(key);
                }
            } else if let Some(list) = fs::read(dir.join("logins.json")).ok().and_then(|t| serde_json::from_slice::<serde_json::Value>(&t).ok()) {
                let open = |closed: &serde_json::Value| {
                    let mut closed = base64(closed.as_str()?);
                    let from = Item { kind: 0, data: closed.as_mut_ptr(), len: closed.len() as u32 };
                    let mut to = Item { kind: 0, data: null_mut(), len: 0 };
                    if sdr(&from, &mut to, null_mut()) != 0 {
                        return None;
                    }
                    let text = if to.data.is_null() { Vec::new() } else { std::slice::from_raw_parts(to.data, to.len as usize).to_vec() };
                    free_item(&mut to, 0);
                    String::from_utf8(text).ok()
                };
                for l in list["logins"].as_array().into_iter().flatten().filter(|l| l["httpRealm"].is_null()) {
                    if let Some(site) = l["hostname"].as_str().and_then(site) {
                        let both = open(&l["encryptedUsername"]).zip(open(&l["encryptedPassword"]));
                        keep(all, site, both, l["timeLastUsed"].as_i64().max(l["timePasswordChanged"].as_i64()).unwrap_or(0));
                    }
                }
                done = Some(());
            }
        }
        free_slot(slot);
        stop();
        done
    }
}

fn keep(all: &mut Found, site: String, both: Option<(String, String)>, ms: i64) {
    match both {
        Some((user, pass)) if !pass.is_empty() => all.logins.push(Login { site, user, pass, at: ms.max(0) as u64 / 1000 }),
        Some(_) => {}
        None => all.locked += 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_in_both_alphabets() {
        assert_eq!(base64("SGFzdHk="), b"Hasty");
        assert_eq!((base64("-_8"), base64("+/8=")), (vec![0xfb, 0xff], vec![0xfb, 0xff]));
        assert!(base64("").is_empty());
    }

    #[test]
    fn a_known_text_opens_and_a_changed_one_does_not() {
        // Test case 13 and 14 of the GCM specification, 256 bits.
        let (key, mut closed) = ([0u8; 32], vec![0u8; 12]);
        closed.extend([0xce, 0xa7, 0x40, 0x3d, 0x4d, 0x60, 0x6b, 0x6e, 0x07, 0x4e, 0xc5, 0xd3, 0xba, 0xf3, 0x9d, 0x18]);
        closed.extend([0xd0, 0xd1, 0xc8, 0xa7, 0x99, 0x99, 0x6b, 0xf0, 0x26, 0x5b, 0x98, 0xb5, 0xd4, 0x8a, 0xb9, 0x19]);
        assert_eq!(aes(&key, &closed), Some(vec![0; 16]));
        closed[13] ^= 1;
        assert_eq!(aes(&key, &closed), None);
        assert_eq!(aes(&key, b"corto"), None);
    }
}
