//! DEV ONLY (tests): answers the page's wp_* commands over HTTP on 127.0.0.1 (port GV_WP_PORT, else 8891) with the real code of this module, on a folder of its own in the
//! temp directory. No game file, no settings.json, no list of the player and no online name is touched; the game's Status.json is made up by the
//! page ("dev_feed", "dev_journal"), and "dev_restart" is the app being closed and opened again. Run by hand, stop it with its task id:
//! cargo test wp_dev_server -- --ignored --nocapture
use super::*;

#[test]
#[ignore]
fn wp_dev_server() {
    use std::io::{BufRead, BufReader, Read, Write};
    let dir = std::env::temp_dir().join(format!("gv_wp_dev_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    init(dir.clone());
    set_smooth(true);
    std::thread::spawn(|| loop { std::thread::sleep(std::time::Duration::from_millis(50)); tick(); });   // (as live.rs does)
    let port: u16 = std::env::var("GV_WP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8891);
    let l = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    println!("waypoints dev server on 127.0.0.1:{port}, folder {}", dir.display());
    let mut hold: Option<std::fs::File> = None;
    for mut c in l.incoming().flatten() {
        let mut r = BufReader::new(c.try_clone().unwrap());
        let (mut first, mut len) = (String::new(), 0usize);
        if r.read_line(&mut first).is_err() { continue; }
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).unwrap_or(0) < 3 { break; }
            if let Some(n) = h.to_ascii_lowercase().strip_prefix("content-length:") { len = n.trim().parse().unwrap_or(0); }
        }
        let mut body = vec![0; len.min(32 << 20)];
        if r.read_exact(&mut body).is_err() { continue; }
        let a: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let cmd = first.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
        let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let u = |k: &str| a.get(k).and_then(Value::as_u64);
        let id = u("id").unwrap_or(0);
        let out: Result<Value, String> = match cmd.as_str() {
            "wp_suggest" => Ok(suggest(&s("kind"), &s("text"), &s("system"), false)),
            "wp_all" => Ok(view_all()),
            "wp_live" => Ok(live()),
            "wp_add" => Ok(add_blank()),
            "wp_add_place" => add_place(&a["place"]),
            "wp_shape" => set_shape(id, &a["pts"]),
            "wp_edge" => edge(&s("step"), id),
            "wp_save_here" => save_here(),
            "wp_update" => set_field(id, &s("field"), &s("value")),
            "wp_delete" => Ok(json!(delete(id))),
            "wp_dup" => Ok(json!(duplicate(id))),
            "wp_use_here" => use_here(id),
            "wp_set_guide" => set_guide(u("id")).map(|_| Value::Null),
            "wp_trail" => Ok(trail_json(u("since").unwrap_or(0), u("epoch").unwrap_or(0))),
            "wp_trail_clear" => { trail_clear(); Ok(Value::Null) }
            "wp_scan" => scan_job(id, &s("job")),
            "wp_scan_view" => Ok(scan_view(id)),
            "wp_site" => Ok(site_for(&s("body"))),
            "wp_next" => { next(); Ok(Value::Null) }
            "wp_clear" => { clear(); Ok(Value::Null) }
            "wp_parse" => Ok(json!(geo::parse_position(&s("text")))),
            "wp_import" => Ok(import_text(&s("text"))),
            "wp_export" => Ok(json!(if s("kind") == "json" { export_json() } else { export_csv() })),
            "wp_setting" => { let v = u("value").unwrap_or(0); match s("key").as_str() { "auto" => set_auto(v != 0), "rows" => set_rows(v), "orient" => set_orient(v != 0), "trail" => set_trail(v != 0), "smooth" => set_smooth(v != 0), _ => {} } Ok(Value::Null) }
            "dev_feed" => Ok(json!(feed(&a["v"], u("flags").unwrap_or(HAS_LAT_LONG | 1 << 26), true))),
            "dev_journal" => { journal(&a["v"]); Ok(Value::Null) }
            "dev_mode" => { set_mode(u("value") != Some(0)); Ok(Value::Null) }
            // (the list's file held by "another program" until it is let go)
            "dev_hold" => { use std::os::windows::fs::OpenOptionsExt; hold = (u("value") == Some(1)).then(|| std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join(list::FILE)).ok()).flatten(); Ok(json!(hold.is_some())) }
            "dev_restart" => { init(dir.clone()); Ok(Value::Null) }
            "dev_file" => Ok(json!(std::fs::read_to_string(dir.join(std::path::Path::new(&s("name")).file_name().unwrap_or_default())).ok())),
            _ => Err("unknown".into()),
        };
        let body = match out { Ok(v) => json!({"ok": v}), Err(e) => json!({"err": e}) }.to_string();
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
    }
}
