//! The owner's rule: nothing here ever changes or deletes a file of the game, whatever is put in the place of our own folder or our own files, also while connected.
//! And nothing says "connected" while the copy stands still. The "game folder" is a made-up one under the system's temp folder.
use super::engine::*;
use super::folder::{Own, NOTE};
use super::tests::Tmp;
use super::tests_net::*;
use super::{Role, Why};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A folder that looks like the game's own, and everything in it as bytes.
fn game_like(t: &Tmp) -> PathBuf {
    let real = t.dir("Frontier Developments").join("Elite Dangerous");
    fs::create_dir_all(&real).unwrap();
    for n in ["Journal.2026-01-01T000000.01.log", "Journal.2026-02-01T000000.01.log", A] { fs::write(real.join(n), b"the player's own\r\n").unwrap(); }
    fs::write(real.join("Market.json"), b"{}").unwrap();
    fs::write(real.join("Status.json"), b"{\"own\":1}").unwrap();
    fs::write(real.join("NavRoute.json"), b"{\"own\":2}").unwrap();
    real
}
fn bytes(d: &Path) -> Vec<(String, Vec<u8>)> { names(d).into_iter().map(|n| { let b = fs::read(d.join(&n)).unwrap(); (n, b) }).collect() }
fn junction(at: &Path, to: &Path) -> bool { std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success() }
fn pair_running(pc: &Pc) -> (Handle, Handle) {
    let (hs, a) = listen(&pc.screen, Role::Screen, Mode::Run);
    let hg = call(&pc.game, Role::Game, a, Mode::Run);
    until("the copy", 6000, || same(&pc.game.dir, &pc.screen.dir, A));
    (hs, hg)
}
/// For `n` ms the game writes: more of the Journal, new Status, new route, and once a new Journal.
fn play(pc: &Pc, n: u64) {
    let t = Instant::now();
    let mut i = 0;
    while t.elapsed() < ms(n) {
        i += 1;
        add(&pc.game.dir.join(if i > 10 { B } else { A }), &lines(1, i));
        fs::write(pc.game.dir.join("Status.json"), format!("{{\"from\":\"network\",\"n\":{i}}}")).unwrap();
        fs::write(pc.game.dir.join("NavRoute.json"), format!("{{\"from\":\"network\",\"r\":{i}}}")).unwrap();
        std::thread::sleep(ms(100));
    }
}
/// Either all of it is here, or it says that it is not connected, and why.
fn honest(pc: &Pc, h: &Handle) {
    let t = Instant::now();
    loop {
        let st = h.status();
        let whole = [B, "Status.json", "NavRoute.json"].iter().all(|n| same(&pc.game.dir, &pc.screen.dir, n));
        if st.phase == Phase::Connected && whole { return; }
        if matches!(st.phase, Phase::Ended(Why::Folder | Why::Disk)) { return; }
        assert!(t.elapsed() < ms(8000), "frozen: {st:?}");
        std::thread::sleep(ms(20));
    }
}

#[test]
fn a_junction_in_the_place_of_our_folder_while_connected() {
    let pc = devices(true);
    let t = Tmp::new();
    let real = game_like(&t);
    let was = bytes(&real);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    let (hs, _hg) = pair_running(&pc);
    // every way to get our folder out of the way, or the one above it
    let up = pc.screen.dir.parent().unwrap().to_path_buf();
    let _ = fs::rename(&pc.screen.dir, up.join("away"));
    let _ = fs::rename(&up, up.with_file_name("up-away"));
    let _ = fs::remove_dir_all(&pc.screen.dir);
    let linked = junction(&pc.screen.dir, &real);
    play(&pc, 2500);
    assert_eq!(bytes(&real), was, "the game's folder behind the link");
    assert!(!linked, "our folder could be taken away while it is in use");
    honest(&pc, &hs);
    drop(hs);
    let _ = fs::remove_dir(&pc.screen.dir);
}

#[test]
fn a_junction_that_is_there_before_the_start() {
    let pc = devices(true);
    let t = Tmp::new();
    let real = game_like(&t);
    // the worst one: the folder behind the link has our note in it, and the app does not know that it is the game's
    fs::write(real.join(NOTE), "x").unwrap();
    fs::remove_file(real.join("Market.json")).unwrap();
    let was = bytes(&real);
    fs::create_dir_all(pc.screen.dir.parent().unwrap()).unwrap();
    assert!(junction(&pc.screen.dir, &real));
    let mut c = cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Run);
    c.game_folders = vec![];
    assert_eq!(start(c).err(), Some(Why::Folder));
    assert_eq!(bytes(&real), was);
    fs::remove_dir(&pc.screen.dir).unwrap();
}

#[test]
fn a_hard_link_under_one_of_our_names() {
    for name in [A, B, "Status.json", "NavRoute.json", "Status.json.tmp", NOTE] {
        for while_connected in [false, true] {
            let pc = devices(true);
            let t = Tmp::new();
            let real = game_like(&t);
            if !real.join(name).exists() { fs::write(real.join(name), lines(3, 7)).unwrap(); }
            let was = bytes(&real);
            fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
            if !while_connected {
                drop(Own::open(&pc.screen.dir, &[]).unwrap());
                let _ = fs::remove_file(pc.screen.dir.join(name));
                fs::hard_link(real.join(name), pc.screen.dir.join(name)).unwrap();
                assert_eq!(start(cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Run)).err(), Some(Why::Folder), "{name}");
            } else {
                let (hs, _hg) = pair_running(&pc);
                let gone = !pc.screen.dir.join(name).exists() || fs::remove_file(pc.screen.dir.join(name)).is_ok();
                if gone { fs::hard_link(real.join(name), pc.screen.dir.join(name)).unwrap(); }
                play(&pc, 1500);
                honest(&pc, &hs);
            }
            assert_eq!(bytes(&real), was, "{name}, while connected: {while_connected}");
        }
    }
}

#[test]
fn a_file_link_under_one_of_our_names() {
    for name in [A, B, "Status.json", "NavRoute.json.tmp"] {
        let pc = devices(true);
        let t = Tmp::new();
        let real = game_like(&t);
        let was = bytes(&real);
        fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
        let to = real.join(if name.ends_with(".log") { A } else { "Status.json" });
        drop(Own::open(&pc.screen.dir, &[]).unwrap());
        if std::os::windows::fs::symlink_file(&to, pc.screen.dir.join(name)).is_err() { println!("SKIP: this account may not make file links"); return; }
        assert_eq!(start(cfg(&pc.screen, Role::Screen, Side::Listen(at(HERE)), Mode::Run)).err(), Some(Why::Folder), "{name}");
        fs::remove_file(pc.screen.dir.join(name)).unwrap();
        let (hs, _hg) = pair_running(&pc);
        if !pc.screen.dir.join(name).exists() || fs::remove_file(pc.screen.dir.join(name)).is_ok() { let _ = std::os::windows::fs::symlink_file(&to, pc.screen.dir.join(name)); }
        play(&pc, 1500);
        honest(&pc, &hs);
        assert_eq!(bytes(&real), was, "{name}");
    }
}

#[test]
fn our_folder_or_its_files_deleted_while_connected() {
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    fs::write(pc.game.dir.join("Status.json"), b"{\"f\":1}").unwrap();
    let (hs, _hg) = pair_running(&pc);
    until("the status", 3000, || same(&pc.game.dir, &pc.screen.dir, "Status.json"));
    // as Explorer does it: file by file, whatever can go
    for n in names(&pc.screen.dir) { let _ = fs::remove_file(pc.screen.dir.join(n)); }
    let _ = fs::remove_dir_all(&pc.screen.dir);
    // the game writes nothing new, the small files are there again all the same
    until("built again without news", 6000, || same(&pc.game.dir, &pc.screen.dir, "Status.json") && same(&pc.game.dir, &pc.screen.dir, A));
    play(&pc, 1500);
    honest(&pc, &hs);
}

#[test]
fn a_file_that_cannot_be_written_ends_it_with_the_reason() {
    use std::os::windows::fs::OpenOptionsExt;
    let pc = devices(true);
    fs::write(pc.game.dir.join(A), lines(50, 0)).unwrap();
    fs::write(pc.game.dir.join("Status.json"), b"{\"f\":1}").unwrap();
    let (hs, _hg) = pair_running(&pc);
    until("the status", 3000, || same(&pc.game.dir, &pc.screen.dir, "Status.json"));
    // somebody holds Status.json so that nobody may write or replace it (a full disk looks the same from here)
    let hold = fs::OpenOptions::new().read(true).share_mode(1).open(pc.screen.dir.join("Status.json")).unwrap();
    fs::write(pc.game.dir.join("Status.json"), b"{\"f\":2}").unwrap();
    until_st(&hs, "the reason", |s| s.phase == Phase::Ended(Why::Disk));
    drop(hold);
}
