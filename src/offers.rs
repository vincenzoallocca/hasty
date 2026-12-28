//! What the search engine offers to complete the words in the bar. One thread and one connection
//! while the bar is in use, and nothing of either before or after.

use std::{
    ffi::c_void,
    sync::{mpsc, Arc, Mutex},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Networking::WinHttp::*,
        System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

/// The words asked about, and the answer to them.
pub type Answer = Arc<Mutex<(String, Vec<String>)>>;

/// Takes (words, address to ask) and posts `message` once `answer` holds the reply. Ends with the sender.
pub fn start(hwnd: HWND, message: u32, answer: Answer) -> mpsc::Sender<(String, String)> {
    let (ask, asked) = mpsc::channel::<(String, String)>();
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        let Some(net) = Net::open() else { return };
        while let Ok(first) = asked.recv() {
            // Only the last words matter: the others were typed over while it waited.
            let (words, url) = asked.try_iter().last().unwrap_or(first);
            let Some(offers) = net.get(&url, 64 * 1024, 2000).map(|b| crate::rules::offered(&b)) else { continue };
            *answer.lock().unwrap() = (words, offers);
            let _ = unsafe { PostMessageW(Some(HWND(to as _)), message, WPARAM(0), LPARAM(0)) };
        }
    });
    ask
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// The way out to Internet: Windows' own.
pub struct Net(Handle);

impl Net {
    pub fn open() -> Option<Net> {
        // Linked to be loaded late (build.rs): found here first, it comes from Windows and nowhere else.
        unsafe { LoadLibraryExW(w!("winhttp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        Some(Net(Handle(unsafe { WinHttpOpen(w!("Hasty"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0) })))
    }

    /// Without cookies, and with nothing said of who asks. Late (`wait`, in milliseconds), wrong or
    /// larger than `most` bytes counts as no answer.
    pub fn get(&self, url: &str, most: usize, wait: i32) -> Option<Vec<u8>> {
        let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
        unsafe {
            WinHttpSetTimeouts(self.0 .0, wait, wait, wait, wait).ok()?;
            let site = Handle(WinHttpConnect(self.0 .0, &HSTRING::from(host), 443, 0));
            let call = Handle(WinHttpOpenRequest(site.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
            WinHttpSetOption(Some(call.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_COOKIES.to_ne_bytes())).ok()?;
            // Asks for the answer squeezed (3: in both the ways there are), and opens it.
            WinHttpSetOption(Some(call.0), WINHTTP_OPTION_DECOMPRESSION, Some(&3u32.to_ne_bytes())).ok()?;
            WinHttpSendRequest(call.0, None, None, 0, 0, 0).ok()?;
            WinHttpReceiveResponse(call.0, std::ptr::null_mut()).ok()?;
            let (mut all, mut part) = (Vec::new(), vec![0u8; 16 * 1024]);
            loop {
                let mut n = 0;
                WinHttpReadData(call.0, part.as_mut_ptr() as _, part.len() as u32, &mut n).ok()?;
                if n == 0 {
                    return Some(all);
                }
                all.extend_from_slice(&part[..n as usize]);
                if all.len() > most {
                    return None;
                }
            }
        }
    }
}
