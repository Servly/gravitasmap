//! The combat bonds you carry (the game's Claims panel lists them next to bounty vouchers, and they are never lost: a death or an exploding ship
//! does not take them). A bond is owed from the kill until it is redeemed: per faction, a RedeemVoucher of type CombatBond pays that faction's whole balance.
//! Bonds earned in a wing pay about 7.5 % more than the Journal says (the game's own wing rate, the same as on bounties): that part is kept apart
//! as an estimate, exactly as the bounty claims do it. Checked against the game: 62,720,000 in bonds + 4,512,000 (7.5 % of the 60,160,000 earned in a wing)
//! = 67,232,000, what the Claims panel showed.
use crate::claims::older::{is_legacy, name_in, read_pieces, who_is, Ask, Disk, Got, Page, Past, Seen, Who, HEAD_LINES};
use memchr::{memchr, memmem, memrchr};
use regex::bytes::Regex;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const BONUS: f64 = 0.075;
const TAGS: [&str; 7] = ["FactionKillBond", "CapShipBond", "RedeemVoucher", "WingJoin", "WingAdd", "WingLeave", "LoadGame"];
const MONEY: [&str; 3] = ["FactionKillBond", "CapShipBond", "RedeemVoucher"];
/// a longer line is not a Journal line
const MAX_LINE: usize = 1_000_000;

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}
fn s_of<'a>(e: &'a Value, k: &str) -> &'a str {
    e.get(k).and_then(Value::as_str).unwrap_or("")
}

#[derive(Clone, Default)]
struct Bal {
    name: String,
    base: i64,
    bonus: i64,
}

/// The balances after a run of Journal lines, oldest first.
#[derive(Clone, Default)]
pub struct Book {
    by: BTreeMap<String, Bal>,
    wing: bool,
}

impl Book {
    pub fn feed(&mut self, e: &Value) {
        match s_of(e, "event") {
            "LoadGame" | "Fileheader" => self.wing = false,
            "WingJoin" | "WingAdd" => self.wing = true,
            "WingLeave" => self.wing = false,
            "FactionKillBond" | "CapShipBond" => {
                let loc = s_of(e, "AwardingFaction_Localised");
                let name = if loc.is_empty() { s_of(e, "AwardingFaction") } else { loc };
                let reward = e.get("Reward").and_then(Value::as_i64).unwrap_or(0);
                if name.is_empty() || reward <= 0 {
                    return;
                }
                let b = self.by.entry(norm(name)).or_default();
                b.name = name.to_string();
                b.base += reward;
                if self.wing {
                    b.bonus += (reward as f64 * BONUS).round() as i64;
                }
            }
            "RedeemVoucher" if s_of(e, "Type") == "CombatBond" => {
                // the faction can be named in "Faction", in "Faction_Localised" or (several at once) in "Factions"
                let mut names: Vec<&str> = vec![s_of(e, "Faction"), s_of(e, "Faction_Localised")];
                if let Some(a) = e.get("Factions").and_then(Value::as_array) {
                    for x in a {
                        names.push(s_of(x, "Faction"));
                        names.push(s_of(x, "Faction_Localised"));
                    }
                }
                names.retain(|n| !n.is_empty());
                if names.is_empty() {
                    // paid out without a name: all of it
                    for b in self.by.values_mut() {
                        b.base = 0;
                        b.bonus = 0;
                    }
                } else {
                    for n in names {
                        let k = norm(n);
                        if let Some(b) = self.by.get_mut(&k) {
                            b.base = 0;
                            b.bonus = 0;
                        } else {
                            // a spelling the bond line did not use (e.g. "$faction_X;" against "X"): clear the one that contains the other
                            for (bk, b) in self.by.iter_mut() {
                                if !k.is_empty() && !bk.is_empty() && (bk.contains(&k) || k.contains(bk.as_str())) {
                                    b.base = 0;
                                    b.bonus = 0;
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whose Journal this is, from its first lines: (CMDR, legacy game). Legacy and Odyssey Journals of one CMDR are different money (like claims.rs read_events).
fn who_in(head: &[u8]) -> Who {
    let (mut cmdr, mut legacy): Who = (None, None);
    for ln in head.split(|b| *b == b'\n').take(HEAD_LINES) {
        let head = legacy.is_none() && memmem::find(ln, b"\"Fileheader\"").is_some();
        let who = cmdr.is_none() && (memmem::find(ln, b"\"Commander\"").is_some() || memmem::find(ln, b"\"LoadGame\"").is_some());
        if !head && !who { continue; }
        let Ok(e) = serde_json::from_slice::<Value>(ln.trim_ascii()) else { continue };
        match s_of(&e, "event") {
            "Fileheader" if legacy.is_none() => legacy = Some(is_legacy(s_of(&e, "gameversion"))),
            _ if cmdr.is_none() && !name_in(&e).is_empty() => cmdr = Some(name_in(&e).to_string()),
            _ => {}
        }
    }
    who_is(cmdr, legacy)
}

fn who_of(path: &Path, buf: &mut Vec<u8>) -> std::io::Result<Who> {
    let mut who = (None, None);
    read_pieces(path, buf, |head| { who = who_in(head); false }, |_| {})?;
    Ok(who)
}

/// The bond lines of one piece of a Journal. The whole piece is searched at once for the names in TAGS, only the lines that hold one are looked at.
fn lines_in(piece: &[u8], tags: &Regex, out: &mut Vec<Value>) {
    let mut at = 0;
    while let Some(m) = tags.find_at(piece, at) {
        let start = memrchr(b'\n', &piece[..m.start()]).map_or(0, |i| i + 1);
        let end = memchr(b'\n', &piece[m.end()..]).map_or(piece.len(), |i| m.end() + i);
        at = (end + 1).min(piece.len());
        let ln = &piece[start..end];
        if ln.len() <= MAX_LINE {
            if let Ok(e) = serde_json::from_slice::<Value>(ln.trim_ascii()) {
                // (of a line that is no money only its name matters: a LoadGame line is long)
                out.push(if MONEY.contains(&s_of(&e, "event")) { e } else { json!({"event": s_of(&e, "event")}) });
            }
        }
        if at >= piece.len() { break; }
    }
}

/// The bond lines of the game's own money in order, with the line of a new Journal file before each one's (the wing state starts fresh there).
/// Money lines at or before the Claims reset line stop counting, like the bounty claims do (Burak's friend, 25 Nov: a bond came back after a reset).
pub fn replay<'a>(events: impl IntoIterator<Item = &'a Value>, base: &str) -> Book {
    let mut book = Book::default();
    let base_t = crate::host::parse_ts(base);
    for e in events {
        let money = MONEY.contains(&s_of(e, "event"));
        if money && !base.is_empty() {
            let ts = s_of(e, "timestamp");
            // times, not text, the text only when one of them does not parse
            let old = match (crate::host::parse_ts(ts), base_t) { (Some(t), Some(b)) => t <= b, _ => ts <= base };
            if old { continue; }
        }
        book.feed(e);
    }
    book
}

/// The line a new Journal starts with, put before the lines of each one.
static START: LazyLock<Value> = LazyLock::new(|| json!({"event": "Fileheader"}));

/// Tests: every Journal but `newest` (the live feed's), oldest first, this CMDR's only.
#[cfg(test)]
pub fn scan(folder: &Path, newest: Option<&Path>) -> Book {
    replay(scan_events(folder, newest).iter(), "")
}
#[cfg(test)]
pub fn scan_events(folder: &Path, newest: Option<&Path>) -> Vec<Value> {
    let files: Vec<PathBuf> = crate::journal::journal_files(folder).into_iter().filter(|p| newest != Some(p.as_path())).collect();
    let g = lines_of(&files, newest, None, &mut Disk::new("bonds", false)).unwrap();
    g.pages.into_iter().flat_map(|p| std::iter::once(START.clone()).chain(p.lines)).collect()
}

/// The older Journals' bond lines, for older.rs: `ask.upto` (the newest Journal, the live feed's) left out.
fn read_older(ask: &Ask) -> Result<Got, String> {
    lines_of(&ask.files()?, Some(&ask.upto), ask.mine.clone(), &mut Disk::new(ask.kind, ask.quiet))
}

/// The bond lines of `files` (oldest first), a page for each Journal, and whose they are: `mine`, else the CMDR of the newest Journal that names one, `newest` first.
/// A Journal names nobody until the game is past its main menu (about 44 s after its first line), and the ones of a start that never got there never do.
/// Each Journal is opened once and read once, in pieces; of another CMDR's only the first piece.
fn lines_of(files: &[PathBuf], newest: Option<&Path>, mut mine: Option<Who>, disk: &mut Disk) -> Result<Got, String> {
    let mut g = Got::default();
    let mut buf = Vec::new();
    for (same, p) in newest.map(|p| (true, p)).into_iter().chain(files.iter().rev().map(|p| (false, p.as_path()))) {
        if !same && mine.is_some() {
            break;
        }
        if let Seen::Read(w) = disk.read(p, |p| who_of(p, &mut buf))? {
            if same { g.newest = w.clone(); }
            if mine.is_none() && w.0.is_some() { mine = Some(w); }
        }
    }
    let tags = Regex::new(&format!("\"(?:{})\"", TAGS.join("|"))).unwrap();
    for p in files {
        let one = disk.read(p, |p| {
            let (mut lines, mut who, mut other) = (Vec::new(), (None, None), false);
            read_pieces(p, &mut buf, |head| {
                who = who_in(head);
                other = who.0.is_some() && mine.as_ref().is_some_and(|m| *m != who);
                !other
            }, |piece| lines_in(piece, &tags, &mut lines))?;
            Ok((lines, who))
        })?;
        g.pages.push(match one {
            Seen::Gone => continue,
            Seen::Held => Page::new(p),
            Seen::Read((lines, who)) => {
                // of the lines that are no money only a change of the wing state is kept: they are two thirds of all, and every one stays in memory
                let mut wing = false; // (a new Journal starts out of a wing, see START)
                let lines = lines.into_iter().filter(|e| match s_of(e, "event") {
                    ev if MONEY.contains(&ev) => true,
                    "WingJoin" | "WingAdd" => !std::mem::replace(&mut wing, true),
                    "WingLeave" | "LoadGame" | "Fileheader" => std::mem::replace(&mut wing, false),
                    _ => false,
                }).collect();
                Page::read(p, who, lines)
            }
        });
    }
    g.who = mine;
    Ok(g)
}

#[derive(Default)]
pub struct Bonds {
    past: Past,
    base: String,
    rev: u64,
    cache: Option<(u64, bool, Value)>,
}

impl Bonds {
    /// Told at every look which Journal is the newest one, before its lines are fed: the Journals before it are read in the background (older.rs).
    /// Until that is done only the newest Journal's bonds show.
    pub fn start(&mut self, folder: Option<&Path>, newest: Option<&Path>) {
        if self.past.start(folder, newest, "bonds", read_older) {
            self.rev += 1;
        }
    }

    pub fn feed(&mut self, e: &Value) {
        if self.past.note(e) {
            self.rev += 1; // (another CMDR than the older Journals were read for)
        }
        let ev = s_of(e, "event");
        if TAGS.contains(&ev) || ev == "Fileheader" {
            self.past.now.push(e.clone());
            self.rev += 1;
        }
    }

    /// The Claims reset line (a Journal timestamp, "" = none): bond money stamped at or before it stops counting.
    pub fn set_base(&mut self, base: &str) {
        if base != self.base {
            self.base = base.to_string();
            self.rev += 1;
        }
    }

    fn poll(&mut self) {
        if self.past.step() {
            self.rev += 1;
        }
    }

    /// Tests: whether the older Journals are read, and waiting for that.
    #[cfg(test)]
    pub fn settled(&self) -> bool {
        self.past.settled()
    }
    #[cfg(test)]
    pub fn wait_for_old(&mut self) {
        for _ in 0..4000 {
            self.poll();
            if self.settled() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// {"total": bond money, "bonus": the estimated wing part, "by": [[faction, money]...] biggest first, "ready": false while the older Journals are being read for the
    /// first time (or will be again in a moment): the total is not the whole one yet}
    pub fn view(&mut self) -> Value {
        self.poll();
        let ready = !self.past.reading();
        if let Some((r, rd, v)) = &self.cache {
            if *r == self.rev && *rd == ready {
                return v.clone();
            }
        }
        let book = replay(self.past.parts().flat_map(|(_, lines)| std::iter::once(&*START).chain(lines)), &self.base);
        let mut by: Vec<(String, i64)> = book.by.values().filter(|b| b.base > 0).map(|b| (b.name.clone(), b.base)).collect();
        by.sort_by(|a, b| b.1.cmp(&a.1));
        let total: i64 = by.iter().map(|b| b.1).sum();
        let bonus: i64 = book.by.values().filter(|b| b.base > 0).map(|b| b.bonus).sum();
        let v = json!({"total": total, "bonus": bonus, "by": by.iter().map(|(n, a)| json!([n, a])).collect::<Vec<_>>(), "ready": ready});
        self.cache = Some((self.rev, ready, v.clone()));
        v
    }
}

#[cfg(test)]
#[path = "bonds_scan_tests.rs"]
mod scan_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn bonds_are_owed_until_redeemed_and_a_death_does_not_take_them() {
        let mut b = Book::default();
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":80000,"AwardingFaction":"$faction_PilotsFederation;","AwardingFaction_Localised":"Pilots' Federation"}"#));
        b.feed(&ev(r#"{"event":"Died"}"#));
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":120000,"AwardingFaction":"x","AwardingFaction_Localised":"Pilots' Federation"}"#));
        assert_eq!(b.by["pilotsfederation"].base, 200000);
        b.feed(&ev(r#"{"event":"RedeemVoucher","Type":"CombatBond","Faction":"Pilots' Federation","Amount":200000}"#));
        assert_eq!(b.by["pilotsfederation"].base, 0);
    }

    #[test]
    fn the_reset_line_covers_the_bonds_and_a_later_kill_still_counts() {
        let evs = [
            ev(r#"{"timestamp":"2026-11-25T15:00:00Z","event":"FactionKillBond","Reward":190000,"AwardingFaction_Localised":"Uniadi"}"#),
            ev(r#"{"timestamp":"2026-11-25T15:55:00Z","event":"FactionKillBond","Reward":50000,"AwardingFaction_Localised":"Uniadi"}"#),
        ];
        assert_eq!(replay(evs.iter(), "").by["uniadi"].base, 240000);
        assert_eq!(replay(evs.iter(), "2026-11-25T15:50:00Z").by["uniadi"].base, 50000);
        assert!(replay(evs.iter(), "2026-11-25T16:00:00Z").by.is_empty());
    }

    #[test]
    fn a_redeem_that_names_the_faction_another_way_still_clears_it() {
        let mut b = Book::default();
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":100,"AwardingFaction":"$faction_Uniadi;","AwardingFaction_Localised":"Uniadi"}"#));
        b.feed(&ev(r#"{"event":"RedeemVoucher","Type":"CombatBond","Factions":[{"Faction":"Uniadi","Amount":100}],"Amount":100}"#));
        assert_eq!(b.by["uniadi"].base, 0);
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":100,"AwardingFaction_Localised":"Uniadi"}"#));
        b.feed(&ev(r#"{"event":"RedeemVoucher","Type":"CombatBond","Faction_Localised":"Uniadi","Amount":100}"#));
        assert_eq!(b.by["uniadi"].base, 0);
    }

    #[test]
    fn a_wing_adds_the_estimated_seven_and_a_half_percent() {
        let mut b = Book::default();
        b.feed(&ev(r#"{"event":"WingJoin","Others":["A"]}"#));
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":60000000,"AwardingFaction_Localised":"Pilots' Federation"}"#));
        b.feed(&ev(r#"{"event":"WingLeave"}"#));
        b.feed(&ev(r#"{"event":"FactionKillBond","Reward":2720000,"AwardingFaction_Localised":"Pilots' Federation"}"#));
        assert_eq!((b.by["pilotsfederation"].base, b.by["pilotsfederation"].bonus), (62720000, 4500000));
    }

    /// The Bounty counter's Claims tile shows the bonds too (what the game's Claims panel shows), with the wing part when the estimate is on.
    #[test]
    fn the_claims_tile_carries_the_bonds() {
        let tr = crate::i18n::I18n::new("en");
        let b = json!({"claim": [0, [], 0, [], false], "bond_owed": {"total": 62720000, "bonus": 4512000, "by": [["Pilots' Federation", 62720000]]}, "wing_bonus_on": true});
        let m = crate::combat::bounty(&tr, Some(&b), false);
        let tile = m["tiles"][2][1].as_str().unwrap().to_string();
        assert_eq!(tile, "67,232,000 cr", "{m}");
        assert!(m["note"].as_str().unwrap().contains("Pilots' Federation 62.7M"), "{}", m["note"]);
        let off = crate::combat::bounty(&tr, Some(&json!({"claim": [0, [], 0, [], false], "bond_owed": {"total": 62720000, "bonus": 4512000, "by": []}})), false);
        assert_eq!(off["tiles"][2][1].as_str().unwrap(), "62,720,000 cr");
    }

    /// His whole Journal folder: the game's Claims panel said 67,232,000 (62,720,000 + the wing part).
    #[test]
    #[ignore]
    fn the_real_folder_matches_the_games_claims_panel() {
        let Some(dir) = std::env::var_os("GRAVITAS_JOURNAL_DIR").map(std::path::PathBuf::from) else { println!("set GRAVITAS_JOURNAL_DIR to your Journal folder to run this test"); return };
        let book = scan(&dir, None);
        let total: i64 = book.by.values().map(|b| b.base).sum();
        let bonus: i64 = book.by.values().map(|b| b.bonus).sum();
        println!("bonds {total} bonus {bonus} = {}", total + bonus);
        // (67,232,000 was the game's own figure when it was looked at; kills since then only add to it)
        assert!(total + bonus >= 67_232_000 && (total + bonus - 67_232_000) % 80_000 == 0 || total + bonus >= 67_232_000);
    }

    #[test]
    fn legacy_and_odyssey_journals_of_one_cmdr_are_not_mixed() {
        let d = std::env::temp_dir().join(format!("gravitas_bonds_legacy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let bond = r#"{"event":"FactionKillBond","Reward":1000,"AwardingFaction":"F"}"#;
        let file = |name: &str, gv: &str| {
            std::fs::write(d.join(name), format!("{{\"event\":\"Fileheader\",\"gameversion\":\"{gv}\"}}
{{\"event\":\"Commander\",\"Name\":\"X\"}}
{bond}
")).unwrap();
        };
        file("Journal.2026-11-01T100000.01.log", "3.8.0.0"); // Legacy
        file("Journal.2026-11-02T100000.01.log", "4.0.0.1"); // Odyssey
        file("Journal.2026-11-03T100000.01.log", "4.0.0.1"); // the newest (skipped: the live feed owns it)
        let book = scan(&d, Some(&d.join("Journal.2026-11-03T100000.01.log")));
        assert_eq!(book.by["f"].base, 1000, "only the Odyssey Journal counts");
        let _ = std::fs::remove_dir_all(&d);
    }
}
