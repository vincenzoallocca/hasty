//! Folders open in RustExplorer when it is on this PC, in Windows' own Explorer when it is not.

use std::{path::{Path, PathBuf}, process::Command};
use windows::{
    core::w,
    Win32::{
        System::Com::CoTaskMemFree,
        UI::{Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, ShellExecuteW, KF_FLAG_DEFAULT}, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

/// Where its updates put it, too.
pub fn rust_explorer() -> Option<PathBuf> {
    let exe = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs\\RustExplorer\\rust-explorer.exe");
    exe.is_file().then_some(exe)
}

/// The file's folder, with the file picked in it. Gives whether something opened.
pub fn show(file: &Path) -> bool {
    rust_explorer().is_some_and(|exe| Command::new(exe).arg("--select").arg(file).spawn().is_ok())
}

/// The folder files are saved in, wherever its owner moved it.
pub fn downloads() {
    let place = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok().and_then(|p| {
            let path = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            path
        })
    };
    let opened = place.zip(rust_explorer()).is_some_and(|(folder, exe)| Command::new(exe).arg(folder).spawn().is_ok());
    if !opened {
        unsafe { ShellExecuteW(None, None, w!("shell:Downloads"), None, None, SW_SHOWNORMAL) };
    }
}
