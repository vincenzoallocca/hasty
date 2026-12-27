//! Hasty among the browsers Windows can choose from. It writes only in this user's part of the
//! registry and only when asked; the choice itself is made by the user, in Windows' own page.

use windows::{
    core::{w, Result, HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR},
        System::Registry::*,
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

/// Where all of it goes, under HKEY_CURRENT_USER. The tests use another place.
pub const ROOT: &str = "Software";
const CLASS: &str = "Classes\\HastyHTML";
const CLIENT: &str = "Clients\\StartMenuInternet\\Hasty";

/// What comes after `--link` is never read as an option, whatever the address holds.
fn command() -> String {
    format!("\"{}\" --link \"%1\"", exe())
}

fn exe() -> String {
    std::env::current_exe().unwrap_or_default().display().to_string()
}

pub fn register(root: &str) -> Result<()> {
    let (exe, able) = (exe(), format!("{CLIENT}\\Capabilities"));
    let icon = format!("\"{exe}\",0");
    let values = [
        (CLASS.into(), "", "Pagina web"),
        (format!("{CLASS}\\DefaultIcon"), "", &icon),
        (format!("{CLASS}\\shell\\open\\command"), "", &command()),
        (CLIENT.into(), "", "Hasty"),
        (format!("{CLIENT}\\DefaultIcon"), "", &icon),
        (format!("{CLIENT}\\shell\\open\\command"), "", &format!("\"{exe}\"")),
        (able.clone(), "ApplicationName", "Hasty"),
        (able.clone(), "ApplicationDescription", "Un browser per i PC con poca memoria"),
        (able.clone(), "ApplicationIcon", &icon),
        (format!("{able}\\StartMenu"), "StartMenuInternet", "Hasty"),
        (format!("{able}\\URLAssociations"), "http", "HastyHTML"),
        (format!("{able}\\URLAssociations"), "https", "HastyHTML"),
        (format!("{able}\\FileAssociations"), ".htm", "HastyHTML"),
        (format!("{able}\\FileAssociations"), ".html", "HastyHTML"),
        // Last: this is what makes Windows look at the rest.
        ("RegisteredApplications".into(), "Hasty", &format!("{root}\\{able}")),
    ];
    for (key, name, value) in values {
        let text: Vec<u16> = value.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{root}\\{key}")), &HSTRING::from(name), REG_SZ.0, Some(text.as_ptr() as _), text.len() as u32 * 2) }.ok()?;
    }
    told();
    Ok(())
}

pub fn unregister(root: &str) -> Result<()> {
    let gone = |e: WIN32_ERROR| if e == ERROR_FILE_NOT_FOUND { Ok(()) } else { e.ok() };
    unsafe {
        gone(RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{root}\\RegisteredApplications")), w!("Hasty")))?;
        for key in [CLIENT, CLASS] {
            gone(RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!("{root}\\{key}"))))?;
        }
    }
    told();
    Ok(())
}

/// Whether Windows would start this very EXE, and not a copy that was moved or replaced since.
pub fn registered(root: &str) -> bool {
    let (mut text, mut size) = ([0u16; 1024], 2048);
    let key = HSTRING::from(format!("{root}\\{CLASS}\\shell\\open\\command"));
    let done = unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)) };
    done.is_ok() && String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]) == command()
}

fn told() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Windows' page for this program, where the choice is made.
pub fn choose() -> bool {
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:defaultapps?registeredAppUser=Hasty"), None, None, SW_SHOWNORMAL) }.0 as isize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_registered_can_be_taken_away() {
        let root = format!("Software\\HastyProva{}", std::process::id());
        assert!(!registered(&root));
        register(&root).unwrap();
        let there = registered(&root);
        let again = register(&root).is_ok();
        unregister(&root).unwrap();
        let left = registered(&root);
        let twice = unregister(&root).is_ok();
        // Before the checks, so a failed one leaves nothing in the registry.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&root)) }.ok().unwrap();
        assert!(there && again && !left && twice);
    }
}
