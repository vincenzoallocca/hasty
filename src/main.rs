#![windows_subsystem = "windows"]

mod app;
mod browsers;
mod defaults;
mod engine;
mod folders;
mod motion;
mod offers;
mod pages;
mod paint;
mod rules;
mod shield;
mod store;
mod tone;
mod vault;

use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR},
};

/// What the command line asked for.
#[derive(Default, Debug, PartialEq)]
pub struct Args {
    pub private: bool,
    pub fresh: bool,
    pub profile: String,
    pub data: Option<std::path::PathBuf>,
    /// Seconds in a minute of rest, for the checks: only who starts the program can shorten it.
    pub minute: u64,
    /// Hundredths of the memory to be taken as free, for the checks.
    pub free: Option<u64>,
    /// Where to write how long the start took, for tests/bench.mjs.
    pub times: Option<std::path::PathBuf>,
    pub open: Vec<String>,
}

fn args(mut list: impl Iterator<Item = String>) -> Args {
    let mut a = Args { profile: "Principale".into(), minute: 60, ..Args::default() };
    while let Some(s) = list.next() {
        if s == "--link" {
            // Windows puts an address after it: nothing in there can be an option.
            a.open.push(list.by_ref().collect::<Vec<_>>().join(" "));
        } else if s == "--private" {
            a.private = true;
        } else if s == "--new-window" {
            a.fresh = true;
        } else if let Some(p) = s.strip_prefix("--profile=") {
            // It becomes a folder name and an engine profile name, which takes only these.
            let p: String = p.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(40).collect();
            if !p.trim().is_empty() {
                a.profile = p.trim().into();
            }
        } else if let Some(d) = s.strip_prefix("--data=") {
            a.data = Some(d.into());
        } else if let Some(f) = s.strip_prefix("--times=") {
            a.times = Some(f.into());
        } else if let Some(n) = s.strip_prefix("--free=") {
            a.free = n.parse().ok();
        } else if let Some(n) = s.strip_prefix("--minute=") {
            a.minute = n.parse().unwrap_or(60).clamp(1, 60);
        } else if !s.starts_with("--") {
            a.open.push(s);
        }
    }
    a
}

fn main() {
    if let Err(e) = app::run(args(std::env::args().skip(1))) {
        let text = HSTRING::from(format!("Hasty non può partire.\n\n{e}"));
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Hasty"), MB_ICONERROR) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn command_line() {
        let a = super::args(["--private", "--profile=..\\Lavoro/", "haste.it", "--unknown"].map(String::from).into_iter());
        assert!(a.private);
        assert_eq!(a.profile, "Lavoro", "no way out of the profiles folder");
        assert_eq!(a.open, ["haste.it"]);
        let minute = |s: &str| super::args([s.to_string()].into_iter()).minute;
        assert_eq!(["", "--minute=2", "--minute=0", "--minute=x"].map(minute), [60, 2, 1, 60]);
        let a = super::args(["--link", "https://a.it/", "--data=x", "--private"].map(String::from).into_iter());
        assert_eq!((a.open, a.data, a.private), (vec!["https://a.it/ --data=x --private".to_string()], None, false), "a link holds no options");
        assert_eq!(super::args(["--profile=../..".to_string()].into_iter()).profile, "Principale");
    }
}
