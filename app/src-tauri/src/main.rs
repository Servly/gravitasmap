#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod devenv;
mod webview_check;
mod feedback;
mod appprefs;
mod card;
#[allow(dead_code)]
mod bonds;
mod thargoid;
mod thargoid_rec;
mod dbnames;
mod inputs;
mod debrief;
mod dbrules;
mod dbcard;
mod dbview;
mod pvp;
mod lookout;
mod pvpstore;
mod pvpsync;
#[cfg(test)]
mod pvpdemo;
mod claims;
#[allow(dead_code)]
mod combat;
#[allow(dead_code)]
mod i18n;
#[allow(dead_code)]
mod counter;
#[allow(dead_code)]
mod engine;
#[allow(dead_code)]
mod host;
mod hud;
#[allow(dead_code)]
mod pyval;
mod journal;
mod overlay;
mod splash;
mod live;
mod menu;
mod updater;
mod store;
mod focus;
mod history;
mod reporttext;
mod settings_io;
mod profiles;
mod rawmouse;
mod hotkeys;
mod mapcap;
mod guard;
mod drift;
mod jlib;
mod logbook;
mod calm;
mod mapfeed;
mod pairing;
mod visits;
mod bgs;
mod mapwin;
mod controls;
mod panelkeys;
mod slingshot;
mod waypoints;
mod warnsound;
mod gameproc;
mod mining;
mod g2g;
mod second;

use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager, State};

type Shared = Arc<Mutex<journal::State>>;

const POLL: Duration = Duration::from_millis(50);
const SECOND_EVERY: u32 = 10; // Second Screen is looked after twice a second, when it is on
const PROCESS_EVERY: u32 = 100; // the game's process is looked for about every 5 s (100 polls)

#[tauri::command]
fn get_state(state: State<Shared>) -> journal::State {
    state.lock().map(|s| s.clone()).unwrap_or_default()
}

#[tauri::command]
fn overlay_info(ov: State<overlay::Overlay>) -> overlay::Info {
    ov.info()
}

#[tauri::command]
fn overlay_set_test(on: bool, ov: State<overlay::Overlay>) {
    ov.set_test(on);
}

#[tauri::command]
fn overlay_set_hover_hide(on: bool, ov: State<overlay::Overlay>, app: tauri::AppHandle) {
    ov.set_hover_hide(on);
    live::HOVER_HIDE.store(on, std::sync::atomic::Ordering::Relaxed);
    save_setting(&app, "hover_hide", on);
}

/// Past combats: the list (newest first), one report in full, show it on the game, delete (with undo).
#[tauri::command]
fn past_list(lang: String) -> Vec<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let h = history::HISTORY.lock().ok();
    h.as_deref().and_then(|h| h.as_ref()).map(|h| h.items.iter().map(|v| {
        let ep = v.get("ep").cloned().unwrap_or_default();
        let place = combat::where_of(v);
        let place = if place.is_empty() { pyval::str_or_empty(ep.get("sys")) } else { place };
        serde_json::json!({
            "t0": ep.get("t0"),
            "fav": history::fav_of(v),
            "line": format!("{} · {} {} · {} cr", place, pyval::py_str(&combat::getd(&ep, "n", serde_json::json!(0))), tr.t0("tile.kills").to_lowercase(), pyval::num(ep.get("cr"))),
        })
    }).collect()).map(favs_first).unwrap_or_default()
}

/// The favourites go first in a list (the order inside each group stays: newest first).
fn favs_first(mut a: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    a.sort_by_key(|x| !x["fav"].as_bool().unwrap_or(false));
    a
}

#[tauri::command]
fn past_fav(t0: serde_json::Value, on: bool) -> bool {
    history::HISTORY.lock().ok().and_then(|mut h| h.as_mut().map(|h| h.set_fav(&t0, on))).unwrap_or(false)
}

/// DEBRIEF: the records kept (debriefs.json): the list, one record read for the page, shown in the game, deleted (with Undo), starred.
#[tauri::command]
fn db_list(lang: String) -> Vec<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let h = history::DHIST.lock().ok();
    favs_first(h.as_deref().and_then(|h| h.as_ref()).map(|h| h.items.iter().map(|v| serde_json::json!({
        "t0": v["ep"]["t0"], "fav": history::fav_of(v), "line": dbview::line_of(&tr, v)})).collect()).unwrap_or_default())
}

#[tauri::command]
fn db_get(t0: serde_json::Value, lang: String) -> Option<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let h = history::DHIST.lock().ok()?;
    let v = h.as_ref()?.items.iter().find(|v| v["ep"]["t0"] == t0)?;
    dbview::view_of(&tr, v, live::DEBRIEF_RULES.load(std::sync::atomic::Ordering::Relaxed))
}

#[tauri::command]
fn db_show(t0: serde_json::Value) {
    if let Some(v) = history::DHIST.lock().ok().and_then(|h| h.as_ref().and_then(|h| h.items.iter().find(|v| v["ep"]["t0"] == t0).cloned())) {
        if let Ok(mut s) = history::DSHOW.lock() { *s = Some(v); }
    }
}

#[tauri::command]
fn db_delete(t0: serde_json::Value) -> bool {
    let got = history::DHIST.lock().ok().and_then(|mut h| h.as_mut().and_then(|h| h.delete(&t0)));
    let ok = got.is_some();
    if let Ok(mut u) = history::DUNDO.lock() { *u = got; }
    ok
}

#[tauri::command]
fn db_undo() {
    let got = history::DUNDO.lock().ok().and_then(|mut u| u.take());
    if let (Some((i, v)), Ok(mut h)) = (got, history::DHIST.lock()) {
        if let Some(h) = h.as_mut() { h.put_back(i, v); }
    }
}

#[tauri::command]
fn db_fav(t0: serde_json::Value, on: bool) -> bool {
    history::DHIST.lock().ok().and_then(|mut h| h.as_mut().map(|h| h.set_fav(&t0, on))).unwrap_or(false)
}

/// PVP mode: the fight files in the app's pvp folder, one read for the page, and the folder opened in Explorer.
#[tauri::command(async)]
fn pvp_list() -> Vec<serde_json::Value> { pvpstore::list() }

#[tauri::command(async)]
fn pvp_get(name: String, lang: String) -> Option<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let f = pvpstore::read(&name)?;
    let mut view = dbview::view_of(&tr, &f["rec"], live::DEBRIEF_RULES.load(std::sync::atomic::Ordering::Relaxed))?;
    view["pvp"] = serde_json::json!({"me": f["me"], "opp": f["opponent"]["name"], "seen": f["opponent"]["seen"], "no": f["no"], "result": f["result"], "build": f.get("build").is_some(), "anchors": f["anchors"], "name": name});
    Some(view)
}

/// PVP: one of your saved files as text (to pair it with the other commander's), the fights of two sets of files that are the same fight, and two fights as one view.
#[tauri::command(async)]
fn pvp_text(name: String) -> Option<String> { pvpstore::text(&name) }

#[tauri::command(async)]
fn pvp_pairs(mine: Vec<String>, theirs: Vec<String>) -> serde_json::Value { pvpsync::pairs_json(&mine, &theirs) }

#[tauri::command(async)]
fn pvp_pair_get(a: String, b: String, nudge: f64, lang: String) -> Option<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let (fa, fb) = (pvpsync::parse(&a)?, pvpsync::parse(&b)?);
    pvpsync::pair_view(&tr, &fa, &fb, nudge.clamp(-120.0, 120.0), live::DEBRIEF_RULES.load(std::sync::atomic::Ordering::Relaxed))
}

#[tauri::command]
fn pvp_folder() -> bool {
    let Some(d) = pvpstore::dir() else { return false };
    let _ = std::fs::create_dir_all(&d);
    // the full path (never a name that a folder next to the app could answer to)
    let sys = std::env::var_os("SystemRoot").filter(|s| !s.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    appprefs::launch(std::process::Command::new(sys.join("explorer.exe")).arg(&d)).is_ok()
}

/// The diagnostic report (About page): counts of what the game wrote that this version does not know, as plain text. In memory only, nothing is sent:
/// the page puts the text on the clipboard when the player asks for it.
#[tauri::command(async)]
fn diagnostic_report() -> String {
    drift::report_text(env!("CARGO_PKG_VERSION"), drift::game_info())
}

/// Feedback (About page): sends one message, only when the player presses Send (see feedback.rs for exactly what goes). The reply is the report id or a short reason.
#[tauri::command(async)]
fn send_feedback(args: serde_json::Value) -> Result<String, String> {
    let diag = args.get("diag").and_then(|v| v.as_bool()).unwrap_or(false).then(diagnostic_report);
    let body = feedback::body(&args, env!("CARGO_PKG_VERSION"), diag)?;
    feedback::send(&body, env!("CARGO_PKG_VERSION"))
}

/// Settings page: what the extras are now set to. autostart.supported is false in the Store build (the Store has its own way to start an app).
#[tauri::command(async)]
fn prefs_get() -> serde_json::Value {
    serde_json::json!({
        "autostart": { "supported": false, "on": false },   // start with Windows was removed from every build (4 Dec 2026)
        "minimize_to_tray": appprefs::minimize_to_tray(),
        "close_to_tray": appprefs::close_to_tray(),
        "folders": appprefs::folders(),
    })
}

/// The colour theme of the app window and the menu (themes.js): the saved one, or null for the default.
#[tauri::command]
fn theme_get() -> serde_json::Value { appprefs::theme_get() }
#[tauri::command]
fn theme_set(value: serde_json::Value) -> bool { appprefs::theme_set(&value) }

/// Start with Windows was removed (4 Dec 2026): turning it on is refused, turning it off deletes an old entry. Kept so an old page script does not fail.
#[tauri::command(async)]
fn autostart_set(on: bool) -> bool { if on { false } else { appprefs::autostart_remove() } }

/// The two tray switches (nothing else can be set through here).
#[tauri::command]
fn tray_pref_set(name: String, on: bool) -> bool {
    match name.as_str() {
        "minimize_to_tray" | "close_to_tray" => { store::set(&[(name.as_str(), serde_json::json!(on))]); true }
        _ => false,
    }
}

/// Saves the settings as a file in Documents and shows it in Explorer. Returns the full path.
#[tauri::command(async)]
fn settings_export() -> Result<String, String> { appprefs::export_file() }

/// Takes the text of a settings file made by settings_export. Returns how many settings were taken.
#[tauri::command(async)]
fn settings_import(text: String) -> Result<usize, String> { appprefs::import_text(&text) }

/// Opens the data, backup or Journal folder in Explorer.
#[tauri::command]
fn folder_open(which: String) -> bool { appprefs::open_folder(&which) }

/// A cheap yes/no for the Modes page note: did the game write something this version does not know?
#[tauri::command]
fn drift_flag() -> bool {
    drift::flag()
}

/// The Logbook (logbook.rs): the latest Journal lines kept in memory, those after number `after` (0: all of them).
#[tauri::command(async)]
fn logbook_get(after: Option<u64>) -> serde_json::Value { logbook::since(after.unwrap_or(0)) }
/// The Logbook page's on/off switch (off: no new line is kept, see logbook.rs).
#[tauri::command]
fn logbook_set(on: bool) -> bool { logbook::set_on(on); on }

/// The Detailed Logbook (jlib/): the Journal library. The directory of every Journal file (the first call starts a low-priority look at the folder), a question,
/// one opened file's cards and rows. Every call only READS the game's files. Nothing is written, nothing is sent anywhere.
#[tauri::command(async)]
fn jlib_dir(rev: Option<u64>, force: Option<bool>, live: Option<bool>) -> serde_json::Value { jlib::opened(jlib::HERE); jlib::dir(rev, force, live) }
#[tauri::command(async)]
fn jlib_suggest(text: String, max: Option<u32>) -> serde_json::Value { jlib::suggest(&text, max) }
#[tauri::command(async)]
fn jlib_near(text: String) -> serde_json::Value { jlib::near_names(&text) }
#[tauri::command(async)]
fn jlib_ask(q: serde_json::Value) -> serde_json::Value { jlib::ask_start(&q, jlib::HERE) }
#[tauri::command(async)]
fn jlib_poll(id: u64, from: Option<u64>) -> serde_json::Value { jlib::ask_poll(id, from) }
#[tauri::command(async)]
fn jlib_stop(id: u64) -> bool { jlib::ask_stop(id) }
#[tauri::command(async)]
fn jlib_volume(name: String, fresh: Option<bool>) -> serde_json::Value { jlib::volume(&name, fresh) }
#[tauri::command(async)]
fn jlib_ask_tail(q: serde_json::Value, name: String, from: u64, ln: u64) -> serde_json::Value { jlib::ask_tail(&q, &name, from, ln) }
#[tauri::command(async)]
fn jlib_volume_since(name: String, have: u64, known: u64) -> serde_json::Value { jlib::volume_since(&name, have, known) }
#[tauri::command(async)]
fn jlib_lines(name: String, from: u64, count: u64) -> serde_json::Value { jlib::lines(&name, from, count) }
#[tauri::command(async)]
fn jlib_lines_at(name: String, ns: Vec<u64>) -> serde_json::Value { jlib::lines_at(&name, &ns) }
#[tauri::command(async)]
fn jlib_line(name: String, n: u64) -> serde_json::Value { jlib::line(&name, n) }
#[tauri::command(async)]
fn jlib_vmatch(name: String, q: serde_json::Value, from: Option<u64>) -> serde_json::Value { jlib::vmatch(&name, &q, from) }
/// "Read all my Journal files": the library is built from now on (and again at the next start of the app, until it is closed).
#[tauri::command(async)]
fn jlib_start() -> serde_json::Value { jlib::start() }
/// "Close the library": the directory and the opened files leave memory (only GRAVITAS's own copy, the game's files are only read), nothing is read until it is started again.
#[tauri::command(async)]
fn jlib_close() -> serde_json::Value { jlib::close() }
/// How far back the library reads, in days (0: everything).
#[tauri::command]
fn jlib_range(days: u32) -> serde_json::Value { jlib::set_range(days) }
/// The extra folders the player added to read Journals from (the game's own folder is always read first). Only folders that exist are kept.
#[tauri::command(async)]
fn jlib_folders_set(list: Vec<String>) -> serde_json::Value { jlib::folders_set(&list) }
/// The Windows folder chooser over the app window: the chosen folder's path or null. It only asks for a path, nothing is opened.
#[tauri::command(async)]
fn jlib_pick_folder(window: tauri::WebviewWindow) -> Option<String> { jlib::pick_folder(window.hwnd().map(|h| h.0 as isize).unwrap_or(0)) }
/// The History page of the Detailed Logbook (jlib/hist.rs): what is new in its list, and the rows it shows right now.
#[tauri::command(async)]
fn jlib_hist_look(a: serde_json::Value) -> serde_json::Value { jlib::hist::look(&a) }
#[tauri::command(async)]
fn jlib_hist_rows(id: u64, from: u64, n: u64) -> serde_json::Value { jlib::hist::rows(id, from, n) }
/// What the found lines add up to: per Journal, the words, fields and events they sat in.
#[tauri::command(async)]
fn jlib_hist_files(a: serde_json::Value) -> serde_json::Value { jlib::hist::files(&a) }
/// The Merits page: what every operation, session, day and system earned (jlib/merits.rs).
#[tauri::command(async)]
fn jlib_merits_look(a: serde_json::Value) -> serde_json::Value { jlib::merits::look(&a) }
/// The blocks Combat, Missions, Flight and Achievements (jlib/fig_log.rs): the rows that are new.
#[tauri::command(async)]
fn jlib_figlog_look(a: serde_json::Value) -> serde_json::Value { jlib::fig_log::look(&a) }
/// the newest Statistics line (jlib/fig_stats.rs)
#[tauri::command(async)]
fn jlib_stats_look(a: serde_json::Value) -> serde_json::Value { jlib::fig_stats::look(&a) }
/// Credits: what came in and went out per day and kind (jlib/fig_money.rs), and the rows of its list
#[tauri::command(async)]
fn jlib_money_look(a: serde_json::Value) -> serde_json::Value { jlib::fig_money::look(&a) }
#[tauri::command(async)]
fn jlib_money_rows(a: serde_json::Value) -> serde_json::Value { jlib::fig_money::rows(&a) }
/// The Detailed Logbook has been hidden for a while: its opened files and last answer are let go.
#[tauri::command(async)]
fn jlib_idle() { jlib::idle(jlib::HERE) }

/// Opens THIRD-PARTY-LICENSES.txt (installed next to the exe; in a dev run the copy in the repo root), by its full path.
#[tauri::command]
fn open_licences() -> Result<(), String> {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(std::path::Path::to_path_buf)).ok_or("no exe folder")?;
    let mut found = exe_dir.join("THIRD-PARTY-LICENSES.txt");
    if !found.is_file() {
        // a dev run (target/release or target/debug inside app/src-tauri): the repo root copy
        found = exe_dir.ancestors().map(|a| a.join("THIRD-PARTY-LICENSES.txt")).find(|p| p.is_file()).ok_or("THIRD-PARTY-LICENSES.txt was not found")?;
    }
    let sys = std::env::var_os("SystemRoot").filter(|s| !s.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    appprefs::launch(std::process::Command::new(sys.join("explorer.exe")).arg(&found)).map_err(|e| e.to_string())
}

/// Which of the game's ship keys DEBRIEF follows (read from the Bindings file now), and which it cannot.
#[tauri::command(async)]
fn db_binds() -> serde_json::Value { dbview::binds_info() }

/// Past Thargoid: the Xeno Hunts kept (hunts.json), the same moves as Past combats.
#[tauri::command]
fn th_list(lang: String) -> Vec<serde_json::Value> {
    let _ = lang;
    let h = history::THIST.lock().ok();
    favs_first(h.as_deref().and_then(|h| h.as_ref()).map(|h| h.items.iter().map(|v| serde_json::json!({
        "t0": v["ep"]["t0"], "fav": history::fav_of(v), "line": thargoid::Th::line_of(v)})).collect()).unwrap_or_default())
}

#[tauri::command]
fn th_report(t0: serde_json::Value, lang: String) -> Option<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let h = history::THIST.lock().ok()?;
    let v = h.as_ref()?.items.iter().find(|v| v["ep"]["t0"] == t0)?;
    let past: Vec<thargoid::Hunt> = h.as_ref()?.items.iter().filter_map(thargoid::Hunt::from_value).collect();
    let (details, text) = thargoid::Th::texts_of(&tr, v, &past)?;
    Some(serde_json::json!({"details": details, "text": text}))
}

#[tauri::command]
fn th_show(t0: serde_json::Value) {
    if let Some(v) = history::THIST.lock().ok().and_then(|h| h.as_ref().and_then(|h| h.items.iter().find(|v| v["ep"]["t0"] == t0).cloned())) {
        if let Ok(mut s) = history::THSHOW.lock() { *s = Some(v); }
    }
}

#[tauri::command]
fn th_delete(t0: serde_json::Value) -> bool {
    let got = history::THIST.lock().ok().and_then(|mut h| h.as_mut().and_then(|h| h.delete(&t0)));
    let ok = got.is_some();
    if let Ok(mut u) = history::THUNDO.lock() { *u = got; }
    ok
}

#[tauri::command]
fn th_undo() {
    let got = history::THUNDO.lock().ok().and_then(|mut u| u.take());
    if let (Some((i, v)), Ok(mut h)) = (got, history::THIST.lock()) {
        if let Some(h) = h.as_mut() { h.put_back(i, v); }
    }
}

#[tauri::command]
fn th_fav(t0: serde_json::Value, on: bool) -> bool {
    history::THIST.lock().ok().and_then(|mut h| h.as_mut().map(|h| h.set_fav(&t0, on))).unwrap_or(false)
}

#[tauri::command]
fn past_report(t0: serde_json::Value, lang: String) -> Option<serde_json::Value> {
    let tr = i18n::I18n::new(&lang);
    let h = history::HISTORY.lock().ok()?;
    let v = h.as_ref()?.items.iter().find(|v| v["ep"]["t0"] == t0)?;
    Some(serde_json::json!({"details": reporttext::report_details(&tr, v), "text": reporttext::report_text(&tr, v)}))
}

#[tauri::command]
fn past_show(t0: serde_json::Value) {
    if let Some(v) = history::HISTORY.lock().ok().and_then(|h| h.as_ref().and_then(|h| h.items.iter().find(|v| v["ep"]["t0"] == t0).cloned())) {
        if let Ok(mut s) = history::SHOW.lock() {
            *s = Some(v);
        }
    }
}

#[tauri::command]
fn past_delete(t0: serde_json::Value) -> bool {
    let got = history::HISTORY.lock().ok().and_then(|mut h| h.as_mut().and_then(|h| h.delete(&t0)));
    let ok = got.is_some();
    if let Ok(mut u) = history::UNDO.lock() {
        *u = got;
    }
    ok
}

#[tauri::command]
fn past_undo() {
    let got = history::UNDO.lock().ok().and_then(|mut u| u.take());
    if let (Some((i, v)), Ok(mut h)) = (got, history::HISTORY.lock()) {
        if let Some(h) = h.as_mut() {
            h.put_back(i, v);
        }
    }
}

#[tauri::command]
fn combat_set(on: bool, app: tauri::AppHandle) {
    live::ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
    save_setting(&app, "combat", on);
}

/// The settings of the Combat windows as they are now (the menu and the window show the same).
#[tauri::command]
fn combat_settings() -> serde_json::Value {
    let s = live::SETTINGS.lock().map(|s| s.clone()).unwrap_or_default();
    if s.is_null() {
        let mut d = host::Settings::default();
        if let Some(c) = store::read().get("combat_settings") { d.apply_json(c); }
        d.to_json()
    } else {
        s
    }
}

/// One setting changed: its name ("opacity", "win.status.on") and its new value.
#[tauri::command]
fn combat_setting(key: String, value: serde_json::Value) {
    if let Ok(mut c) = live::CHANGES.lock() { c.retain(|x| x.0 != key); c.push((key, value)); }   // (only the newest value of each)
}

/// One of the keys' jobs done from a button: flip, report, reset, clear, hide, claims, report_clear.
#[tauri::command]
fn combat_action(name: String) {
    if ["flip", "report", "reset", "clear", "hide", "claims", "report_clear", "claims_restore", "claims_show"].contains(&name.as_str()) {
        if let Ok(mut a) = live::ACTIONS.lock() { a.push(name); }
    }
}

/// The keys that do the jobs, as set now: (job, key text).
#[tauri::command]
fn map_get() -> serde_json::Value { mapwin::get_json() }
#[tauri::command]
fn map_set(key: String, value: serde_json::Value) { mapwin::set_key(&key, value); }
#[tauri::command]
fn map_open_site(app: tauri::AppHandle, mode: Option<String>, system: Option<String>) { mapwin::open_site(&app, mode.as_deref(), system.as_deref()); }
// the phones and tablets that follow (pairing.rs): the server's list, one device removed, the pairing stopped, the site opened in a browser with the pairing
#[tauri::command(async)]
fn pair_status(app: tauri::AppHandle) -> serde_json::Value { pairing::status(&app) }
#[tauri::command(async)]
fn pair_kick(app: tauri::AppHandle, id: String) -> serde_json::Value { pairing::kick(&app, &id) }
#[tauri::command(async)]
fn pair_stop(app: tauri::AppHandle) -> serde_json::Value { pairing::stop(&app) }
#[tauri::command(async)]
fn pair_link_code(app: tauri::AppHandle) -> serde_json::Value { pairing::link_code(&app) }
#[tauri::command]
fn pair_open_browser(app: tauri::AppHandle) -> bool {
    use tauri_plugin_opener::OpenerExt;
    pairing::browser_url().map(|u| app.opener().open_url(u, None::<&str>).is_ok()).unwrap_or(false)
}
#[tauri::command(async)]
fn visits_list() -> Vec<serde_json::Value> { visits::list() }
/// The travel history archive (see visits.rs): the index (months and their summaries; the scan runs in the background). `rev` = the number of the last answer: nothing new = "same".
#[tauri::command(async)]
fn visits_index(rev: Option<u64>) -> serde_json::Value { visits::index(rev) }
/// The stops of one month ("YYYY-MM"), oldest first.
#[tauri::command(async)]
fn visits_month(m: String) -> serde_json::Value { visits::month(&m) }
/// Search system, station and goods names in the archive, newest first.
#[tauri::command(async)]
fn visits_find(q: String, limit: Option<u32>) -> serde_json::Value { visits::find(&q, limit) }
#[tauri::command(async)]
fn visits_forget() -> bool { visits::forget() }
#[tauri::command]
fn visits_keep_set(on: bool) { visits::keep_set(on) }

// BGS Watch (see bgs.rs): every command returns JSON with "ok". Reading and the one network request run only on the player's click.
#[tauri::command]
fn bgs_get() -> serde_json::Value { bgs::get() }
#[tauri::command(async)]
fn bgs_scan(handoff: Option<bool>) -> serde_json::Value { bgs::scan(handoff.unwrap_or(false)) }
/// The window takes the scan the menu over the game made (once).
#[tauri::command]
fn bgs_handoff_take() -> serde_json::Value { bgs::handoff_take() }
/// The GRAVITAS window comes to the front on the BGS page, Setup tab (where the confirm table is). Asked from the menu over the game.
#[tauri::command]
fn show_main_bgs(app: tauri::AppHandle) {
    menu::request_show_main();
    let _ = app.emit_to("main", "go-view", serde_json::json!({"view": "bgs", "tab": "setup"}));
}
#[tauri::command(async)]
fn bgs_commit(snapshot: serde_json::Value, accept_flagged: Option<bool>) -> serde_json::Value { bgs::commit(&snapshot, accept_flagged.unwrap_or(false)) }
#[tauri::command(async)]
fn bgs_snapshots(n: Option<u32>, month: Option<String>) -> serde_json::Value { bgs::snapshots(n.unwrap_or(100) as usize, month.as_deref()) }
#[tauri::command(async)]
fn bgs_snapshot(id: String) -> serde_json::Value { bgs::snapshot(&id) }
/// every system's change windows over ALL snapshots, for the per-system tick estimate (0.9.81)
#[tauri::command(async)]
fn bgs_tick_windows() -> serde_json::Value { bgs::tick_windows() }
#[tauri::command]
fn bgs_names_import_csv(text: String) -> serde_json::Value { bgs::names_import_csv(&text) }
#[tauri::command]
fn bgs_names_set(list: Vec<String>) -> serde_json::Value { bgs::names_set(&list) }
#[tauri::command]
fn bgs_names_get() -> serde_json::Value { bgs::names_get() }
#[tauri::command]
fn bgs_settings_set(key: String, value: serde_json::Value) -> serde_json::Value { bgs::settings_set(&key, &value) }
// SLINGSHOT (slingshot/): the neutron route helper's page. The slow ones (a route search, asking Spansh) run off the main thread.
#[tauri::command(async)]
fn sling_view() -> serde_json::Value { slingshot::view() }
#[tauri::command(async)]
fn sling_plan(dest: String, range: f64, mult: f64) -> Result<(), String> { slingshot::plan(&dest, range, mult) }
#[tauri::command(async)]
fn sling_import(text: String) -> Result<(), String> { slingshot::import(&text) }
#[tauri::command(async)]
fn sling_action(what: String) { slingshot::action(&what) }
#[tauri::command]
fn sling_fetch() -> bool { slingshot::fetch_data() }
#[tauri::command]
fn sling_fetch_stop() { slingshot::stop_fetch() }
#[tauri::command]
fn sling_map() { slingshot::show_on_map() }
/// "fuel_pct" (the fuel warning's level, percent of the tank), "find_fuel" or "card_name" (1 or 0).
#[tauri::command]
fn sling_setting(key: String, value: u64) { slingshot::setting(&key, value) }
// Names to offer for what is typed into the destination box; a finished run's card and the folder the cards are in.
#[tauri::command(async)]
fn sling_names(text: String) -> Vec<String> { slingshot::names(&text) }

// WAYPOINTS (waypoints/): the saved places of the app's page. Everything is GRAVITAS's own list in its own data folder; the game's files are only read.
/// The names for a System ("system") or Body ("body") box of a place: this computer's own at once (online false), then with gravitasmap.com's (online true).
#[tauri::command(async)]
fn wp_suggest(kind: String, text: String, system: String, online: bool) -> serde_json::Value { waypoints::suggest(&kind, &text, &system, online) }
// the Second Screen page (second/mod.rs). async: ending a connection can take 2 s, never on the window's thread
#[tauri::command(async)]
fn second_state(full: bool) -> serde_json::Value { second::state(full) }
#[tauri::command(async)]
fn second_pair(role: String, turned: bool, at: String, own: String) -> serde_json::Value { second::pair(&role, turned, &at, &own) }
#[tauri::command(async)]
fn second_press(digits: String, yes: bool) -> serde_json::Value { second::press(&digits, yes) }
#[tauri::command(async)]
fn second_cancel() -> serde_json::Value { second::cancel() }
#[tauri::command(async)]
fn second_on(on: bool) -> serde_json::Value { second::set_on(on) }
#[tauri::command(async)]
fn second_act(on: bool) -> serde_json::Value { second::set_acts(on) }
#[tauri::command(async)]
fn second_way(turned: bool, at: String, own: String) -> serde_json::Value { second::set_way(turned, &at, &own) }
#[tauri::command(async)]
fn second_remove() -> serde_json::Value { second::remove() }
/// Live, on a second screen: the HUD's windows as pictures (second/hud_show.rs says how the bytes are laid out). `have`: the newest one the page has.
#[tauri::command(async)]
fn second_live(have: u64) -> tauri::ipc::Response { tauri::ipc::Response::new(second::hud_show::view(have)) }
// the Mining page (mining/mod.rs): asked by the page only, nothing runs by itself. async: a slow answer of Spansh must not hold the window
#[tauri::command(async)]
fn mine_here(rev: u64) -> serde_json::Value { mining::here(rev) }
#[tauri::command]
async fn mine_names(text: String, online: bool, no: u64) -> serde_json::Value { mining::off(move || mining::names(&text, online, no)).await }
#[tauri::command]
async fn mine_system(name: String, id: u64, force: bool, no: u64) -> serde_json::Value { mining::off(move || mining::system(&name, id, force, no)).await }
#[tauri::command]
async fn mine_search(q: serde_json::Value, force: bool, no: u64) -> serde_json::Value { mining::off(move || mining::search(&q, force, no)).await }
#[tauri::command]
fn mine_stop(no: u64) { mining::stop(no) }
#[tauri::command(async)]
fn mine_past(stamp: u64) -> serde_json::Value { mining::past(stamp) }
#[tauri::command]
fn wp_all() -> serde_json::Value { waypoints::view_all() }
#[tauri::command]
fn wp_live() -> serde_json::Value { waypoints::live() }
#[tauri::command]
fn wp_add() -> serde_json::Value { waypoints::add_blank() }
/// A new place with everything it holds, in one step (the names of the fields: waypoints::State::add_place).
#[tauri::command]
fn wp_add_place(place: serde_json::Value) -> Result<serde_json::Value, String> { waypoints::add_place(&place) }
/// The shape of a place from points clicked on the page's map.
#[tauri::command]
async fn wp_picture(id: u64) -> serde_json::Value { mining::off(move || waypoints::picture(id)).await }
#[tauri::command]
fn wp_shape(id: u64, pts: serde_json::Value) -> Result<serde_json::Value, String> { waypoints::set_shape(id, &pts) }
/// A survey of a mining location: "here" or "back" (waypoints::scan_job), and what the page draws of it.
#[tauri::command]
fn wp_scan(id: u64, job: String) -> Result<serde_json::Value, String> { waypoints::scan_job(id, &job) }
#[tauri::command]
fn wp_scan_view(id: u64) -> serde_json::Value { waypoints::scan_view(id) }
/// The edge of an area driven in the SRV: "start", "go", "stop", "drop", "line" (waypoints::edge).
#[tauri::command]
fn wp_edge(step: String, id: Option<u64>) -> Result<serde_json::Value, String> { waypoints::edge(&step, id.unwrap_or(0)) }
#[tauri::command]
fn wp_save_here() -> Result<serde_json::Value, String> { waypoints::save_here() }
#[tauri::command]
fn wp_update(id: u64, field: String, value: String) -> Result<serde_json::Value, String> { waypoints::set_field(id, &field, &value) }
#[tauri::command]
fn wp_delete(id: u64) -> bool { waypoints::delete(id) }
#[tauri::command]
fn wp_dup(id: u64) -> Option<serde_json::Value> { waypoints::duplicate(id) }
#[tauri::command]
fn wp_use_here(id: u64) -> Result<serde_json::Value, String> { waypoints::use_here(id) }
#[tauri::command]
fn wp_set_guide(id: Option<u64>) -> Result<(), String> { waypoints::set_guide(id) }
/// The positions the game wrote on this body after the first `since` of trail `epoch` (memory only; the page's map keeps what it already has).
#[tauri::command]
fn wp_trail(since: u64, epoch: u64) -> serde_json::Value { waypoints::trail_json(since, epoch) }
#[tauri::command]
fn wp_trail_clear() { waypoints::trail_clear() }
/// The Guardian site of a body (the page's map draws it), or null. Static data of the app, nothing of the player.
#[tauri::command]
fn wp_site(body: String) -> serde_json::Value { waypoints::site_for(&body) }
#[tauri::command]
fn wp_next() { waypoints::next() }
#[tauri::command]
fn wp_clear() { waypoints::clear() }
/// Two numbers pasted into a latitude or longitude box ("4.74 S 23.82 E", "4,744758; 23,822693"): both, or nothing when the text is not exactly one position.
#[tauri::command]
fn wp_parse(text: String) -> Option<(f64, f64)> { waypoints::geo::parse_position(&text) }
#[tauri::command]
fn wp_import(text: String) -> serde_json::Value { waypoints::import_text(&text) }
/// The list as text for a file: "csv" (System, Body, Notes, Latitude, Longitude) or "json" (everything).
#[tauri::command]
fn wp_export(kind: String) -> String { if kind == "json" { waypoints::export_json() } else { waypoints::export_csv() } }
/// The page's two settings: "auto" (0/1: the nearest place becomes the guide by itself) and "rows" (how many places the list window shows).
#[tauri::command]
fn wp_setting(key: String, value: u64) {
    match key.as_str() {
        "auto" => { waypoints::set_auto(value != 0); store::set(&[("waypoints_auto", serde_json::json!(value != 0))]); }
        "rows" => { waypoints::set_rows(value); store::set(&[("waypoints_rows", serde_json::json!(value.clamp(1, 12)))]); }
        "orient" => { waypoints::set_orient(value != 0); store::set(&[("waypoints_heading_up", serde_json::json!(value != 0))]); }
        "trail" => { waypoints::set_trail(value != 0); store::set(&[("waypoints_trail", serde_json::json!(value != 0))]); }
        "smooth" => { waypoints::set_smooth(value != 0); store::set(&[("waypoints_smooth", serde_json::json!(value != 0))]); }
        "zoom" => waypoints::save_zoom_auto(value != 0),
        "online" => { waypoints::set_online(value != 0); store::set(&[("waypoints_online", serde_json::json!(value != 0))]); }
        _ => {}
    }
}
#[tauri::command(async)]
fn sling_run_picture(index: usize) -> Result<String, String> {
    let tr = i18n::I18n::new(&live::LANG.lock().map(|l| l.clone()).unwrap_or_else(|_| "en".into()));
    slingshot::run_picture(&tr, index)
}
#[tauri::command(async)]
fn sling_run_folder() -> bool { slingshot::run_folder() }

#[tauri::command(async)]
fn bgs_pop_refresh(force: bool) -> serde_json::Value { bgs::pop_refresh(force) }
#[tauri::command(async)]
fn bgs_fmap_get() -> serde_json::Value { bgs::fmap_get() }
#[tauri::command(async)]
fn bgs_fmap_refresh(force: bool) -> serde_json::Value { bgs::fmap_refresh(force) }
#[tauri::command(async)]
fn bgs_fmap_bodies(system: String) -> serde_json::Value { bgs::fmap_bodies(&system) }
#[tauri::command(async)]
fn bgs_export_csv() -> serde_json::Value { bgs::export_csv() }
#[tauri::command(async)]
fn bgs_forget() -> serde_json::Value { bgs::forget() }
/// The Edit table: the player's corrections to saved values and snapshot times.
#[tauri::command(async)]
fn bgs_edit(edits: serde_json::Value) -> serde_json::Value { bgs::edit(&serde_json::json!({"edits": edits})) }
/// Two look-alike systems that changed values in saved snapshots: found, put right (with a copy first), taken back.
#[tauri::command(async)]
fn bgs_twins() -> serde_json::Value { bgs::twins() }
#[tauri::command(async)]
fn bgs_twins_fix(at: String, a: String, b: String, to: String, n: usize, first: bool) -> serde_json::Value { bgs::twins_fix(&bgs::twinfix::Which { at, a, b, to, n }, first) }
#[tauri::command(async)]
fn bgs_twins_undo(a: String, b: String, stamp: String) -> serde_json::Value { bgs::twins_undo(&a, &b, &stamp) }
/// Deletes one saved snapshot.
#[tauri::command(async)]
fn bgs_delete_snapshot(id: String) -> serde_json::Value { bgs::delete_snapshot(&id) }
/// Import CSV (the file Export CSV writes): apply = false reports, apply = true saves the new snapshots.
#[tauri::command(async)]
fn bgs_import_csv(text: String, apply: bool) -> serde_json::Value { bgs::import_csv(&text, apply) }
/// Saves the BGS CSV into the Documents folder (name made here). Returns the path.
#[tauri::command(async)]
fn save_text_file(kind: String, text: String) -> Result<String, String> { appprefs::save_text_file(&kind, &text) }
#[tauri::command]
fn save_png_file(kind: String, b64: String) -> Result<String, String> { appprefs::save_png_file(&kind, &b64) }

/// The "press a key" window opens (true) or closes (false): while it is open no key runs a job.
#[tauri::command]
fn hotkeys_capture(on: bool) { hotkeys::set_capture(on); }

#[tauri::command]
fn hotkeys_get() -> Vec<(String, String)> {
    let saved = store::read();
    let custom: Vec<(String, String)> = saved.get("hotkeys").and_then(|v| v.as_object()).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
    let keys = hotkeys::Keys::new(&custom);
    hotkeys::JOBS.iter().map(|n| (n.to_string(), keys.text_of(n))).collect()
}

/// The app's language, for the windows' own sentences (the same language files as the app).
#[tauri::command]
fn set_hud_language(code: String) {
    if ["en", "de", "es", "fr", "pt-br", "ru"].contains(&code.as_str()) {
        if let Ok(mut l) = live::LANG.lock() { *l = code.clone(); }
        store::set(&[("lang", serde_json::json!(code))]);
    }
}

/// A bigger job from the pages (nudge a window, snap it, reset, defaults, a profile, the Claims reset, a key).
#[tauri::command]
fn combat_op(name: String, value: serde_json::Value) {
    if let Ok(mut o) = live::OPS.lock() { o.push((name, value)); }
}

#[tauri::command]
fn editor_rects() -> serde_json::Value {
    menu::editor_ping();
    live::EDITRECTS.lock().map(|r| r.clone()).unwrap_or(serde_json::Value::Null)
}

/// The editor page says it is alive (about once a second, also while a box is being dragged): the guard closes Edit HUD when this stops.
#[tauri::command]
fn editor_ping(hidden: Option<Vec<String>>) {
    menu::editor_ping();
    if let (Some(h), Ok(mut o)) = (hidden, live::EDIT_HIDDEN.lock()) { *o = h; menu::set_edit_ready(); }
}

/// Edit HUD's duration box takes the keyboard while it is typed in (menu.rs).
#[tauri::command]
fn editor_typing(on: bool, app: tauri::AppHandle) {
    menu::editor_typing(&app, on);
}

/// Where the GRAVITAS menu is on the game, for Edit HUD's drawer, which hangs on it.
#[tauri::command]
fn menu_rect(app: tauri::AppHandle) -> serde_json::Value {
    menu::menu_rect(&app).map(|r| serde_json::json!([r.0, r.1, r.2, r.3])).unwrap_or(serde_json::Value::Null)
}

/// The drawer needs this much room above the menu (game pixels).
#[tauri::command]
fn menu_room(need: i32, app: tauri::AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || menu::room(&a, need));
}

#[tauri::command]
fn combat_extra() -> serde_json::Value {
    live::EXTRA.lock().map(|e| e.clone()).unwrap_or_default()
}

/// Every ship type the combat engine knows (for the ship order), A to Z.
#[tauri::command(async)]
fn ship_names_list() -> Vec<String> {
    let mut v: Vec<String> = live::ship_names().values().cloned().collect();
    v.sort();
    v.dedup();
    v
}

/// For each of the keys that do things: the game's own actions on the same key (the game gets our key too).
#[tauri::command(async)]
fn hotkey_conflicts() -> serde_json::Value {
    let saved = store::read();
    let custom: Vec<(String, String)> = saved.get("hotkeys").and_then(|v| v.as_object()).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
    let keys = hotkeys::Keys::new(&custom);
    let text = panelkeys::binds_file(&panelkeys::binds_dir()).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut out = serde_json::Map::new();
    for job in hotkeys::JOBS.iter() {
        let t = keys.text_of(job);
        if t.is_empty() { continue; }
        let key = t.rsplit('+').next().unwrap_or("").to_string();
        let found = panelkeys::actions_using(&text, &key);
        if !found.is_empty() { out.insert(job.to_string(), serde_json::json!(found.join(", "))); }
    }
    serde_json::Value::Object(out)
}

/// Updates: where it stands (see updater.rs: only "a newer version exists" ever comes from the server).
#[tauri::command]
fn update_status() -> updater::Update {
    updater::state()
}

/// True in the Microsoft Store build (no updater there: the Store updates the app).
#[tauri::command]
fn store_build() -> bool {
    updater::STORE
}

#[tauri::command]
fn update_check() {
    updater::CHECK_NOW.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn update_install() {
    updater::INSTALL_NOW.store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
fn set_auto_update(on: bool) {
    store::set(&[("auto_update", serde_json::json!(on))]);
    if let Ok(mut s) = updater::STATE.lock() {
        if let Some(u) = s.as_mut() { u.auto = on; }
    }
}

/// What's new: which version this is, which one the player last saw the notes of, and whether this is a first install (nothing to say then).
static TRAY: std::sync::OnceLock<tauri::tray::TrayIcon> = std::sync::OnceLock::new();

/// Takes the icon out of the Windows tray now (NIM_DELETE). Safe to call twice.
pub fn remove_tray_icon() {
    if let Some(t) = TRAY.get() { let _ = t.set_visible(false); }
}

/// The one way the app quits: the tray icon is removed first, so no ghost icon is left behind.
pub fn quit_app(app: &tauri::AppHandle) {
    remove_tray_icon();
    app.exit(0);
}
static FRESH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

#[tauri::command]
fn whatsnew_state() -> serde_json::Value {
    serde_json::json!({"current": updater::CURRENT, "seen": store::read().get("seen_version").and_then(|v| v.as_str()).unwrap_or(""), "fresh": FRESH.get().copied().unwrap_or(false)})
}

#[tauri::command]
fn whatsnew_seen() {
    store::set(&[("seen_version", serde_json::json!(updater::CURRENT))]);
}

#[tauri::command(async)]
fn menu_toggle() { menu::request_toggle(); }

#[tauri::command]
fn menu_close() { menu::close(); }

/// Edit HUD on or off (the menu's button): the bars on the windows show over the game.
#[tauri::command]
fn edit_hud(on: bool, app: tauri::AppHandle) {
    // (a window is never built inside a command: commands run on the main thread and building one there freezes the app on Windows, this was the 0.7.0-0.7.4 hang)
    menu::store_edit_hud(on); // (at once: the menu's button reads it)
    let a = app.clone();
    let _ = app.run_on_main_thread(move || menu::set_edit_hud(&a, on));
}

#[tauri::command]
fn edit_hud_state() -> bool { menu::edit_hud() }

#[tauri::command]
fn menu_collapse(on: bool, app: tauri::AppHandle) { let a = app.clone(); let _ = app.run_on_main_thread(move || menu::collapse(&a, on)); }

/// The editor layer was clicked: the menu goes back on top of it.
#[tauri::command]
fn menu_raise(app: tauri::AppHandle) { let a = app.clone(); let _ = app.run_on_main_thread(move || menu::raise_menu(&a)); }

/// The app's window is under the game (the game is in front and its window covers this one): nobody can see it, so its page is told it is hidden (it stops drawing and
/// running timers, and the browser keeps little memory) until the game is not in front any more. One look a second.
static OCC_HID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn start_occlusion_watch(app: tauri::AppHandle) {
    std::thread::Builder::new()
        .name("GRAVITAS occlusion".into())
        .spawn(move || guard::keep_running("occlusion", || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(1000));
                let Some(w) = app.get_webview_window("main") else { continue };
                let on_screen = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
                if !on_screen { OCC_HID.store(false, std::sync::atomic::Ordering::SeqCst); continue; }   // (the tray and the taskbar minimise tell the page themselves)
                let covered = match (overlay::game_rect(), w.outer_position(), w.outer_size()) {
                    (overlay::Game::Window { x, y, w: gw, h: gh, front: true }, Ok(p), Ok(s)) =>
                        p.x >= x - 8 && p.y >= y - 8 && p.x + s.width as i32 <= x + gw + 8 && p.y + s.height as i32 <= y + gh + 8,
                    _ => false,
                };
                if covered != OCC_HID.load(std::sync::atomic::Ordering::SeqCst) { OCC_HID.store(covered, std::sync::atomic::Ordering::SeqCst); menu::set_visible(&w, !covered); store::log(&format!("app window {}", if covered { "is under the game: paused" } else { "is not under the game: awake" })); }
            }
        }))
        .ok();
}

/// The app's window goes to the Windows tray (by the clock and the volume), the app keeps running.
#[tauri::command]
fn hide_to_tray(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if !appprefs::minimize_to_tray() { let _ = w.minimize(); return; }   // (the player turned the tray off: a normal minimise)
        let _ = w.hide(); menu::set_visible(&w, false);
        if menu::is_open() { menu::close_quiet(); }
    }
}

/// The Thargoid and On Foot modes on or off (the Combat one is combat_set).
#[tauri::command]
fn mode_set(name: String, on: bool, app: tauri::AppHandle) {
    match name.as_str() {
        "thargoid" => { live::THARGOID_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "thargoid_mode", on); }
        "foot" => { live::FOOT_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "foot_mode", on); }
        "debrief" => { live::DEBRIEF_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "debrief_mode", on); }
        "pvp" => { live::PVP_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "pvp_mode", on); }
        "lookout" => { live::LOOKOUT_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "lookout_mode", on); }
        "slingshot" => { slingshot::CARD_ON.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "slingshot_card", on); }
        "waypoints" => { waypoints::set_mode(on); save_setting(&app, "waypoints_mode", on); }
        "lookout_always" => { live::LOOKOUT_ALWAYS.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "lookout_always", on); }
        "pvp_shield" => { live::PVP_SHIELD.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "pvp_shield", on); }
        "pvp_build" => { live::PVP_BUILD.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "pvp_build", on); }
        "debrief_rules" => { live::DEBRIEF_RULES.store(on, std::sync::atomic::Ordering::Relaxed); save_setting(&app, "debrief_rules", on); }
        _ => {}
    }
}

/// Preview: made-up data on the windows for a while (settings preview_s, 10 s by default; live.rs turns it off).
/// No `mode` = every window, the GRAVITAS menu's Tests card: as before, it turns the Combat overlay on too, and its Off ends any preview.
/// `mode` "combat", "th", "db", "pvp", "li", "sl" (each mode's page in the app) or "hud" (the menu's Tests card, `hidden` = the windows to leave out): no mode is turned on,
/// and Off from a page ends only that page's preview (another page's stays).
#[tauri::command]
fn combat_preview(on: bool, mode: Option<String>, hidden: Option<Vec<String>>, app: tauri::AppHandle) {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(of) = (match mode.as_deref() { None => Some(live::PV_ALL), Some(m) => live::preview_code(m) }) else { return };
    if !on {
        if of == live::PV_ALL || live::PREVIEW_OF.load(Relaxed) == of { live::PREVIEW.store(false, Relaxed); }
        return;
    }
    if of == live::PV_ALL && !live::ENABLED.load(Relaxed) {
        // the every-window Preview shows the Combat windows too: it turns the Combat overlay on (as it always did)
        live::ENABLED.store(true, Relaxed);
        save_setting(&app, "combat", true);
    }
    if let Ok(mut h) = live::PREVIEW_HIDDEN.lock() { *h = hidden.unwrap_or_default(); }
    live::PREVIEW_OF.store(of, Relaxed);
    live::PREVIEW.store(true, Relaxed);
}

/// Local Instance's warning sound (warnsound.rs): "on" (true or false), "pick" (a sound's id) or "volume" (0 to 100).
#[tauri::command]
fn li_sound_set(key: String, value: serde_json::Value) {
    match key.as_str() {
        "on" => { if let Some(v) = value.as_bool() { warnsound::ON.store(v, std::sync::atomic::Ordering::Relaxed); store::set(&[("li_sound", value)]); } }
        "pick" => { if let Some(v) = value.as_str() { warnsound::set_pick(v); store::set(&[("li_sound_pick", serde_json::json!(warnsound::pick()))]); } }
        "volume" => { if let Some(v) = value.as_u64() { warnsound::set_volume(v); store::set(&[("li_sound_volume", serde_json::json!(warnsound::volume()))]); } }
        _ => {}
    }
}
/// The page's Test button: the chosen sound at the chosen volume.
#[tauri::command]
fn li_sound_test() { warnsound::play() }

#[tauri::command]
fn combat_info() -> serde_json::Value {
    let i = live::info();
    serde_json::json!({ "shares": second::shares(), "li_sound": warnsound::info(), "on": live::ENABLED.load(std::sync::atomic::Ordering::Relaxed), "thargoid": live::THARGOID_ON.load(std::sync::atomic::Ordering::Relaxed), "foot": live::FOOT_ON.load(std::sync::atomic::Ordering::Relaxed), "debrief": live::DEBRIEF_ON.load(std::sync::atomic::Ordering::Relaxed), "debrief_rules": live::DEBRIEF_RULES.load(std::sync::atomic::Ordering::Relaxed), "pvp": live::PVP_ON.load(std::sync::atomic::Ordering::Relaxed), "lookout": live::LOOKOUT_ON.load(std::sync::atomic::Ordering::Relaxed), "lookout_always": live::LOOKOUT_ALWAYS.load(std::sync::atomic::Ordering::Relaxed), "pvp_shield": live::PVP_SHIELD.load(std::sync::atomic::Ordering::Relaxed), "pvp_build": live::PVP_BUILD.load(std::sync::atomic::Ordering::Relaxed), "windows": i.windows, "shown": i.shown, "gui": i.gui, "error": i.error, "look": live::LOOKINFO.lock().map(|l| l.clone()).unwrap_or_default(), "preview": live::PREVIEW.load(std::sync::atomic::Ordering::Relaxed), "preview_of": live::preview_name(live::PREVIEW_OF.load(std::sync::atomic::Ordering::Relaxed)), "slingshot": slingshot::armed(), "slingshot_card": slingshot::CARD_ON.load(std::sync::atomic::Ordering::Relaxed), "waypoints": waypoints::armed(), "waypoints_auto": waypoints::AUTO_ON.load(std::sync::atomic::Ordering::Relaxed), "waypoints_rows": waypoints::rows(), "waypoints_heading_up": waypoints::map::HEADING_UP.load(std::sync::atomic::Ordering::Relaxed), "waypoints_smooth": waypoints::SMOOTH_ON.load(std::sync::atomic::Ordering::Relaxed), "waypoints_zoom_auto": waypoints::map::ZOOM_AUTO.load(std::sync::atomic::Ordering::Relaxed), "waypoints_online": waypoints::names::ONLINE_ON.load(std::sync::atomic::Ordering::Relaxed) })
}

fn settings_file(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    // GRAVITAS_DATA_DIR: another folder for the settings (the tests use it, so they never touch a player's own settings)
    if let Some(d) = crate::devenv::var_os("GRAVITAS_DATA_DIR").filter(|d| !d.is_empty()) { return Some(std::path::PathBuf::from(d).join("settings.json")); }
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

fn read_settings(_app: &tauri::AppHandle) -> serde_json::Value {
    store::read()
}

/// A yes/no setting, `default` when it was never saved.
fn load_flag(app: &tauri::AppHandle, key: &str, default: bool) -> bool {
    read_settings(app).get(key).and_then(|b| b.as_bool()).unwrap_or(default)
}

fn save_setting(_app: &tauri::AppHandle, key: &str, on: bool) {
    store::set(&[(key, serde_json::json!(on))]);
}

/// One GRAVITAS at a time: a second start (also the one after an update) leaves at once.
fn only_one() -> bool {
    if crate::devenv::var("GRAVITAS_MULTI").is_some() { return true; } // (a developer test next to the real app)
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\GRAVITAS-app-single"));
        std::mem::forget(h); // (kept for as long as the process lives)
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // a second start (the Start menu, a shortcut): the one that runs brings its window back, then this one leaves
            if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, w!("Local\\GRAVITAS-app-show")) {
                let _ = SetEvent(ev);
            }
            return false;
        }
        if let Ok(ev) = CreateEventW(None, false, false, w!("Local\\GRAVITAS-app-show")) {
            let raw = ev.0 as usize;
            std::thread::spawn(move || {
                use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
                use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
                loop {
                    if WaitForSingleObject(HANDLE(raw as *mut _), INFINITE) == WAIT_OBJECT_0 {
                        store::log("second start: show the window");
                        menu::request_show_main();
                    } else {
                        break; // (a failed wait must not spin the CPU)
                    }
                }
            });
        }
        true
    }
}

fn main() {
    webview_check::require(); // (no WebView2: one message box, then leave)
    guard::install_panic_log();
    if !only_one() {
        return;
    }
    let shared: Shared = Arc::new(Mutex::new(journal::State::default()));
    let for_thread = shared.clone();
    let for_map = shared.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(calm::plugin())
        .on_page_load(|wv, p| { if wv.label() == "main" && matches!(p.event(), tauri::webview::PageLoadEvent::Finished) { splash::close(); } })   // (the start-up logo goes once the main page has loaded)
        .manage(shared)
        .setup(move |app| {
            let handle = app.handle().clone();
            let _ = menu::APP.set(handle.clone());
            if !appprefs::started_hidden() { splash::show(); }   // the start-up logo (not when Windows started the app hidden in the tray)
            if let Some(w) = app.get_webview_window("main") { menu::set_visible(&w, true); }   // (the low memory level from the first moment)
            if appprefs::started_hidden() {   // started by Windows at sign-in: stay in the tray until the player opens the window
                if let Some(w) = app.get_webview_window("main") { let _ = w.hide(); menu::set_visible(&w, false); }
            }
            let _ = appprefs::autostart_remove();   // an older version may have left a start-with-Windows entry: delete it (nothing else is touched)
            updater::start(handle.clone(), true);
            start_occlusion_watch(handle.clone());
            {
                use tauri::menu::{MenuBuilder, MenuItemBuilder};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
                let show = MenuItemBuilder::with_id("show", "Show GRAVITAS").build(app)?;
                let menu_item = MenuItemBuilder::with_id("menu", "GRAVITAS menu").build(app)?;
                let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
                let tray_menu = MenuBuilder::new(app).items(&[&show, &menu_item, &quit]).build()?;
                let mut tray = TrayIconBuilder::new().tooltip(format!("GRAVITAS {}", updater::CURRENT)).menu(&tray_menu).show_menu_on_left_click(false)
                    .on_menu_event(|app, ev| match ev.id().as_ref() {
                        "show" => { store::log("tray: Show GRAVITAS"); menu::show_main(app) }
                        "menu" => { store::log("tray: menu"); menu::request_toggle() }
                        "quit" => quit_app(app),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, ev| {
                        match ev {
                            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => { store::log("tray: click"); menu::show_main(tray.app_handle()) }
                            _ => {}
                        }
                    });
                if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
                let icon = tray.build(app)?;
                let _ = TRAY.set(icon); // (kept for as long as the app lives)
            }
            if let Some(p) = settings_file(&handle) {
                let _ = FRESH.set(!p.exists()); // (before anything writes: a first install has no settings file yet)
                if let Some(d) = p.parent() { history::init(d.join("combats.json")); history::init_hunts(d.join("hunts.json")); /* DEBRIEF records are NOT saved to disk (Burak, 4 Dec 2026): no history::init_debriefs, so DHIST stays None and no debriefs.json is ever written. Since 9 Dec 2026 Debrief keeps no record at all (no report window, host.rs never starts one), so the db_* commands find nothing. */ }
                store::init(p);
            }
            // SLINGSHOT: its star list is big, so it lives in the local (not roaming) data folder; before the Journal reader, which feeds it
            slingshot::CARD_ON.store(load_flag(&handle, "slingshot_card", true), std::sync::atomic::Ordering::Relaxed);
            let sl_dir = match crate::devenv::var_os("GRAVITAS_DATA_DIR").filter(|d| !d.is_empty()) { Some(d) => Some(std::path::PathBuf::from(d)), None => handle.path().app_local_data_dir().ok() };
            {
                let set = read_settings(&handle);
                slingshot::setting_loaded(set.get("slingshot_fuel_pct").and_then(|v| v.as_u64()), set.get("slingshot_find_fuel").and_then(|v| v.as_bool()), set.get("slingshot_card_name").and_then(|v| v.as_bool()));
            }
            // SECOND SCREEN: its key file and its copy live in the same local folder. Off by default: then nothing is read or started (before the Journal readers)
            if let Some(d) = &sl_dir { second::init(d.clone(), read_settings(&handle).get(second::KEY).unwrap_or(&serde_json::Value::Null)); }
            if let Some(d) = sl_dir { slingshot::init(d); }
            // WAYPOINTS: its list lives in the app's own data folder (with a copy in GRAVITAS-backup, store.rs)
            {
                let set = read_settings(&handle);
                waypoints::settings_loaded(set.get("waypoints_mode").and_then(|v| v.as_bool()), set.get("waypoints_auto").and_then(|v| v.as_bool()), set.get("waypoints_rows").and_then(|v| v.as_u64()), set.get("waypoints_heading_up").and_then(|v| v.as_bool()), set.get("waypoints_smooth").and_then(|v| v.as_bool()), set.get("waypoints_online").and_then(|v| v.as_bool()), set.get("waypoints_trail").and_then(|v| v.as_bool()));
                waypoints::map::ZOOM_AUTO.store(set.get("waypoints_zoom_auto").and_then(|v| v.as_bool()).unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
                if let Some(d) = store::dir() { waypoints::init(d); }
            }
            if !load_flag(&handle, "auto_update", true) {
                if let Ok(mut s) = updater::STATE.lock() { if let Some(u) = s.as_mut() { u.auto = false; } }
            }
            let hover = false; // (the hide-while-the-mouse-is-over feature is gone: Burak, 16 Nov)
            live::HOVER_HIDE.store(hover, std::sync::atomic::Ordering::Relaxed);
            if let Some(l) = read_settings(&handle).get("lang").and_then(|v| v.as_str()) { if let Ok(mut g) = live::LANG.lock() { *g = l.to_string(); } }
            // (the modes come on by themselves now: all three are on until the player turns one off)
            live::ENABLED.store(load_flag(&handle, "combat", true), std::sync::atomic::Ordering::Relaxed);
            live::THARGOID_ON.store(load_flag(&handle, "thargoid_mode", true), std::sync::atomic::Ordering::Relaxed);
            live::FOOT_ON.store(load_flag(&handle, "foot_mode", true), std::sync::atomic::Ordering::Relaxed);
            // DEBRIEF follows keys: off until the player turns it on, and its observations too
            live::DEBRIEF_ON.store(load_flag(&handle, "debrief_mode", false), std::sync::atomic::Ordering::Relaxed);
            live::DEBRIEF_RULES.store(load_flag(&handle, "debrief_rules", false), std::sync::atomic::Ordering::Relaxed);
            // PVP mode follows nothing until it is switched on; the build is in the file unless the player says otherwise
            live::PVP_ON.store(load_flag(&handle, "pvp_mode", false), std::sync::atomic::Ordering::Relaxed);
            live::LOOKOUT_ON.store(load_flag(&handle, "lookout_mode", false), std::sync::atomic::Ordering::Relaxed);
            live::LOOKOUT_ALWAYS.store(load_flag(&handle, "lookout_always", false), std::sync::atomic::Ordering::Relaxed);
            {
                let saved = read_settings(&handle);
                warnsound::ON.store(saved.get("li_sound").and_then(|v| v.as_bool()).unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
                warnsound::set_pick(saved.get("li_sound_pick").and_then(|v| v.as_str()).unwrap_or(warnsound::DEFAULT_PICK));
                warnsound::set_volume(saved.get("li_sound_volume").and_then(|v| v.as_u64()).unwrap_or(u64::from(warnsound::DEFAULT_VOLUME)));
            }
            live::PVP_SHIELD.store(load_flag(&handle, "pvp_shield", false), std::sync::atomic::Ordering::Relaxed);
            live::PVP_BUILD.store(load_flag(&handle, "pvp_build", true), std::sync::atomic::Ordering::Relaxed);
            live::start();
            mapwin::start(handle.clone(), for_map.clone());
            mapfeed::start(handle.clone());
            pairing::start(handle.clone());
            app.manage(overlay::Overlay::start(hover));
            logbook::load(); // (the player's Logbook switch, before the reader's first read)
            std::thread::spawn(move || guard::keep_running("journal", || {
                let mut tail = journal::Tail::new();
                tail.book = true; // the one reader that feeds the Logbook (logbook.rs)
                let mut n: u32 = 0;
                let mut running = false;
                let mut far = false;
                loop {
                    if n % SECOND_EVERY == 0 { second::tick(); } // (one look at a flag while Second Screen is off)
                    let mut changed = tail.poll();
                    if n % PROCESS_EVERY == 0 {
                        let r = gameproc::running();
                        if r != running {
                            running = r;
                            changed = true;
                            if r { slingshot::game_started(); }
                        }
                    }
                    n = n.wrapping_add(1);
                    tail.state.game_running = running;
                    // SECOND SCREEN: a gaming PC tells its state, a second screen's page gets that one instead of this PC's own (second/gate.rs)
                    let screen = second::is_screen();
                    if std::mem::replace(&mut far, screen) && !screen { changed = true; }
                    second::tell_state(&tail.state, changed);
                    updater::GAME_RUNNING.store(running, std::sync::atomic::Ordering::Relaxed);
                    if changed || n == 1 {
                        if let Ok(mut s) = for_thread.lock() {
                            *s = tail.state.clone();
                        }
                        if !screen { let _ = handle.emit("journal-state", tail.state.clone()); }
                    }
                    std::thread::sleep(POLL);
                }
            }));
            Ok(())
        })
        .on_window_event(|window, event| {
            // (Edit HUD's drawer goes with the menu when it is dragged or folded)
            if window.label() == "menu" && matches!(event, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)) { menu::tell_editor(window.app_handle()); }
            // the app's window is never destroyed: the close button and Alt+F4 take it to the tray (Quit is in the tray's menu)
            if window.label() == "main" {
                // the window got the focus (the player came back from the game): awake at once, not at the next look of the watch
                if let tauri::WindowEvent::Focused(true) = event {
                    if OCC_HID.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        if let Some(w) = window.app_handle().get_webview_window("main") { menu::set_visible(&w, true); }
                    }
                }
                // minimised to the taskbar: the page is told it is hidden (and suspended) like in the tray; back up: it wakes
                if let tauri::WindowEvent::Resized(_) = event {
                    if let Some(w) = window.app_handle().get_webview_window("main") {
                        let min = w.is_minimized().unwrap_or(false);
                        static WAS_MIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                        if WAS_MIN.swap(min, std::sync::atomic::Ordering::SeqCst) != min { menu::set_visible(&w, !min); }
                    }
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if !appprefs::close_to_tray() { quit_app(window.app_handle()); return; }   // (the player turned "keep running in the tray" off: closing quits)
                    api.prevent_close();
                    let _ = window.hide();
                    if let Some(w) = window.app_handle().get_webview_window("main") { menu::set_visible(&w, false); }
                    if menu::is_open() { menu::close_quiet(); } // (the menu and Edit HUD end with the window: no made-up data is left on the game)
                }
            }
            // the GRAVITAS MAP window tells its page whether it is the window in front (the page slows its drawing when it is not)
            if window.label() == "mapsite" {
                if let tauri::WindowEvent::Focused(f) = event {
                    if let Some(w) = window.app_handle().get_webview_window("mapsite") {
                        let _ = w.eval(&format!("window.__gvFocus={f};try{{dispatchEvent(new Event('pointermove'))}}catch(e){{}}"));
                    }
                }
            }
            // Alt+F4 on the menu or the editor must not destroy them (the menu would then think it is still open): it closes the menu as the key does
            if window.label() == "menu" || window.label() == "editor" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    menu::close_quiet();
                }
            }
        })
        .invoke_handler({
            // SECOND SCREEN: on a second screen the pages' commands go to the gaming PC (second/gate.rs, second/table.rs). Else one look at a flag
            let here: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![second_state, second_pair, second_press, second_cancel, second_on, second_way, second_remove, second_act, second_live, mine_here, mine_names, mine_system, mine_search, mine_stop, mine_past, get_state, overlay_info, overlay_set_test, overlay_set_hover_hide, combat_set, mode_set, combat_preview, combat_info, combat_settings, combat_setting, combat_action, menu_toggle, menu_close, hotkeys_get, whatsnew_state, whatsnew_seen, update_status, store_build, update_check, update_install, set_auto_update, hotkey_conflicts, hotkeys_capture, save_text_file, save_png_file, bgs_import_csv, bgs_edit, bgs_twins, bgs_twins_fix, bgs_twins_undo, bgs_delete_snapshot, combat_op, combat_extra, editor_rects, editor_ping, editor_typing, ship_names_list, set_hud_language, hide_to_tray, edit_hud, edit_hud_state, menu_rect, menu_room, menu_raise, menu_collapse, past_list, past_report, past_show, past_delete, past_undo, past_fav, th_list, th_report, th_show, th_delete, th_undo, th_fav, db_list, db_get, db_show, db_delete, db_undo, db_fav, db_binds, pvp_list, pvp_get, pvp_folder, pvp_text, pvp_pairs, pvp_pair_get, map_get, map_set, map_open_site, pair_status, pair_kick, pair_stop, pair_open_browser, pair_link_code, visits_list, visits_index, visits_month, visits_find, visits_forget, visits_keep_set, bgs_get, bgs_scan, bgs_commit, bgs_snapshots, bgs_snapshot, bgs_tick_windows, bgs_names_import_csv, bgs_names_set, bgs_names_get, bgs_settings_set, bgs_pop_refresh, bgs_fmap_get, bgs_fmap_refresh, bgs_fmap_bodies, bgs_handoff_take, show_main_bgs, bgs_export_csv, bgs_forget, diagnostic_report, send_feedback, prefs_get, theme_get, theme_set, autostart_set, tray_pref_set, settings_export, settings_import, folder_open, drift_flag, open_licences, logbook_get, logbook_set, jlib_dir, jlib_suggest, jlib_near, jlib_hist_look, jlib_hist_rows, jlib_hist_files, jlib_merits_look, jlib_ask, jlib_poll, jlib_stop, jlib_volume, jlib_volume_since, jlib_ask_tail, jlib_lines, jlib_lines_at, jlib_line, jlib_vmatch, jlib_idle, jlib_start, jlib_close, jlib_range, jlib_folders_set, jlib_pick_folder, sling_view, sling_plan, sling_import, sling_action, sling_fetch, sling_fetch_stop, sling_map, sling_setting, sling_names, sling_run_picture, sling_run_folder, wp_all, wp_suggest, wp_live, wp_add, wp_add_place, wp_shape, wp_scan, wp_scan_view, wp_picture, wp_edge, wp_save_here, wp_update, wp_delete, wp_dup, wp_use_here, wp_set_guide, wp_next, wp_clear, wp_import, wp_export, wp_parse, wp_setting, li_sound_set, li_sound_test, wp_trail, wp_trail_clear, wp_site, jlib_figlog_look, jlib_stats_look, jlib_money_look, jlib_money_rows];
            move |inv| match second::gate::turn(inv) { Some(inv) => here(inv), None => true }
        })
        .build(tauri::generate_context!())
        .expect("error while building GRAVITAS")
        .run(|_app, event| {
            // however the app ends, the tray icon goes with it (a static is never dropped, and Windows 10 keeps a dead icon until the mouse passes over it)
            if let tauri::RunEvent::Exit = event { remove_tray_icon(); waypoints::closing(); }
        });
}

#[cfg(test)]
mod capability_tests {
    /// The windows that show a page from the internet (the map windows) must never get a capability: no "remote" key, and no mention of their labels.
    #[test]
    fn the_capability_never_reaches_a_remote_page() {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities/default.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        assert!(v.get("remote").is_none(), "capabilities/default.json must not have a remote key");
        let wins: Vec<&str> = v["windows"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
        for w in ["mapsite", "sysmap"] { assert!(!wins.contains(&w), "{w} must not have a capability"); }
        assert!(!t.contains("\"mapsite\"") && !t.contains("\"sysmap\""));
        for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/capabilities")).unwrap().flatten() {
            let s = std::fs::read_to_string(e.path()).unwrap_or_default();
            assert!(!s.contains("\"remote\"") && !s.contains("mapsite") && !s.contains("sysmap"), "{:?}", e.path());
        }
    }
}
