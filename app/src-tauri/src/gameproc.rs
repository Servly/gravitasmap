//! Is the game running, and where is its program? The only place that asks Windows about running programs (28 Dec 2026, instead of the crate sysinfo).
//! The names come from one snapshot of Windows's own process list: no program is opened for that. Only the path of the game's exe (Local Instance finds
//! the Logs folder beside it) needs one look at the game itself, with the smallest right Windows has for it (PROCESS_QUERY_LIMITED_INFORMATION: the path of
//! its file and its times, never its memory). Nothing stays open between two looks.
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows::core::{Owned, PWSTR};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

const GAME: &str = "EliteDangerous64.exe";

/// Is the game running now? (main.rs asks about every 5 s)
pub fn running() -> bool { !pids_of(GAME).is_empty() }

/// The full path of the running game's exe, one per copy that runs (none: it does not run, or Windows does not tell).
pub fn exe_paths() -> Vec<PathBuf> { paths_of(GAME) }

/// The process ids of every program with exactly this file name (upper or lower case), in the order Windows lists them. Empty also when Windows gives no list.
pub fn pids_of(name: &str) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let snap = Owned::new(snap); // (closed when this function ends)
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(*snap, &mut e).is_ok();
        while more {
            if same_name(&e.szExeFile, name) { out.push(e.th32ProcessID); }
            more = Process32NextW(*snap, &mut e).is_ok();
        }
    }
    out
}

pub fn paths_of(name: &str) -> Vec<PathBuf> { pids_of(name).into_iter().filter_map(path_of).collect() }

/// The path of one program's exe. None when it has just ended or Windows refuses (a program of another user).
fn path_of(pid: u32) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768]; // (the longest path Windows knows)
    let mut len = buf.len() as u32;
    unsafe {
        let h = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        QueryFullProcessImageNameW(*h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()?;
    }
    Some(PathBuf::from(OsString::from_wide(buf.get(..len as usize)?)))
}

/// `entry`: a name as Windows writes it, ended by a zero.
fn same_name(entry: &[u16], name: &str) -> bool {
    let low = |c: u16| if (b'A' as u16..=b'Z' as u16).contains(&c) { c + 32 } else { c };
    entry.iter().copied().take_while(|c| *c != 0).map(low).eq(name.encode_utf16().map(low))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(s: &str) -> [u16; 260] {
        let mut b = [0u16; 260];
        for (i, c) in s.encode_utf16().enumerate() { b[i] = c; }
        b
    }

    #[test]
    fn only_exactly_this_name_counts() {
        for s in ["EliteDangerous64.exe", "ELITEDANGEROUS64.EXE", "elitedangerous64.exe"] { assert!(same_name(&entry(s), GAME), "{s}"); }
        for s in ["", "EliteDangerous64", "EliteDangerous64.ex", "EliteDangerous64.exe2", "EliteDangerous64.exe.exe", "EliteDangerous32.exe", "MyEliteDangerous64.exe",
                  "EliteDangerous64 .exe", "EliteDangerous64.exe ", "EDLaunch.exe", "Elit\u{0117}Dangerous64.exe"] { assert!(!same_name(&entry(s), GAME), "{s}"); }
        assert!(same_name(&[b'a' as u16, b'b' as u16], "AB")); // (no zero at the end of a full buffer)
        // what stands behind the zero (the last, longer name) is not read
        let mut e = entry("EliteDangerous64.exe");
        e[21] = b'x' as u16;
        assert!(same_name(&e, GAME));
    }

    #[test]
    fn it_finds_this_program_and_its_path() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_string_lossy().to_string();
        assert!(pids_of(&name).contains(&std::process::id()));
        assert!(pids_of(&name.to_uppercase()).contains(&std::process::id()));
        assert!(paths_of(&name).iter().any(|p| p == &me), "{:?} is not in {:?}", me, paths_of(&name));
        assert!(pids_of("no program has this name.exe").is_empty());
        assert!(paths_of("no program has this name.exe").is_empty());
    }

    #[test]
    fn a_look_leaves_nothing_open() {
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
        let open = || { let mut n = 0u32; unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut n).unwrap(); } n };
        let name = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
        paths_of(&name);
        let before = open();
        for _ in 0..500 { assert!(!paths_of(&name).is_empty()); }
        assert!(open() < before + 450, "{} open now, {before} before", open()); // (other tests run beside this one and open some of their own; a look that leaves one open would make 500)
    }
}
