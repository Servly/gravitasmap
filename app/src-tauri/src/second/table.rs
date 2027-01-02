//! Every command of the app has ONE class on a second screen (notes/g2g-design-2.md), and the ones a second screen may ask are written out here one by one, each value
//! checked before anything runs. This list is the border: what is not on it is refused, on the second screen and once more on the gaming PC. A test fails when
//! main.rs has a command without a class.
//! The answers come from the same functions of main.rs that the gaming PC's own window calls, and are written the same way, so they are the same bytes.
use super::args::{out, Args, Bad, Reply};
use crate::{jlib, mining};

/// On which thread the gaming PC answers (serve.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// from memory or one small file: in the order they were asked
    Light,
    /// reads much: one at a time
    Slow,
    /// may wait for a server
    Net,
    /// the HUD as it is now, from memory: nothing else is ever in front of it
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// the gaming PC answers
    Ask(Kind),
    /// about this device or this program: carried out here
    Here,
    /// changes something on the gaming PC, when the player's switch there allows it (acts.rs)
    Does(Kind),
    /// only in front of the gaming PC
    There,
}

macro_rules! asks { ($a:ident: $( $name:ident $kind:ident => $e:expr; )*) => {
    pub const ASKS: &[(&str, Kind)] = &[$( (stringify!($name), Kind::$kind) ),*];
    /// The gaming PC's answer. None: not a question it answers.
    pub fn answer(name: &str, $a: &Args) -> Option<Result<Reply, Bad>> {
        match name { $( stringify!($name) => Some((|| Ok($e))()), )* _ => None }
    }
} }

/// A second screen's own numbers for Mining, apart from this PC's own (mining/net.rs): one page's Stop never stops the other one's search.
fn theirs(no: u64) -> u64 { (no & (mining::net::FAR - 1)) | mining::net::FAR }

fn far_dir(rev: Option<u64>, force: Option<bool>, live: Option<bool>) -> serde_json::Value { jlib::opened(jlib::FAR); jlib::dir(rev, force, live) }

asks! { a:
    // Live (hud_send.rs)
    live_frame Live => out(&super::hud_send::frame(a.number("rev")?));
    live_map Slow => out(&super::hud_send::map(a.number("id")?));
    // home, the modes, records
    combat_info Light => out(&crate::combat_info());
    combat_settings Light => out(&crate::combat_settings());
    combat_extra Light => out(&crate::combat_extra());
    ship_names_list Light => out(&crate::ship_names_list());
    hotkeys_get Light => out(&crate::hotkeys_get());
    hotkey_conflicts Light => out(&crate::hotkey_conflicts());
    drift_flag Light => out(&crate::drift_flag());
    past_list Light => out(&crate::past_list(a.lang()?));
    past_report Light => out(&crate::past_report(a.value("t0")?, a.lang()?));
    th_list Light => out(&crate::th_list(a.lang()?));
    th_report Light => out(&crate::th_report(a.value("t0")?, a.lang()?));
    db_list Light => out(&crate::db_list(a.lang()?));
    db_get Light => out(&crate::db_get(a.value("t0")?, a.lang()?));
    db_binds Light => out(&crate::db_binds());
    pvp_list Slow => out(&crate::pvp_list());
    pvp_get Slow => out(&crate::pvp_get(a.text("name", 200)?, a.lang()?));
    pvp_text Slow => out(&crate::pvp_text(a.text("name", 200)?));
    map_get Light => out(&crate::map_get());
    pair_status Net => match crate::menu::APP.get() { Some(app) => out(&crate::pairing::status_far(app)), None => return Err(Bad) };
    logbook_get Light => out(&crate::logbook_get(a.may_number("after")?));
    // Visits
    visits_list Slow => out(&crate::visits_list());
    visits_index Light => out(&crate::visits_index(a.may_number("rev")?));
    visits_month Light => out(&crate::visits_month(a.text("m", 7)?));
    visits_find Slow => out(&crate::visits_find(a.text("q", 200)?, a.may_number("limit")?.map(|n| n.min(1000) as u32)));
    // BGS
    bgs_get Light => out(&crate::bgs_get());
    bgs_snapshots Light => out(&crate::bgs_snapshots(a.may_number("n")?.map(|n| n.min(100_000) as u32), a.may_text("month", 7)?));
    bgs_snapshot Light => out(&crate::bgs_snapshot(a.text("id", 60)?));
    bgs_tick_windows Slow => out(&crate::bgs_tick_windows());
    bgs_names_get Light => out(&crate::bgs_names_get());
    // (what a page asks by itself when it opens: the public numbers are looked up when they are old. By a press, `force`, it is an action: `changes`)
    bgs_pop_refresh Net => out(&crate::bgs_pop_refresh(a.flag("force")?));
    bgs_fmap_refresh Net => out(&crate::bgs_fmap_refresh(a.flag("force")?));
    bgs_fmap_get Light => out(&crate::bgs_fmap_get());
    bgs_fmap_bodies Net => out(&crate::bgs_fmap_bodies(a.text("system", 200)?));
    bgs_twins Slow => out(&crate::bgs_twins());
    bgs_export_csv Slow => out(&crate::bgs_export_csv());
    // the Detailed Logbook
    jlib_dir Light => out(&far_dir(a.may_number("rev")?, a.may_flag("force")?, a.may_flag("live")?));
    jlib_start Light => out(&crate::jlib_start());
    jlib_suggest Light => out(&crate::jlib_suggest(a.text("text", 400)?, a.may_number("max")?.map(|n| n.min(200) as u32)));
    jlib_near Slow => out(&crate::jlib_near(a.text("text", 400)?));
    jlib_ask Light => out(&jlib::ask_start(&a.value("q")?, jlib::FAR));
    jlib_poll Light => out(&crate::jlib_poll(a.number("id")?, a.may_number("from")?));
    jlib_stop Light => out(&crate::jlib_stop(a.number("id")?));
    jlib_idle Light => out(&jlib::idle(jlib::FAR));
    jlib_ask_tail Light => out(&crate::jlib_ask_tail(a.value("q")?, a.text("name", 200)?, a.number("from")?, a.number("ln")?));
    jlib_volume Slow => out(&crate::jlib_volume(a.text("name", 200)?, a.may_flag("fresh")?));
    jlib_volume_since Light => out(&crate::jlib_volume_since(a.text("name", 200)?, a.number("have")?, a.number("known")?));
    jlib_lines Light => out(&crate::jlib_lines(a.text("name", 200)?, a.number("from")?, a.number("count")?.min(5000)));
    jlib_lines_at Light => out(&crate::jlib_lines_at(a.text("name", 200)?, a.numbers("ns", 5000)?));
    jlib_line Light => out(&crate::jlib_line(a.text("name", 200)?, a.number("n")?));
    jlib_vmatch Slow => out(&crate::jlib_vmatch(a.text("name", 200)?, a.value("q")?, a.may_number("from")?));
    jlib_hist_look Slow => out(&crate::jlib_hist_look(a.value("a")?));
    jlib_hist_rows Light => out(&crate::jlib_hist_rows(a.number("id")?, a.number("from")?, a.number("n")?.min(5000)));
    jlib_hist_files Light => out(&crate::jlib_hist_files(a.value("a")?));
    jlib_merits_look Slow => out(&crate::jlib_merits_look(a.value("a")?));
    jlib_figlog_look Slow => { let v = a.value("a")?; if v["stop"] == true && jlib::open_here() { out(&serde_json::json!({ "ok": true })) } else { out(&crate::jlib_figlog_look(v)) } }; // (one page left does not stop the other's)
    jlib_stats_look Slow => out(&crate::jlib_stats_look(a.value("a")?));
    jlib_money_look Slow => out(&crate::jlib_money_look(a.value("a")?));
    jlib_money_rows Light => out(&crate::jlib_money_rows(a.value("a")?));
    // Slingshot
    sling_view Light => out(&crate::sling_view());
    sling_names Net => out(&crate::sling_names(a.text("text", 200)?));
    // Waypoints
    wp_all Light => out(&crate::wp_all());
    wp_live Light => out(&crate::wp_live());
    wp_trail Light => out(&crate::wp_trail(a.number("since")?, a.number("epoch")?));
    wp_scan_view Light => out(&crate::wp_scan_view(a.number("id")?));
    wp_site Light => out(&crate::wp_site(a.text("body", 200)?));
    wp_export Light => out(&crate::wp_export(a.text("kind", 10)?));
    wp_suggest Net => out(&crate::wp_suggest(a.text("kind", 20)?, a.text("text", 200)?, a.text("system", 200)?, a.flag("online")?));
    // Mining
    mine_here Light => out(&crate::mine_here(a.number("rev")?));
    mine_past Slow => out(&crate::mine_past(a.number("stamp")?));
    mine_names Net => out(&mining::names(&a.text("text", 200)?, a.flag("online")?, theirs(a.number("no")?)));
    mine_system Net => out(&mining::system(&a.text("name", 200)?, a.number("id")?, a.flag("force")?, theirs(a.number("no")?)));
    mine_search Net => out(&mining::search(&a.value("q")?, a.flag("force")?, theirs(a.number("no")?)));
    mine_stop Light => out(&crate::mine_stop(theirs(a.number("no")?)));
}

/// Carried out on this device: this program, this window, this disk. `get_state` is answered here from what the gaming PC tells by itself (gate.rs).
/// pvp_pairs and pvp_pair_get only work on the files the page hands them.
pub const HERE: &[&str] = &["get_state", "second_state", "second_pair", "second_press", "second_cancel", "second_on", "second_way", "second_remove", "second_act", "second_live", "overlay_info", "overlay_set_test", "overlay_set_hover_hide",
    "menu_toggle", "menu_close", "menu_rect", "menu_room", "menu_raise", "menu_collapse", "editor_rects", "editor_ping", "editor_typing", "edit_hud_state", "map_open_site", "li_sound_test", "whatsnew_state",
    "whatsnew_seen", "update_status", "update_check", "update_install", "set_auto_update", "store_build", "save_text_file", "save_png_file", "set_hud_language", "theme_get", "theme_set", "hide_to_tray",
    "sling_map", "prefs_get", "autostart_set", "tray_pref_set", "diagnostic_report", "send_feedback", "open_licences", "wp_parse", "show_main_bgs", "bgs_handoff_take", "hotkeys_capture",
    "pvp_pairs", "pvp_pair_get"];

pub const THERE: &[&str] = &["combat_preview", "sling_run_picture", "edit_hud", "past_show", "th_show", "db_show", "pvp_folder", "sling_run_folder", "folder_open", "pair_kick", "pair_stop", "pair_open_browser", "pair_link_code", "visits_forget",
    "bgs_forget", "bgs_delete_snapshot", "bgs_import_csv", "bgs_names_import_csv", "wp_import", "sling_import", "sling_fetch", "sling_fetch_stop", "settings_export", "settings_import", "jlib_folders_set",
    "jlib_pick_folder", "jlib_close"];

/// In which line a question waits. A Live question of the Logbook reads only what the Journal has gained, but with a long list of names each new line is looked through for
/// every one of them: such a one waits with the slow ones and holds nobody up.
pub fn line(name: &str, args: &[u8]) -> Option<Kind> {
    match class(name)? { Class::Ask(Kind::Light) if name == "jlib_ask_tail" && args.len() > 600 => Some(Kind::Slow), Class::Ask(k) | Class::Does(k) => Some(k), _ => None }
}

/// Is it an action: a press that changes something on the gaming PC?
pub fn changes(name: &str, force: bool) -> bool { matches!(class(name), Some(Class::Does(_))) || (force && matches!(name, "bgs_pop_refresh" | "bgs_fmap_refresh")) }

/// The class of a command, None: it has none, so it is refused.
pub fn class(name: &str) -> Option<Class> {
    if let Some(a) = ASKS.iter().find(|a| a.0 == name) { return Some(Class::Ask(a.1)); }
    if let Some(a) = super::acts::ACTS.iter().find(|a| a.0 == name) { return Some(Class::Does(a.1)); }
    let is = |l: &[&str]| l.contains(&name);
    if is(HERE) { Some(Class::Here) } else if is(THERE) { Some(Class::There) } else { None }
}
