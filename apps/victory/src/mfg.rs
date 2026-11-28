//! MFG Unlocker, loaded the way trustno1-coder/VIctory-NVIDIA loads it
//! (`apps/victory/src/play.rs` there).
//!
//! Someone else's mod (github.com/dashdogy/MFG-Unlocker, MIT). It unlocks
//! DLSS Frame Generation, including multi frame generation (2x to 6x,
//! `VICTORY_FRAMEGEN_X`), on GeForce RTX 20 and 30 cards. NVIDIA offers that
//! only on RTX 40 and later, and more than 2x only on RTX 50. This build does
//! not ship the mod and did not test it. Off unless asked.
//!
//! Asked with `VICTORY_MFG_UNLOCKER=1` (`-MfgUnlocker`, `victory run
//! --mfg-unlocker`) or that line in `%LOCALAPPDATA%\victory\victory-settings.txt`
//! (the same file VIctory-NVIDIA's F1 menu writes). The DLL is fetched into
//! `%LOCALAPPDATA%\victory\mfg-unlocker` and loaded with `LoadLibrary` before
//! Streamline and before the host device, under its own name. A `winmm.dll`
//! copy of the mod beside this program still works: Windows loads that one.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// `scripts/get-mfg-unlocker.ps1`, run by Windows PowerShell.
const FETCH: &str = include_str!("../../../scripts/get-mfg-unlocker.ps1");

/// The mod's DLL, under its own name.
const DLL_NAME: &str = "MFGUnlocker.dll";

const SETTING: &str = "VICTORY_MFG_UNLOCKER";

/// Names Windows loads from beside the program in place of its own (a mod's
/// proxy: MFG Unlocker shipped as `winmm.dll`).
const PROXY_DLLS: [&str; 7] = [
    "winmm.dll",
    "version.dll",
    "dxgi.dll",
    "d3d12.dll",
    "xinput1_4.dll",
    "dinput8.dll",
    "winhttp.dll",
];

/// `%LOCALAPPDATA%\victory`, or the folder `VICTORY_HOME` names.
fn home() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("VICTORY_HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(home));
    }
    let base =
        std::env::var_os("LOCALAPPDATA").context("no %LOCALAPPDATA% to keep MFG Unlocker in")?;
    Ok(PathBuf::from(base).join("victory"))
}

fn mfg_home() -> Result<PathBuf> {
    Ok(home()?.join("mfg-unlocker"))
}

fn settings_file() -> Result<PathBuf> {
    Ok(home()?.join("victory-settings.txt"))
}

/// The last `key=value` in `text` (a line starting with `#` is a note).
fn setting(text: &str, key: &str) -> Option<String> {
    text.lines().rev().find_map(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim().to_owned())
    })
}

/// `text` with every `key=` line removed and one `key=value` at the end.
fn upsert(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let raw = line.trim_end_matches(['\r', '\n']);
        let is_key = raw.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        if !is_key {
            out.push_str(line);
        }
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str("\r\n");
    }
    out.push_str(key);
    out.push('=');
    out.push_str(value);
    out.push_str("\r\n");
    out
}

fn saved_setting() -> Option<String> {
    let path = settings_file().ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    setting(&text, SETTING)
}

fn write_setting(value: &str) {
    let Ok(path) = settings_file() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if let Err(e) = std::fs::write(&path, upsert(&text, SETTING, value)) {
        println!("Could not save {SETTING} ({e}).");
    }
}

/// A GeForce RTX of the 20 or 30 series ("NVIDIA GeForce RTX 3080", "... RTX
/// 2060 SUPER"): DLSS runs, DLSS Frame Generation only with MFG Unlocker.
fn older_rtx(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let Some(at) = name.find("RTX") else {
        return false;
    };
    let model: String = name[at + 3..]
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    model.len() == 4 && (model.starts_with("20") || model.starts_with("30"))
}

fn proxy_dlls(here: &Path) -> Vec<String> {
    PROXY_DLLS
        .iter()
        .filter(|n| here.join(n).is_file())
        .map(|n| (*n).to_owned())
        .collect()
}

fn program_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

/// Runs the fetcher: MFG Unlocker from its author's GitHub release into `to`.
fn fetch(to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let script = to.join("get-mfg-unlocker.ps1");
    std::fs::write(&script, FETCH).with_context(|| format!("writing {}", script.display()))?;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-To")
        .arg(to)
        .status()
        .context("starting Windows PowerShell")?;
    let _ = std::fs::remove_file(&script);
    anyhow::ensure!(
        status.success() && to.join(DLL_NAME).is_file(),
        "MFG Unlocker did not arrive (see above); the game runs without it"
    );
    Ok(())
}

/// `victory get-mfg`.
pub fn get() -> Result<()> {
    let to = mfg_home()?;
    let _ = std::fs::remove_file(to.join("declined"));
    fetch(&to)?;
    println!(
        "Turn it on with -MfgUnlocker, `victory run --mfg-unlocker`, or {SETTING}=1 in {}.",
        settings_file()?.display()
    );
    Ok(())
}

/// Asks once, on an RTX 20 or 30 card, whether to turn MFG Unlocker on. No is
/// the default. `true`: the user turned it on.
fn offer(card: &str) -> bool {
    let Ok(to) = mfg_home() else { return false };
    let declined = to.join("declined");
    if declined.exists() || !std::io::stdin().is_terminal() {
        return false;
    }
    println!(
        "This card ({card}) runs DLSS, but NVIDIA's DLSS frame generation only on RTX 40 and later."
    );
    println!(
        "MFG Unlocker, someone else's mod (github.com/dashdogy/MFG-Unlocker, MIT licence, about 5 MB),"
    );
    println!(
        "unlocks multi frame generation on RTX 20 and 30 cards (2x to 6x, -FrameGen). NVIDIA does not"
    );
    println!(
        "support that, and it was not tested with this game. On, it is downloaded now and loaded at"
    );
    println!(
        "every start; Backspace opens the mod's own menu. Off, frame generation stays off on this card."
    );
    print!("Turn MFG Unlocker on? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    let _ = std::fs::create_dir_all(&to);
    if !answer.trim().to_ascii_lowercase().starts_with('y') {
        let _ = std::fs::write(
            &declined,
            "asked once; -MfgUnlocker or victory get-mfg turns it on\r\n",
        );
        write_setting("0");
        println!(
            "Left off. -MfgUnlocker (or `victory get-mfg`, then the switch) turns it on later."
        );
        return false;
    }
    let _ = std::fs::remove_file(&declined);
    true
}

/// The DLL, fetched first where it is missing. `None`: not there.
fn dll() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("VICTORY_MFG_UNLOCKER_DLL")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        && path.is_file()
    {
        return Some(path);
    }
    let to = mfg_home().ok()?;
    let dll = to.join(DLL_NAME);
    if !dll.is_file() {
        println!("MFG Unlocker is on and not on this PC yet: downloading it.");
        if let Err(e) = fetch(&to) {
            println!("{e:#}");
            return None;
        }
    }
    dll.is_file().then_some(dll)
}

/// Before Streamline. `offer_ok`: this start asked for DLSS or frame
/// generation, so an RTX 20 or 30 with no choice saved yet may be asked once.
/// A saved or explicit on loads the mod either way. Nothing is loaded when
/// it is off.
pub fn prepare(offer_ok: bool) {
    let proxies = proxy_dlls(&program_dir());
    if !proxies.is_empty() {
        println!(
            "Beside this program, loaded in its place by Windows: {} (a mod, e.g. MFG Unlocker).",
            proxies.join(", ")
        );
    }
    let env = std::env::var(SETTING).ok();
    let on = match env.as_deref().map(str::trim) {
        Some("1") => {
            write_setting("1");
            true
        }
        Some(_) => {
            write_setting("0");
            false
        }
        None => match saved_setting().as_deref() {
            Some("1") => true,
            Some(_) => false,
            None if offer_ok && proxies.is_empty() => {
                match victory_hle::streamline::adapter_name() {
                    Some(card) if older_rtx(&card) && offer(&card) => {
                        write_setting("1");
                        true
                    }
                    _ => false,
                }
            }
            None => false,
        },
    };
    if !on {
        return;
    }
    let Some(dll) = dll() else { return };
    match victory_hle::streamline::load_mod("MFG Unlocker", &dll) {
        Ok(()) => println!(
            "MFG Unlocker loaded ({}). Backspace opens its menu.",
            dll.display()
        ),
        Err(code) => {
            println!("MFG Unlocker did not load (Windows error {code}): running without it.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_offered_mfg_unlocker() {
        assert!(older_rtx("NVIDIA GeForce RTX 3080 Ti"));
        assert!(older_rtx("NVIDIA GeForce RTX 2060 SUPER"));
        assert!(older_rtx("NVIDIA GeForce RTX 3050 Laptop GPU"));
        assert!(!older_rtx("NVIDIA GeForce RTX 5070"));
        assert!(!older_rtx("NVIDIA GeForce RTX 4090"));
        assert!(!older_rtx("NVIDIA GeForce GTX 1080"));
        assert!(!older_rtx("NVIDIA RTX A2000"));
        assert!(!older_rtx("AMD Radeon RX 7900 XTX"));
        assert!(!older_rtx(""));
    }

    #[test]
    fn official_frame_generation_cards() {
        use victory_hle::streamline::dlss_framegen_card as fg;
        assert!(fg("NVIDIA GeForce RTX 5070"));
        assert!(fg("NVIDIA GeForce RTX 4070 SUPER"));
        assert!(fg("NVIDIA GeForce RTX 5090 Laptop GPU"));
        assert!(!fg("NVIDIA GeForce RTX 3080 Ti"));
        assert!(!fg("NVIDIA GeForce RTX 2060"));
        assert!(!fg("NVIDIA GeForce GTX 1080"));
        assert!(!fg("AMD Radeon RX 7900 XTX"));
        assert!(!fg("Intel(R) Arc(TM) A770 Graphics"));
        assert!(!fg(""));
        assert!(fg("NVIDIA RTX PRO 4000 Blackwell SFF Edition"));
        assert!(fg("NVIDIA RTX 2000 Ada Generation"));
        assert!(fg("NVIDIA RTX 6000 Ada Generation"));
        assert!(!fg("Quadro RTX 5000"));
        assert!(!fg("NVIDIA Quadro RTX 4000"));
        assert!(!fg("NVIDIA RTX A4500"));
        assert!(!fg("NVIDIA RTX A2000 12GB"));
    }

    #[test]
    fn a_saved_choice_is_replaced_and_the_rest_stays() {
        let text = "VICTORY_MENU_DLSS=quality\r\nVICTORY_MFG_UNLOCKER=0\r\nVICTORY_MENU_FPS=60\r\n";
        let next = upsert(text, SETTING, "1");
        assert_eq!(
            setting(&next, "VICTORY_MENU_DLSS").as_deref(),
            Some("quality")
        );
        assert_eq!(setting(&next, SETTING).as_deref(), Some("1"));
        assert_eq!(setting(&next, "VICTORY_MENU_FPS").as_deref(), Some("60"));
        let again = upsert(&next, SETTING, "0");
        assert_eq!(setting(&again, SETTING).as_deref(), Some("0"));
        assert_eq!(again.matches(SETTING).count(), 1);
    }
}
