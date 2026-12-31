//! MINING: what the app's Mining page asks. Nothing here runs by itself: no thread, no file and no request before the page asks for it.
//! ask.rs the questions to Spansh, cut.rs what is kept of the answers, net.rs the client (at least a second apart, a cache with age), here.rs the newest Journals (where you are, your
//! power, a ring probed just now), past.rs what you mined and sold (through the Journal library). What may be mined where is decided on the page, with the
//! players' tables (src/lazy/minetable.js, app/src/minetable.js is the same file).
pub mod ask;
pub mod cut;
#[cfg(test)]
mod dev;
pub mod here;
pub mod net;
pub mod past;
#[cfg(test)]
mod tests;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, OnceLock};

static NET: OnceLock<net::Net> = OnceLock::new();
fn client() -> &'static net::Net { NET.get_or_init(|| net::Net::new(Box::new(net::spansh), crate::store::dir(), net::APART)) }
static HERE: Mutex<Option<here::Here>> = Mutex::new(None);
static PAST: OnceLock<past::Past> = OnceLock::new();

/// For what may wait for Spansh, up to half a minute: on a thread that is made for waiting. A command that waits on one of the pool's few own threads holds up the commands
/// of every other page (on a small PC there are two or four of them).
pub async fn off(f: impl FnOnce() -> Value + Send + 'static) -> Value { tauri::async_runtime::spawn_blocking(f).await.unwrap_or(Value::Null) }

/// Where the player is and what he just scanned or probed (his newest Journals, read only).
pub fn here(rev: u64) -> Value {
    let mut g = HERE.lock().unwrap_or_else(|e| e.into_inner());
    let h = g.get_or_insert_with(here::Here::default);
    if let Some(d) = crate::journal::saved_games() { h.look(&d); }
    h.json(rev)
}
/// The names offered in the system box: this computer's own at once (`online` false), then with Spansh's: [{v, n, id}].
pub fn names(text: &str, online: bool, no: u64) -> Value {
    let mut out: Vec<Value> = crate::waypoints::suggest("system", text, "", false)["items"].as_array().cloned().unwrap_or_default();
    if online {
        for (n, id) in ask::names(client(), text, no) {
            match out.iter_mut().find(|x| x["v"].as_str().is_some_and(|v| v.eq_ignore_ascii_case(&n))) { Some(x) => x["id"] = json!(id), None => out.push(json!({"v": n, "n": "", "id": id})) }
        }
    }
    out.truncate(12);
    json!(out)
}
/// `no`: the number of the page's question, see `stop`.
pub fn system(name: &str, id: u64, force: bool, no: u64) -> Value { ask::system(client(), name, id, force, no) }
pub fn search(q: &Value, force: bool, no: u64) -> Value { ask::search(client(), q, force, no) }
/// The page was left, or another question began: no request of the questions up to this number starts any more. One that is on its way is not cut off.
pub fn stop(no: u64) { if let Some(n) = NET.get() { n.stop(no); } }
/// What the player mined and sold (`stamp`: the answer the page has).
pub fn past(stamp: u64) -> Value { PAST.get_or_init(|| past::Past::new(Arc::new(past::Real))).look(stamp) }
