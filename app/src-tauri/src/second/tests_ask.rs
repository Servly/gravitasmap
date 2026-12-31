//! The pages' questions: the class of every command, the turn in front of Tauri's own handler, and questions over a real connection on 127.0.0.1.
use super::gate::{say, state_of, turn_to};
use super::table::{answer, class, Class, ASKS, HERE, THERE};
use super::acts::{act, setting, ACTS};
use super::tests::*;
use super::*;
use super::args::{no_user, Args, User};
use crate::g2g::ask::{Asker, How, No, Question, MAX_ANSWER, MAX_ASK, OPEN, SLOW};
use crate::g2g::frame::Msg;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// Every name main.rs hands to Tauri.
fn commands() -> Vec<String> {
    let s = include_str!("../main.rs");
    let a = s.find("generate_handler![").unwrap() + 18;
    s[a..a + s[a..].find(']').unwrap()].split(',').map(|x| x.trim().to_string()).collect()
}

#[test]
fn every_command_has_exactly_one_class() {
    let all = commands();
    assert!(all.len() > 180);
    let none: Vec<_> = all.iter().filter(|c| class(c).is_none()).collect();
    assert!(none.is_empty(), "a new command needs a class in second/table.rs (what may a second screen do with it?): {none:?}");
    let mut names: Vec<&str> = ASKS.iter().chain(ACTS).map(|a| a.0).chain(HERE.iter().chain(THERE).copied()).collect();
    // (Live's two questions come from the second screen's own code, hud_show.rs: no page has them)
    const NO_PAGE: [&str; 2] = ["live_frame", "live_map"];
    for n in &names { assert!(all.iter().any(|c| c == n) != NO_PAGE.contains(n), "{n} is no command any more, or is one now"); }
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n, "a command has two classes");
    assert!(class("get_state2").is_none() && class("").is_none());
}

/// The list of what may be changed, and what is on it with a value that would reach further.
#[test]
fn an_action_does_only_what_the_list_says() {
    let a = |v: Value| Args::of(&serde_json::to_vec(&v).unwrap()).unwrap();
    for (n, _) in ACTS { assert!(answer(n, &a(json!({}))).is_none(), "{n} is a question too"); }
    for n in HERE.iter().chain(THERE) { assert!(act(n, &a(json!({}))).is_none(), "{n} is carried out"); }
    for (n, v) in [("bgs_settings_set", json!({"key": "shots_dir", "value": "C:\\"})), ("sling_action", json!({"what": "copy"})), ("combat_action", json!({"name": "hide"})), ("combat_action", json!({"name": "report"})), ("combat_action", json!({"name": "flip"})),
        ("combat_op", json!({"name": "hotkey", "value": {"job": "menu", "text": "A"}})), ("combat_op", json!({"name": "nudge", "value": {"key": "feed", "dx": 1, "dy": 1}})), ("combat_op", json!({"name": "reset", "value": {"key": "nothing"}})), ("combat_op", json!({"name": "profile.save", "value": " "})),
        ("combat_setting", json!({"key": "look_btn", "value": "m4"})), ("combat_setting", json!({"key": "front", "value": false})), ("combat_setting", json!({"key": "win.feed.x", "value": 5})), ("combat_setting", json!({"key": "win", "value": {}})), ("combat_setting", json!({"key": "win.feed", "value": {}})),
        ("combat_setting", json!({"key": "made.up", "value": 1})), ("combat_setting", json!({"key": "rows", "value": "9"})), ("combat_setting", json!({"key": "win.feed.colour", "value": "x".repeat(61)})), ("map_set", json!({"key": "w", "value": 9e9})), ("li_sound_set", json!({"key": "file", "value": "x"})),
        ("sling_plan", json!({"dest": "Sol", "range": -1.0, "mult": 4.0})), ("mode_set", json!({"name": "store", "on": true})), ("wp_update", json!({"id": -1, "field": "note", "value": "x"})), ("bgs_names_set", json!({"list": [1]}))] {
        assert_eq!(act(n, &a(v.clone())).unwrap(), Err(super::args::Bad), "{n} {v}");
    }
    for (k, v) in [("rows", json!(9)), ("sort", json!("s")), ("win.feed.on", json!(false)), ("win.feed.colour", json!("#ffffff")), ("win.feed.shape", json!([0, 0, 100, 100])), ("order", json!(["Python"]))] { assert!(setting(k.into(), v).is_ok(), "{k}"); }
}

#[test]
fn only_what_is_asked_is_answered_and_only_with_whole_values() {
    let a = |j: &str| Args::of(j.as_bytes()).unwrap();
    for c in commands() {
        let asked = matches!(class(&c), Some(Class::Ask(_)));
        if !asked { assert!(answer(&c, &a("{}")).is_none(), "{c} is answered"); }
    }
    assert!(answer("no_such_thing", &a("{}")).is_none());
    // missing, wrong kind, too long
    for (n, j) in [("visits_month", "{}"), ("visits_month", r#"{"m":5}"#), ("visits_month", r#"{"m":"2026-12-and-more"}"#), ("wp_trail", r#"{"since":-1,"epoch":0}"#), ("wp_trail", r#"{"since":"1","epoch":0}"#),
        ("jlib_lines_at", r#"{"name":"x","ns":[1,"2"]}"#), ("mine_stop", r#"{"no":1.5}"#), ("wp_site", "{}")] { assert_eq!(answer(n, &a(j)).unwrap(), Err(super::args::Bad), "{n} {j}"); }
    assert!(answer("visits_find", &a(&format!(r#"{{"q":"{}"}}"#, "x".repeat(201)))).unwrap().is_err());
    assert!(Args::of(b"[1]").is_err() && Args::of(b"nonsense").is_err() && Args::of(b"\xff").is_err() && Args::of(b"null").is_ok());
    // a name that is a path finds nothing
    for bad in [r"..\\..\\settings.json", "C:\\\\Windows\\\\win.ini", "../x.gravitas", "x/../../y.gravitas"] {
        assert_eq!(answer("pvp_text", &a(&format!(r#"{{"name":"{bad}"}}"#))).unwrap().unwrap(), Ok(b"null".to_vec()), "{bad}");
        let v = answer("bgs_snapshot", &a(&format!(r#"{{"id":"{bad}"}}"#))).unwrap().unwrap().unwrap();
        assert!(!String::from_utf8(v).unwrap().contains("\"ok\":true"));
    }
}

#[test]
fn a_long_live_question_waits_with_the_slow_ones() {
    use super::table::{line, Kind};
    assert_eq!(line("jlib_ask_tail", br#"{"q":{"words":["gold"]},"name":"Journal.2026-12-01T000000.01.log","from":9,"ln":1}"#), Some(Kind::Light));
    assert_eq!(line("jlib_ask_tail", &[b' '; 601]), Some(Kind::Slow));
    assert_eq!((line("wp_live", &[b' '; 601]), line("jlib_merits_look", b"{}"), line("wp_add", b"{}"), line("nothing", b"")), (Some(Kind::Light), Some(Kind::Slow), Some(Kind::Light), None));
}

#[test]
fn an_answer_is_one_whole_value() {
    use super::args::one_value;
    let deep = |n: usize| "[".repeat(n) + &"]".repeat(n);
    for good in ["null", " 1 ", "\"a\\\"[[[\"", "{\"a\":[1,{\"b\":\"]\"}]}", &deep(90), &format!("\"{}\"", "[".repeat(500)), &format!("[{}1]", "[1],".repeat(500))] { assert!(one_value(good), "{good}"); }
    for bad in ["", " ", "1 2", "1,2", "{} []", "{\"a\":}", "[1,]", "NaN", "undefined", "'a'", "\"a", "[1", "/**/1", &deep(101), &deep(30_000)] { assert!(!one_value(bad), "{bad}"); }
}

#[test]
fn a_place_of_this_pc_does_not_name_its_user() {
    let who = User::of(r"C:\Users\Test Pilot", r"C:\Users\TESTPI~1");
    let to = |v: Value| serde_json::from_slice::<Value>(&no_user(serde_json::to_vec(&v).unwrap(), &who)).unwrap();
    for (p, want) in [(r"C:\Users\Test Pilot\Pictures", r"~\Pictures"), (r"c:\users\test pilot\Pictures", r"~\Pictures"), ("C:/Users/Test Pilot/Pictures", "~/Pictures"), (r"C:\Users\Test Pilot", "~"), (r"C:\Users\TESTPI~1\Pictures", r"~\Pictures"),
        (r"\\?\C:\Users\Test Pilot\x", r"\\?\~\x"), (r"\\PC\Users\Test Pilot\x", r"\\PC\Users\~\x"), (r"D:\Users\Test Pilot\Saved Games", r"D:\Users\~\Saved Games"), (r"D:\OneDrive - Test Pilot\Pictures", r"D:\OneDrive - ~\Pictures"), (r"E:\Test Pilot\x", r"E:\~\x"),
        // not his
        (r"C:\Users\Test Pilot2\x", r"C:\Users\Test Pilot2\x"), (r"D:\Games", r"D:\Games"), ("Test Pilot", "Test Pilot"), ("Fly safe, Test Pilot!", "Fly safe, Test Pilot!"), ("https://a.example/Test Pilot/1", "https://a.example/Test Pilot/1")] {
        assert_eq!(to(json!({"a": [p]})), json!({"a": [want]}), "{p}");
    }
    assert_eq!(to(json!({"g": json!({"p": r"C:\Users\Test Pilot\x"}).to_string()})), json!({"g": json!({"p": r"~\x"}).to_string()}), "a text that is JSON itself");
    // "\n" and the letters after it are no folder
    let nick = User::of(r"C:\Users\nick", "");
    let b = serde_json::to_vec(&json!("one\nick two")).unwrap();
    assert_eq!(no_user(b.clone(), &nick), b);
    let far = User::of(r"C:\Users\Ömer", r"C:\Users\MER~1");
    assert_eq!(no_user(serde_json::to_vec(r"C:\USERS\ÖMER\x C:\Users\ömer\x").unwrap(), &far), serde_json::to_vec(r"~\x ~\x").unwrap());
    let b = serde_json::to_vec(r"C:\Users\a").unwrap();
    assert_eq!(no_user(b.clone(), &User::of("", "")), b);
    assert!(!User::here().is_empty());
}

#[test]
fn what_the_page_is_told_never_looks_live_without_a_line() {
    let told = json!({"system": "Sol", "game_running": true});
    let v = state_of(told.clone(), (1, 0), None);
    assert!(v["system"] == "Sol" && v["game_running"] == true && v["link"] == 1 && v["link_other"].is_null());
    let v = state_of(told, (2, 77), None);
    assert!(v["system"] == "Sol" && v["game_running"] == false && v["link"] == 2 && v["link_t"] == 77);
    let v = state_of(Value::Null, (1, 0), Some("1.2.3".into()));
    assert!(v["system"] == "" && v["game_running"] == false && v["recent"] == json!([]) && v["link_other"] == "1.2.3", "{v}");
}

#[test]
fn a_page_that_shows_its_error_shows_a_sentence() {
    let all: Vec<_> = ["cut", "much", "there", "fault", "version", "off", "big", "places"].map(say).to_vec();
    for a in &all { assert!(a.len() > 15 && a.ends_with('.') && !a.contains("ss.err"), "{a}"); }
}

// ---------------------------------------------------------------- in front of Tauri's own handler, with a made-up window
mod turn {
    use super::*;
    use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};

    #[tauri::command]
    fn store_build() -> String { "this device".into() }
    #[tauri::command]
    fn visits_index(rev: Option<u64>) -> String { format!("own {rev:?}") }

    fn ask(w: &tauri::WebviewWindow<MockRuntime>, cmd: &str, body: Value) -> Result<InvokeResponseBody, Value> {
        get_ipc_response(w, tauri::webview::InvokeRequest { cmd: cmd.into(), callback: CallbackFn(0), error: CallbackFn(1), url: "http://tauri.localhost".parse().unwrap(), body: InvokeBody::Json(body),
            headers: Default::default(), invoke_key: INVOKE_KEY.to_string() })
    }
    fn json_of(r: Result<InvokeResponseBody, Value>) -> Result<String, Value> { r.map(|b| match b { InvokeResponseBody::Json(s) => s, _ => panic!("bytes") }) }

    /// The one place everything stands on: a command of the page goes to somebody else, comes back byte for byte, and the page's promise is kept or broken.
    #[test]
    fn a_page_s_command_is_turned_and_its_answer_comes_back() {
        let asker: Arc<Asker> = Default::default();
        let (a2, a3) = (asker.clone(), asker.clone());
        let same = Arc::new(AtomicBool::new(true));
        let same2 = same.clone();
        let here: fn(tauri::ipc::Invoke<MockRuntime>) -> bool = tauri::generate_handler![store_build, visits_index];
        let app = mock_builder().invoke_handler(move |inv| match turn_to(inv, &a2, same2.load(SeqCst)) { Some(inv) => here(inv), None => true }).build(mock_context(noop_assets())).unwrap();
        let w = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
        assert_eq!(json_of(ask(&w, "store_build", json!({}))), Ok("\"this device\"".into()), "what is about this device stays here");
        assert_eq!(json_of(ask(&w, "visits_index", json!({"rev": 3}))), Err(json!(say("cut"))), "no line: at once, and never this PC's own data");
        assert_eq!(json_of(ask(&w, "visits_forget", json!({}))), Err(json!(say("there"))));
        assert_eq!(json_of(ask(&w, "made_up", json!({}))), Err(json!(say("there"))));
        // a gaming PC
        let t = std::thread::spawn(move || {
            a3.up(Some(std::thread::current()));
            let mut seen = Vec::new();
            while seen.len() < 7 {
                std::thread::park_timeout(Duration::from_millis(5));
                let Some(Msg::Ask { id, name, args }) = a3.next() else { continue };
                seen.push((name, String::from_utf8(args).unwrap()));
                match seen.len() {
                    1 => { a3.take(id, How::More, b"{\"b\":1.50,".to_vec()).unwrap(); a3.take(id, How::Last, "\"a\":\"\u{dc}\"}".into()).unwrap(); }
                    2 => a3.take(id, How::Error, b"\"sl.err.card\"".to_vec()).unwrap(),
                    // (a gaming PC that is not ours: two values, half a one, one that nests without end, no text at all)
                    3 => a3.take(id, How::Last, b"1,alert(1)".to_vec()).unwrap(),
                    4 => a3.take(id, How::Last, b"{\"items\":[".to_vec()).unwrap(),
                    5 => a3.take(id, How::Last, [vec![b'['; 5000], vec![b']'; 5000]].concat()).unwrap(),
                    6 => a3.take(id, How::Error, vec![b'"', 0xff, b'"']).unwrap(),
                    _ => a3.up(None), // (cut with the question open)
                }
            }
            seen
        });
        while asker.ask_is_down() { std::thread::sleep(Duration::from_millis(2)); }
        assert_eq!(json_of(ask(&w, "visits_index", json!({"rev": 3}))), Ok("{\"b\":1.50,\"a\":\"\u{dc}\"}".into()), "byte for byte, not read and written again");
        same.store(false, SeqCst);
        assert_eq!(json_of(ask(&w, "visits_index", json!({"rev": 3}))), Err(json!(say("version"))));
        same.store(true, SeqCst);
        // (an action beyond a question's size: said as not done, and nothing goes over the line)
        assert_eq!(json_of(ask(&w, "bgs_commit", json!({"snapshot": "x".repeat(70_000)}))), Err(json!(say("big"))));
        assert_eq!(json_of(ask(&w, "jlib_near", json!({"text": "x"}))), Err(json!("sl.err.card")), "the command's own error");
        for _ in 0..4 { assert_eq!(json_of(ask(&w, "wp_all", json!({}))), Err(json!(say("fault")))); }
        assert_eq!(json_of(ask(&w, "wp_live", json!({}))), Err(json!(say("cut"))));
        let mut seen = t.join().unwrap();
        assert!(seen.drain(2..6).all(|q| q.0 == "wp_all"));
        assert_eq!(seen, [("visits_index".to_string(), "{\"rev\":3}".to_string()), ("jlib_near".into(), "{\"text\":\"x\"}".into()), ("wp_live".into(), "{}".into())]);
    }
}

// ---------------------------------------------------------------- over a connection
type Got = Result<Result<Vec<u8>, Vec<u8>>, No>;
fn ask(a: &Asker, name: &str, args: &str, slow: bool) -> Receiver<Got> { let (tx, rx) = channel(); a.ask(name, args.as_bytes().to_vec(), slow, Box::new(move |r| { let _ = tx.send(r); })); rx }
fn got(rx: &Receiver<Got>) -> Got { rx.recv_timeout(Duration::from_secs(10)).expect("every question ends") }
fn pair(tag: &str, version: &'static str) -> (Dev, Dev) {
    let port = free_port();
    let (mut game, mut screen) = (dev(tag, port, true), dev_with(tag, port, false, Net { version, ..Net::default() }));
    write(&game.games, J1, &start_lines());
    pair_up(&mut game, &mut screen, false);
    (game, screen)
}
fn answers(g: &Dev, f: impl Fn(Question) + Send + Sync + 'static) { *g.net.answer.lock().unwrap() = Arc::new(f); }

#[test]
fn each_answer_is_the_gaming_pc_s_own_byte_for_byte() {
    let (_game, screen) = pair("same", "9.9.9");
    let a = &screen.net.asker;
    for (name, args) in [("combat_settings", "{}"), ("combat_info", "{}"), ("wp_all", "{}"), ("wp_site", r#"{"body":"nowhere"}"#), ("past_list", r#"{"lang":"de"}"#), ("mine_stop", r#"{"no":0}"#),
        ("visits_month", r#"{"m":"1999-01"}"#), ("sling_view", "{}"), ("hotkeys_get", "{}"), ("visits_index", r#"{"rev":null}"#)] {
        let own = answer(name, &Args::of(args.as_bytes()).unwrap()).unwrap().unwrap();
        assert_eq!(got(&ask(a, name, args, false)), Ok(own), "{name}");
    }
    // not asked for, not whole, not known
    for (name, args) in [("visits_forget", "{}"), ("combat_set", r#"{"on":true}"#), ("visits_month", "{}"), ("visits_month", "nonsense"), ("made_up", "{}"), ("settings_import", r#"{"text":"{}"}"#)] {
        assert_eq!(got(&ask(a, name, args, false)), Err(No::Refused), "{name}");
    }
}

#[test]
fn a_slow_one_or_a_big_one_never_holds_up_the_others() {
    let (game, mut screen) = pair("slow", "9.9.9");
    let big: Vec<u8> = (0..9_000_000u32).map(|i| b' ' + (i % 90) as u8).collect();
    let b2 = big.clone();
    answers(&game, move |q| { let b = b2.clone(); std::thread::spawn(move || match q.name.as_str() {
        "pvp_list" => { std::thread::sleep(Duration::from_millis(1500)); q.answer(Ok(Ok(b"late".to_vec()))) }
        "visits_list" => q.answer(Ok(Ok(b))),
        "bgs_twins" => q.answer(Ok(Ok(vec![b'x'; MAX_ANSWER + 1]))),
        "wp_all" => drop(q),
        _ => { let b = q_args(&q); q.answer(Ok(Ok(b))) }
    }); });
    let a = screen.net.asker.clone();
    let slow: Vec<_> = (0..SLOW + 2).map(|_| ask(&a, "pvp_list", "{}", true)).collect();
    let bigs = ask(&a, "visits_list", "{}", false);
    let mut worst = Duration::ZERO;
    for i in 0..200 {
        let t = Instant::now();
        assert_eq!(got(&ask(&a, "wp_live", &format!("{{\"n\":{i}}}"), false)), Ok(Ok(format!("{{\"n\":{i}}}").into_bytes())));
        worst = worst.max(t.elapsed());
    }
    assert!(worst < Duration::from_millis(700), "a live one waited {worst:?}");
    assert_eq!(got(&bigs), Ok(Ok(big)));
    for s in slow { assert_eq!(got(&s), Ok(Ok(b"late".to_vec()))); }
    assert_eq!(got(&ask(&a, "bgs_twins", "{}", true)), Err(No::Big));
    assert_eq!(got(&ask(&a, "wp_all", "{}", false)), Err(No::Fault), "nobody answered: it says so");
    assert_eq!(got(&ask(&a, "wp_all", &"x".repeat(MAX_ASK), false)), Err(No::Big));
    screen.c.tick();
    assert_eq!(screen.c.link(), 1, "the line held through all of it");
}
fn q_args(q: &Question) -> Vec<u8> { q.args.clone() }

#[test]
fn a_cut_line_ends_every_open_question_at_once() {
    let (mut game, mut screen) = pair("cut", "9.9.9");
    let kept: Arc<Mutex<Vec<Question>>> = Default::default();
    let k2 = kept.clone();
    answers(&game, move |q| k2.lock().unwrap().push(q));
    let a = screen.net.asker.clone();
    let open: Vec<_> = (0..OPEN + 5).map(|_| ask(&a, "wp_live", "{}", false)).collect();
    until("the questions are there", || kept.lock().unwrap().len() == OPEN);
    let t = Instant::now();
    game.c.set_on(false);
    for o in &open { assert_eq!(got(o), Err(No::Cut)); }
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(got(&ask(&a, "wp_live", "{}", false)), Err(No::Cut));
    // an answer that comes too late reaches nobody, also not on the next connection
    assert!(kept.lock().unwrap().iter().all(|q| q.gone()));
    answers(&game, |q| q.answer(Ok(Ok(b"new".to_vec()))));
    game.c.set_on(true);
    until("connected again", || { let (x, y) = (game.phase(), screen.phase()); x == "connected" && y == "connected" });
    for q in kept.lock().unwrap().drain(..) { q.answer(Ok(Ok(b"old".to_vec()))); }
    for _ in 0..20 { assert_eq!(got(&ask(&a, "wp_live", "{}", false)), Ok(Ok(b"new".to_vec()))); }
}

#[test]
fn news_come_by_themselves_always_the_newest_and_again_after_a_break() {
    let (mut game, mut screen) = pair("news", "9.9.9");
    let (n, h) = (game.net.news.clone(), screen.net.heard.clone());
    let last = |k: u8| h.lock().unwrap().iter().rev().find(|x| x.0 == k).map(|x| x.1.clone());
    for i in 0..500 { n.tell(0, format!("{{\"i\":{i}}}").into_bytes()); }
    n.tell(1, b"null".to_vec());
    until("the newest", || last(0) == Some(b"{\"i\":499}".to_vec()) && last(1) == Some(b"null".to_vec()));
    let count = h.lock().unwrap().len();
    n.tell(0, b"{\"i\":499}".to_vec());
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(h.lock().unwrap().len(), count, "the same is not told twice");
    h.lock().unwrap().clear();
    game.c.set_on(false);
    until("cut", || screen.phase() != "connected");
    game.c.set_on(true);
    until("connected again", || { let (x, y) = (game.phase(), screen.phase()); x == "connected" && y == "connected" });
    until("told again", || last(0) == Some(b"{\"i\":499}".to_vec()) && last(1) == Some(b"null".to_vec()));
}

#[test]
fn another_version_is_told_apart() {
    let (mut game, mut screen) = pair("version", "9.9.8");
    until("said", || { game.c.tick(); screen.c.tick(); screen.c.other().is_some() });
    assert_eq!((game.c.other().as_deref(), screen.c.other().as_deref()), (Some("9.9.8"), Some("9.9.9")));
    assert_eq!(screen.c.json(true)["other"], "9.9.9");
    game.c.set_on(false);
    until("nobody there", || { screen.c.tick(); screen.c.other().is_none() });
}
