#![windows_subsystem = "windows"]

mod app;
mod engine;
mod pages;
mod paint;
mod rules;
mod shield;
mod store;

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
    pub open: Vec<String>,
}

fn args(list: impl Iterator<Item = String>) -> Args {
    let mut a = Args { profile: "Principale".into(), ..Args::default() };
    for s in list {
        if s == "--private" {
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
        } else if !s.starts_with("--") {
            a.open.push(s);
        }
    }
    a
}

fn main() {
    if let Err(e) = app::run(args(std::env::args().skip(1))) {
        let text = HSTRING::from(format!("HASTE Browser non può partire.\n\n{e}"));
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("HASTE Browser"), MB_ICONERROR) };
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
        assert_eq!(super::args(["--profile=../..".to_string()].into_iter()).profile, "Principale");
    }
}
