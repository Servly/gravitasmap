"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 5: the Live mode (one switch, two buttons: the reading room's and the library page's).
// While the newest Journal is open in the reading room and "Live" is on, this asks Rust once a second what the game has written since
// (jlib_volume_since: only the new bytes of the file are read, and an answer that says "nothing new" is a few bytes) and hands the answer to the
// room (JLROOM.append). When the game starts a new Journal the room moves to it and goes on. The game's files are only read here.
// Nothing is asked while the page is hidden, while the room is closed, or while an earlier answer is still on its way. The choice (on or off) is kept
// while the app runs and starts off. Every redraw of the room is its own (jl-room.js): an answer with nothing new touches nothing on the screen.
(function () {
  var D = window.JLD, R = window.JLROOM, U = D.U, T = D.T, L = D.live = {};
  var EVERY = 1000, RETRY = 3000;   // (the Journal has whole seconds only: asking faster finds nothing)
  var on = false, timer = 0, busy = false, fails = 0, fresh = 0, followed = "", btn = null, pill = null, mbtn = null, subs = [];

  function els() {
    if (!btn) {
      btn = document.getElementById("jlRmLive"); pill = document.getElementById("jlRmNew");
      if (btn && pill) { btn.addEventListener("click", click); pill.addEventListener("click", toEnd); } else btn = null;
    }
    return !!btn;
  }
  // the button of the library page (always there once the library is shown): the same switch as the room's
  function mels() {
    if (!mbtn) { mbtn = document.getElementById("jlLibLive"); if (mbtn) mbtn.addEventListener("click", flip); }
    return !!mbtn;
  }
  function paintMain() {
    if (!mels()) return;
    mbtn.classList.toggle("on", on); mbtn.setAttribute("aria-pressed", on ? "true" : "false");
    setTx(mbtn, T("jl.room.live")); setTitle(mbtn, T(on ? "tip.jl.lib.live.on" : "tip.jl.lib.live.off"));
  }
  function setTx(e, tx) { if (e.textContent !== tx) e.textContent = tx; }
  function setTitle(e, tx) { if (e.title !== tx) e.title = tx; }
  // the button and the "new lines" note: both shown only for the newest Journal (the only one the game still writes)
  function paint(p) {
    if (!els()) return;
    var show = !!(p && p.newest);
    btn.hidden = !show; pill.hidden = !show;
    btn.classList.toggle("on", on); btn.setAttribute("aria-pressed", on ? "true" : "false");
    setTx(btn, T("jl.room.live")); setTitle(btn, T(on ? "tip.jl.room.live.on" : "tip.jl.room.live.off"));
    var has = on && fresh > 0;
    pill.classList.toggle("on", has); setTx(pill, has ? T("jl.room.live.new", { n: U.n(fresh) }) : ""); setTitle(pill, T("tip.jl.room.live.new"));
  }
  function schedule(ms) { clearTimeout(timer); timer = setTimeout(tick, ms); }
  // either button: Live on or off. The room (when it shows the newest Journal) turns its list over and follows; the library page follows its search (qlive).
  function flip() {
    on = !on; fresh = 0; fails = 0;
    var p = R.liveProbe();
    if (p && p.newest) { R.setRev(on); if (on) { followed = p.name; R.toBottom(); schedule(0); } }
    if (!on) { clearTimeout(timer); timer = 0; }
    paint(p); paintMain(); tell();
  }
  function click() { if (!R.liveProbe()) return; flip(); }   // (the room's button: only while the room can follow)
  function tell() { subs.forEach(function (f) { try { f(on); } catch (e) {} }); }
  function toEnd() { R.toBottom(); fresh = 0; paint(R.liveProbe()); }
  function giveUp() { on = false; clearTimeout(timer); timer = 0; fresh = 0; R.setRev(false); paint(R.liveProbe()); paintMain(); tell(); }

  function tick() {
    timer = 0;
    if (!on || busy) return;
    if (!(D.shown && D.shown())) return;   // (the page is hidden or another tab is shown: nothing is asked, L.sync starts it again when the page shows)
    var p = R.liveProbe();
    if (!p) { paint(null); return; }
    if (!p.newest) {
      // the game started a new Journal while this one was followed: Live goes to it (L.opened takes over when it is read)
      if (followed === p.name && p.next) { followed = ""; fresh = 0; R.liveSwitch(p.next); } else paint(p);
      return;
    }
    followed = p.name; busy = true;
    D.invoke("jlib_volume_since", { name: p.name, have: p.have, known: p.size }).then(function (r) {
      busy = false;
      var res = R.append(p.tok, r);
      if (res && res.reset) { R.liveFail("the file changed"); paint(null); return; }   // (the file was replaced: the room asks to read it again)
      if (res && res.error) { if (++fails >= 3) giveUp(); else if (on) schedule(RETRY); return; }
      fails = 0;
      if (res && res.added) { fresh = res.bottom ? 0 : fresh + res.added; paint(R.liveProbe()); }
      if (on) schedule(EVERY);
    }).catch(function () { busy = false; if (++fails >= 3) giveUp(); else if (on) schedule(RETRY); });
  }

  // hooks the room and the page call
  L.opened = function (info) {   // a volume was read into the room
    fresh = 0; fails = 0; var p = R.liveProbe(); R.setRev(!!(on && p && p.newest)); paint(p);
    if (on && p && p.newest) { followed = p.name; if (info && info.jump) R.toBottom(); schedule(EVERY); }
  };
  L.closed = function () { clearTimeout(timer); timer = 0; fresh = 0; followed = ""; paint(null); };
  L.sync = function () { var p = R.liveProbe(); paint(p); if (on && p && p.newest) schedule(60); };   // (the page shows again: catch up at once)
  L.scrolled = function () { if (fresh && R.atBottom()) { fresh = 0; paint(R.liveProbe()); } };
  L.texts = function () { paint(R.liveProbe()); paintMain(); };
  L.on = function () { return on; };
  L.wants = function (i) { return on && i === D.n - 1; };   // (the room is opening Journal number i: shown newest line first when it is the newest and Live is on)
  L.sub = function (f) { subs.push(f); };   // (the library page follows the switch)
  L.paintMain = paintMain;
  L.active = function () { if (!on) return false; var p = R.liveProbe(); return !!(p && p.newest); };   // (Live is on and the open Journal is the one being followed)
})();
