//! DEV ONLY (tests): answers the page's mine_* and wp_add_place / wp_all commands on 127.0.0.1 (GV_MINE_PORT, else 8796) with the real code of this module, for the browser
//! stage. Journals: GRAVITAS_JOURNAL_DIR (a copy). Spansh: GV_MINE_SAVED = a folder of saved answers (a new question is asked for real, once, and saved there), GV_MINE_DOWN file
//! in it = "Spansh does not answer". cargo test mine_dev_server -- --ignored --nocapture
use super::*;

/// The real client in front of a folder of saved answers.
pub fn saved(dir: std::path::PathBuf) -> net::Fetch {
    Box::new(move |r: &net::Req| {
        if dir.join("GV_MINE_DOWN").exists() { return Err(net::Fail::Down); }
        let mut b = r.body.clone().unwrap_or(Value::Null);
        // (the days of the filter move on: the same question is the same file)
        if let Some(f) = b.pointer_mut("/filters").and_then(Value::as_object_mut) { if f.remove("market_updated_at").is_some() { f.insert("recent".into(), json!(true)); } }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{} {b}", r.url).hash(&mut h);
        let p = dir.join(format!("a{:016x}.json", h.finish()));
        if let Some(v) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()) { return Ok(v); }
        println!("ASKED {} {b}", r.url);
        let v = net::spansh(r)?;
        let _ = std::fs::write(&p, v.to_string());
        Ok(v)
    })
}

#[test]
#[ignore]
fn mine_dev_server() {
    use std::io::{BufRead, BufReader, Read, Write};
    let tmp = std::env::temp_dir().join(format!("gv_mine_dev_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    crate::waypoints::init(tmp.clone());
    let dir = std::path::PathBuf::from(std::env::var("GV_MINE_SAVED").expect("GV_MINE_SAVED"));
    let _ = NET.set(net::Net::new(saved(dir), Some(tmp.clone()), net::APART));
    let port: u16 = std::env::var("GV_MINE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8796);
    let l = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    println!("mining dev server on 127.0.0.1:{port}, folder {}", tmp.display());
    for mut c in l.incoming().flatten() {
        std::thread::spawn(move || {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let (mut first, mut len) = (String::new(), 0usize);
            if r.read_line(&mut first).is_err() { return; }
            loop { let mut h = String::new(); if r.read_line(&mut h).unwrap_or(0) < 3 { break; } if let Some(n) = h.to_ascii_lowercase().strip_prefix("content-length:") { len = n.trim().parse().unwrap_or(0); } }
            let mut body = vec![0; len.min(1 << 20)];
            if r.read_exact(&mut body).is_err() { return; }
            let a: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let (s, u, b) = (|k: &str| a[k].as_str().unwrap_or("").to_string(), |k: &str| a[k].as_u64().unwrap_or(0), |k: &str| a[k] == json!(true));
            let t = std::time::Instant::now();
            let cmd = first.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
            let out: Result<Value, String> = match cmd.as_str() {
                "mine_here" => Ok(here(u("rev"))),
                "mine_names" => Ok(names(&s("text"), b("online"), u("no"))),
                "mine_system" => Ok(system(&s("name"), u("id"), b("force"), u("no"))),
                "mine_search" => Ok(search(&a["q"], b("force"), u("no"))),
                "mine_stop" => { stop(u("no")); Ok(Value::Null) }
                "mine_past" => Ok(past(u("stamp"))),
                "wp_add_place" => crate::waypoints::add_place(&a["place"]),
                "wp_all" => Ok(crate::waypoints::view_all()),
                "wp_update" => crate::waypoints::set_field(u("id"), &s("field"), &s("value")),
                "wp_set_guide" => crate::waypoints::set_guide(a["id"].as_u64()).map(|_| Value::Null),
                "jlib_start" => Ok(crate::jlib::start()),
                _ => Err("unknown".into()),
            };
            let body = match out { Ok(v) => json!({"ok": v}), Err(e) => json!({"err": e}) }.to_string();
            if cmd != "mine_here" { println!("{cmd} {} ms {} bytes", t.elapsed().as_millis(), body.len()); }
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
        });
    }
}
