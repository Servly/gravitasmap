"use strict";
// LIVE, only on a second screen: the windows of the in-game HUD as they lie over the game on the gaming PC. Rust paints them with the HUD's own code (src-tauri/src/second/hud_show.rs);
// here each picture is put on a canvas of its own, at its place in a frame with the shape of the game's window. Asked about ten times a second while something moves, four times when
// nothing does, once a second without an answer, and not at all while the page does not show.
(function () {
  var t = null, invoke = null, on = false, busy = false, timer = 0, have = 0, pics = {}, big = "", full = false, quiet = 0, last = "", run = 0, back = null;
  var KEEPS = { ship: 1, map: 1, look: 1, keys: 1 };   // (the HUD steps aside in the game: here its last picture stays, dimmed)
  function $(id) { return document.getElementById(id); }
  function mk(tag, cls) { var e = document.createElement(tag); if (cls) e.className = cls; return e; }
  function put(e, x) { if (e.textContent !== x) e.textContent = x; }
  function build() {
    var m = $("live-main"); if (!m || $("lvFrame")) return;
    var c = mk("div", "card lv"), f = mk("div", "lv-frame"), s = mk("div", "lv-stage"), w = mk("p", "lv-why"), b = mk("button", "btn"), n = mk("p", "note");
    c.id = "lvCard"; f.id = "lvFrame"; s.id = "lvStage"; w.id = "lvWhy"; b.id = "lvFull"; n.id = "lvNote"; b.type = "button"; w.setAttribute("role", "status"); w.hidden = true;
    f.appendChild(s); f.appendChild(w); c.appendChild(f); var r = mk("div", "lv-row"); r.appendChild(n); r.appendChild(b); c.appendChild(r); m.appendChild(c);
    b.onclick = function () { fill(!full); };
    words();
  }
  function words() {
    if (!$("lvFrame")) return;
    put($("lvNote"), t("ss.live.note")); var b = $("lvFull"); put(b, t(full ? "ss.live.small" : "ss.live.full")); b.title = t(full ? "tip.ss.live.small" : "tip.ss.live.full");
    for (var k in pics) { pics[k].title = t("tip.ss.live.card"); pics[k].setAttribute("aria-label", t("tip.ss.live.card")); }
    say(last);
  }
  function say(why) { last = why; var w = $("lvWhy"); if (!w) return; put(w, why ? t("ss.live.why." + why) : ""); w.hidden = !why; }
  // the whole window of GRAVITAS (the window itself stays as it is)
  function fill(x) {
    if (full === x || !$("lvCard")) return;
    full = x; var c = $("lvCard");
    if (x) { back = c.parentNode; document.body.appendChild(c); } else if (back) back.appendChild(c);   // (a page is moved and scaled: something fixed inside it would not fill the window)
    c.classList.toggle("full", x); words(); if (on) $("lvFull").focus({ preventScroll: true });
  }
  function enlarge(k) { big = big === k ? "" : k; for (var n in pics) pics[n].classList.toggle("big", n === big); $("lvStage").classList.toggle("one", !!big); place(); }
  function place() {
    var s = $("lvStage"), W = +s.dataset.w, H = +s.dataset.h; if (!W || !H) return;
    for (var k in pics) {
      var c = pics[k], x = c._x, y = c._y, w = c.width, h = c.height;
      if (k === big) { var z = Math.min(W * .96 / w, H * .96 / h, 6); w *= z; h *= z; x = (W - w) / 2; y = (H - h) / 2; }
      c.style.left = x / W * 100 + "%"; c.style.top = y / H * 100 + "%"; c.style.width = w / W * 100 + "%"; c.style.height = h / H * 100 + "%";
    }
  }
  function drop(k) { pics[k].remove(); delete pics[k]; if (big === k) { big = ""; $("lvStage").classList.remove("one"); } }
  function show(buf) {
    var n = new DataView(buf).getUint32(0, true), j = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n))), s = $("lvStage"), k;
    if (!j.ok) { s.classList.add("old"); say(j.why); return false; }
    var gone = !j.wins.length, stay = gone && KEEPS[j.why] === 1;
    say(gone ? j.why || "none" : ""); s.classList.toggle("old", stay);
    if (stay) return true;
    if (j.w > 0 && j.h > 0) { s.dataset.w = j.w; s.dataset.h = j.h; $("lvFrame").style.setProperty("--r", j.w / j.h); }
    var seen = {}, hole = false;
    j.wins.forEach(function (w, i) {
      var c = pics[w.k];
      if (w.at === null && (!c || c._no !== w.no)) { hole = true; return; }
      seen[w.k] = 1;
      if (!c) {
        c = pics[w.k] = mk("canvas", "lv-w"); c.title = t("tip.ss.live.card"); c.tabIndex = 0; c.setAttribute("role", "button"); c.setAttribute("aria-label", c.title); c.dataset.k = w.k; c.style.opacity = 0;
        c.onclick = function () { enlarge(w.k); }; c.onkeydown = function (e) { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); enlarge(w.k); } };
        s.appendChild(c); void c.offsetWidth;
      }
      if (w.at !== null) { if (c.width !== w.w) c.width = w.w; if (c.height !== w.h) c.height = w.h; c._no = w.no; c.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(buf, 4 + n + w.at, w.w * w.h * 4), w.w, w.h), 0, 0); }
      c._x = w.x; c._y = w.y; c.style.zIndex = i + 1; c.style.opacity = w.on ? w.op : 0; c.classList.toggle("off", !w.on);
      if (!w.on && big === w.k) enlarge(w.k);
    });
    for (k in pics) if (!seen[k]) drop(k);
    place();
    if (j.no !== have) quiet = 0; else quiet++;
    have = hole ? 0 : j.no;
    return true;
  }
  function look() {
    timer = 0; if (!on || busy || document.hidden || !invoke) return;
    busy = true; var mine = run, wait = 1000;
    invoke("second_live", { have: have }).then(function (b) {
      if (mine !== run || !on) return;
      if (Array.isArray(b)) b = new Uint8Array(b).buffer;   // (without Tauri's fast way the bytes come as a list)
      if (show(b)) wait = last ? 500 : quiet > 20 ? 250 : 100;
    }).catch(function () { if (mine === run && on && $("lvStage")) { $("lvStage").classList.add("old"); say("fault"); } }).then(function () { busy = false; if (on && !document.hidden) { clearTimeout(timer); timer = setTimeout(look, wait); } });
  }
  function start() { if (!timer && !busy) look(); }
  window.GVLive = {
    start: function (o) { t = o.t; invoke = o.invoke; },
    view: function (v) { var x = v === "live"; if (x === on) return; on = x; if (on) { build(); quiet = 0; if (!last && !have) say("wait"); start(); } else { run++; clearTimeout(timer); timer = 0; fill(false); } },
    relang: function () { if (t) words(); }
  };
  document.addEventListener("visibilitychange", function () { if (!document.hidden && on) start(); });
  document.addEventListener("keydown", function (e) { if (e.key !== "Escape" || !on || e.defaultPrevented) return; if (big) { e.preventDefault(); enlarge(big); } else if (full) { e.preventDefault(); fill(false); } });
})();
