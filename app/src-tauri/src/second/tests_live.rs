//! Live: what the second screen paints is the picture that lies over the game, point for point, for every window of the HUD, in every size and language.
use super::hud_send::{frame, keep, map, none, Base};
use super::hud_show::{shot_of, Show};
use super::*;
use crate::mapcap::{borrow, Shot};

/// over the line: what goes over is text
fn sent(v: Value) -> Value { serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap() }

/// (one test for all: what is kept for the second screen is one thing in this program)
#[test]
fn the_same_pictures_as_over_the_game() {
    // a picture for the System Map window
    let (w, h) = (320u32, 200u32);
    let rgba = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 13) as u8, (i / w) as u8, 255]).collect();
    let _own = borrow(Some(Arc::new(Shot { id: 77, system: "Test".into(), w, h, rgba, at: std::time::Instant::now(), ms: 0 })));
    let mut host = crate::host::Host::new(true).unwrap();
    host.lk.armed = true;
    for k in ["hide", "report", "flip", "map_up", "map_zin", "map_zout", "map_fit"] { host.key_texts.insert(k.into(), "Ctrl+Shift+F7".into()); }
    let mut all = std::collections::BTreeSet::new();
    let mut show = Show::default();
    for (n, (size, lang)) in [((1280.0, 720.0), "ru"), ((1920.0, 1080.0), "en"), ((2560.0, 1440.0), "de"), ((3440.0, 1440.0), "fr"), ((3840.0, 2160.0), "es"), ((1280.0, 800.0), "pt-br")].into_iter().enumerate() {
        host.tr = crate::i18n::I18n::new(lang);
        host.set.bg = n % 2 == 1;
        for (i, w) in host.set.win.iter_mut().enumerate() { w.1.ground = [-1, 0, 40][(i + n) % 3]; w.1.size = [-1, 80, 120][(i + n) % 3]; w.1.opacity = [-1, 55][(i + n) % 2]; w.1.tilt = [100, 0, 160][(i + n) % 3]; }
        let items = host.layout_frame(1_700_000_000.0);
        let (own, scale, look, cols) = crate::live::pictures(&mut host, &items, size, lang);
        assert!(own.len() >= 15, "{} windows", own.len());
        keep(&items, Base { size, scale, ground: host.set.bg, lang, opacity: 92, gui: 0 }, &cols, &look);
        let v = sent(frame(0));
        assert!(show.take(&v));
        // (the picture of the map comes with a question of its own)
        let id = items.iter().find(|a| a[0] == "sysmap").and_then(|a| a[1]["map"]["id"].as_u64());
        assert_eq!(id, Some(77));
        let s = shot_of(&sent(map(77))).unwrap();
        show.lend(s);
        show.arrange();
        assert_eq!(show.pics.len(), own.len());
        for (k, p) in &own {
            let far = &show.pics[k].pic;
            assert!((far.x, far.y, far.w, far.h) == (p.x, p.y, p.w, p.h) && far.rgba == p.rgba, "{k} at {size:?} in {lang}");
            all.insert(k.clone());
        }
        // (for a look at the page with real pictures, by hand)
        if let Ok(d) = std::env::var("GV_LIVE_OUT") { std::fs::write(Path::new(&d).join(format!("live-{}.bin", size.0 as i64 * 10000 + size.1 as i64)), show.out(0)).unwrap(); }
        // nothing changed: nothing goes over, and nothing is painted again
        let rev = v["rev"].as_u64().unwrap();
        keep(&items, Base { size, scale, ground: host.set.bg, lang, opacity: 92, gui: 0 }, &cols, &look);
        assert_eq!(frame(rev), json!({ "rev": rev, "same": true }));
        let no = |s: &Show| s.pics.values().map(|p| p.no).max().unwrap();
        let was = no(&show);
        show.arrange();
        assert_eq!(no(&show), was);
        // one window changes: only its card goes over, only it is painted
        let mut one = items.clone();
        let i = one.iter().position(|a| a[0] == "lookwarn").unwrap();
        one[i][1]["sub"] = json!("another word");
        keep(&one, Base { size, scale, ground: host.set.bg, lang, opacity: 92, gui: 0 }, &cols, &look);
        let v = sent(frame(rev));
        assert_eq!(v["items"].as_array().unwrap().iter().filter(|i| i.as_array().unwrap().len() == 4).count(), 1);
        assert!(show.take(&v));
        show.arrange();
        assert_eq!(show.pics.values().filter(|p| p.no > was).count(), 1);
        // the page gets that one picture and the places of all
        let b = show.out(was);
        let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        let head: Value = serde_json::from_slice(&b[4..4 + n]).unwrap();
        let p = &show.pics["lookwarn"].pic;
        assert_eq!((head["wins"].as_array().unwrap().len(), b.len() - 4 - n, head["w"].as_f64()), (own.len(), p.rgba.len(), Some(size.0)));
    }
    println!("LIVE {} windows: {all:?}", all.len());
    for k in host.set.win.iter().map(|w| w.0).filter(|k| *k != "debrief" && !host.set.removed.contains(k)) { assert!(all.contains(k), "{k} was not compared"); }
    // the HUD is gone: said, and nothing of before stays
    none("map");
    let v = sent(frame(0));
    assert!(v["why"] == "map" && show.take(&v));
    show.arrange();
    assert!(show.pics.is_empty());
    // a gaming PC that began again, or a hole in what is known: everything is asked anew
    assert!(!Show::default().take(&json!({ "rev": 5, "why": "", "base": {}, "items": [["feed", 3]] })));
    // the largest a player can set fits, the numbers another device could send do not end the program
    let mut big = |size: (f64, f64), scale: f64, own: i64, lean: f64, shape: Value, shift: f64| {
        let mut items = host.layout_frame(1_700_000_000.0);
        for a in items.iter_mut() { if !shape.is_null() { a[5] = shape.clone(); a[6] = Value::Null; } if shift != 0.0 { if let Some(p) = a[6].as_array_mut() { p.resize(4, json!(0.0)); (p[2], p[3]) = (json!(shift), json!(shift)); } } }
        let l: Vec<Value> = items.iter().filter(|a| !a[1].is_null()).map(|a| json!([a[0], 1, a, [lean, 100, own, 100, 0]])).collect();
        let mut s = Show::default();
        crate::hud::paint::MOST.with(|m| m.set((0.0, 0.0)));
        let ok = s.take(&json!({ "rev": 1, "why": "", "base": { "w": size.0, "h": size.1, "scale": scale, "ground": true, "lang": "de", "op": 100, "gui": 0, "cols": {} }, "items": l }));
        s.arrange();
        let all: usize = s.pics.values().map(|p| p.pic.rgba.len() / 4).sum();
        println!("BIG {size:?} {scale} {own} {lean} {shape} {shift}: {} of {} windows, all {:.1} M, asked at most {:?} M", s.pics.len(), l.len(), all as f64 / 1e6, crate::hud::paint::MOST.with(|m| (m.get().0 / 1e6, m.get().1 / 1e6)));
        assert!(ok && all <= 64_000_000 && s.pics.values().all(|p| p.pic.rgba.len() <= 64_000_000));
        (s.pics.len(), l.len(), s.out(0).len())
    };
    for (size, own) in [((3840.0, 2160.0), 200), ((7680.0, 1440.0), 200), ((7680.0, 4320.0), -1)] { let r = big(size, 1.0, own, 1.0, Value::Null, 0.0); assert_eq!(r.0, r.1, "{size:?}"); }
    big((16384.0, 16384.0), 1e300, 10_000, 1e300, Value::Null, 0.0);
    big((16384.0, 16384.0), 1.0, 200, 2.0, Value::Null, 1e300);
    big((16384.0, 100.0), 1.0, 200, 2.0, Value::Null, 90.0);
    big((1920.0, 1080.0), 1.0, 200, 2.0, json!([45.0, i64::MAX, i64::MAX, i64::MIN]), 0.0);
    big((1920.0, 1080.0), 1.0, 200, 0.0, json!([1e300, 0, 90_000, 90_000]), 0.0);
    for (w, h) in [(json!(16385), json!(1080)), (json!(1920), json!(-1)), (json!("x"), json!(1080)), (Value::Null, Value::Null)] {
        let mut s = Show::default();
        assert!(s.take(&json!({ "rev": 1, "why": "", "base": { "w": w, "h": h }, "items": [["feed", 1, ["feed", {}], []]] })));
        s.arrange();
        assert!(s.pics.is_empty() && String::from_utf8_lossy(&s.out(0)).contains("\"why\":\"fault\""));
    }
    let mut s = Show::default();
    s.take(&json!({ "rev": 1, "why": "<b>x", "base": null, "items": [] }));
    assert!(String::from_utf8_lossy(&s.out(0)).contains("\"why\":\"none\""));
    // and what is no picture is none
    for bad in [json!(null), json!({ "id": 1, "w": 2, "h": 2, "z": "zz" }), json!({ "id": 1, "w": 90000, "h": 2, "z": "" }), json!({ "id": 1, "w": 8192, "h": 8192, "z": "" }), json!({ "id": 1, "w": 2, "h": 2, "z": "00" })] { assert!(shot_of(&bad).is_none()); }
}
