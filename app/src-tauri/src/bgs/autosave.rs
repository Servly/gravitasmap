//! One press and the data is there: the newest list of a scan is saved by itself (feedback 21).
//! Not saved by itself: a list with a page missing or a blocking issue, one that is saved already, and one in which no value has changed. The page says which it was.
//! A row GRAVITAS is not sure about is saved as it was read and stays marked in the Edit table. It holds nothing up, and nothing is learned from it.
use super::model::{Proposal, Snapshot};
use super::snapstore::Store;
use serde_json::{json, Value};

/// { done, id, rows, marked } or { done: false, why: "pages" | "issue" | "already" | "same" | "error" }
pub fn save(st: &Store, p: &Proposal, names_dir: &Option<std::path::PathBuf>) -> Value {
    let no = |why: &str| json!({"done": false, "why": why});
    if p.already_saved { return no("already"); }
    if !p.can_save { return no("issue"); }
    if !p.complete { return no("pages"); }
    if !p.rows.is_empty() && p.rows.iter().all(|c| c.prev_x10.is_some() && c.prev_x10 == c.inf_x10) { return no("same"); }
    let r = super::commit_to(st, &snapshot(p), names_dir, true);
    if r["ok"] != json!(true) { return json!({"done": false, "why": "error", "error": r["error"]}); }
    json!({"done": true, "id": r["id"], "rows": r["rows"], "marked": r["accepted_unchecked"]})
}

/// A value that moved a lot and was read clearly is a change in the game, not a doubt.
fn only_moved(c: &super::model::Cell) -> bool { c.uncertain && !c.inf_unsure && c.twins.is_empty() && !c.reasons.is_empty() && c.reasons.iter().all(|r| *r == "jump") }

fn snapshot(p: &Proposal) -> Value {
    let rows: Vec<Value> = p.rows.iter().map(|c| json!({
        "system": if c.system.is_empty() { &c.read_name } else { &c.system }, "inf_x10": c.inf_x10, "star": c.star, "conf": c.name_conf.min(c.inf_conf),
        "confirmed": !c.uncertain || only_moved(c), "name_ok": false, "pos": c.pos, "flagged": c.uncertain,
    })).collect();
    let s = Snapshot { taken_utc: p.taken_utc.clone(), data_utc: p.data_utc.clone(), resolution: p.resolution.clone(), sources: p.files.clone(), pages: Some(p.pages_found.len() as u32), complete: p.complete, proposal_id: p.id.clone(), ..Default::default() };
    let mut v = serde_json::to_value(s).unwrap_or_default();
    v["rows"] = json!(rows);
    v["proposal_id"] = json!(p.id);
    v["by_itself"] = json!(true);
    v
}

#[cfg(test)]
mod tests {
    use super::super::model::Cell;
    use super::*;
    fn cell(pos: u32, n: &str, x: i32, prev: Option<i32>) -> Cell { Cell { pos, page: 1, system: n.into(), read_name: n.into(), name_state: "exact", name_conf: 0.9, inf_conf: 0.9, inf_x10: Some(x), state: "sure", prev_x10: prev, ..Default::default() } }
    fn prop(id: &str, t: &str, rows: Vec<Cell>) -> Proposal { Proposal { id: id.into(), taken_utc: t.into(), data_utc: t.into(), files: vec!["a.bmp".into()], pages_found: vec![1], complete: true, can_save: true, rows, ..Default::default() } }

    #[test]
    fn one_press_saves_and_a_doubt_is_only_marked() {
        let d = std::env::temp_dir().join(format!("gv-auto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let st = Store::at(d.join("bgs")).unwrap();
        let dir = Some(d.clone());
        let mut moved = cell(2, "Maxim", 560, Some(500)); moved.uncertain = true; moved.reasons = vec!["jump"];
        let mut twin = cell(3, "Col 285 Sector AG-E c12-6", 400, Some(400)); twin.uncertain = true; twin.reasons = vec!["name_twin"]; twin.twins = vec![4];
        let p = prop("t1", "2027-01-01T10:00:00Z", vec![cell(1, "Serra", 680, Some(680)), moved, twin.clone()]);
        super::super::props_put(&p.id, p.rows.clone());
        let r = save(&st, &p, &dir);
        assert!(r["done"] == true && r["rows"] == 3 && r["marked"] == 1, "{r}");
        let s = st.previous(i64::MAX).unwrap();
        assert_eq!(s.rows.iter().map(|r| r.accepted_unchecked).collect::<Vec<_>>(), [false, false, true], "a clear change is no doubt");
        // what is not saved by itself, and why
        let again = |f: &dyn Fn(&mut Proposal)| { let mut q = prop("t2", "2027-01-02T10:00:00Z", vec![cell(1, "Serra", 690, Some(680))]); f(&mut q); save(&st, &q, &dir)["why"].clone() };
        assert_eq!(again(&|q| q.complete = false), "pages");
        assert_eq!(again(&|q| q.can_save = false), "issue");
        assert_eq!(again(&|q| q.already_saved = true), "already");
        assert_eq!(again(&|q| q.rows[0].inf_x10 = Some(680)), "same");
        assert_eq!(st.all().len(), 1);
        assert_eq!(again(&|_| ()), Value::Null);
        assert_eq!(st.all().len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
