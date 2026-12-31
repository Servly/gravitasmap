"use strict";
// WAYPOINTS' map tools (feedback row 10, Dec 2026): what a click on the page's map does while a tool is on. "add": the next click puts a new place there and
// the tool is over. "pts": every click is a point of an area's outline, until Done. A plain click never adds anything (Burak, 19 Dec 2026: places were added by
// accident while moving the map). Escape, Cancel or the button again ends a tool. wpmap.js owns the map and tells this file about a click (never about a drag).
(function () {

  /** k: { stage: the map's box, tr, h, click(kind, [lat, lon], place, pts) (add: called once; pts: called for Done, returns a promise), out(), changed() } */
  window.GVWpTool = function (k) {
    var mk = k.h.mk, tr = k.tr, kind = "", place = null, pts = [], busy = false;
    var box = mk("div", "wm-tool"); box.hidden = true; box.setAttribute("role", "status");
    var text = mk("span", "t"); box.appendChild(text);
    var row = mk("span", "row"); box.appendChild(row);
    function btn(key, tip, cls, fn) { var b = mk("button", "btn sm " + (cls || ""), tr(key)); b.type = "button"; k.h.tip(b, tip); b.onclick = fn; row.appendChild(b); return b; }
    var bDone = btn("wm.pts.done", "tip.wm.pts.done", "go map", done), bUndo = btn("wm.pts.undo", "tip.wm.pts.undo", "", undo);
    btn("wm.cancel", "tip.wm.cancel", "", function () { stop(); });

    function sync() {
      box.hidden = !kind; k.stage.classList.toggle("tool", !!kind);
      text.textContent = kind === "add" ? tr("wm.add.now") : kind === "pts" ? tr("wm.pts.now", { n: pts.length }) : "";
      bDone.hidden = bUndo.hidden = kind !== "pts"; bDone.disabled = pts.length < 3 || busy; bUndo.disabled = !pts.length || busy;
      k.changed();
    }
    function left() { return !GVC.onScreen(k.stage); }   // (the map is not what the player looks at any more)
    // (the button or the map has the keyboard: Escape is listened for on the page, only while a tool is on. A name list that is open takes its own Escape first.)
    function key(e) {
      if (left()) { stop(); return; }   // (another page of the app shows: its keys are its own, and the tool is over)
      var t = e.target, field = t && (t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA");
      if (e.key === "Escape" && !(field && t.getAttribute("aria-expanded") === "true")) { e.preventDefault(); e.stopPropagation(); stop(); }
      else if (kind === "pts" && !field && e.key === "Backspace") { e.preventDefault(); undo(); }
      else if (kind === "pts" && !field && e.key === "Enter" && !(t && t.tagName === "BUTTON")) { e.preventDefault(); done(); }
    }
    function start(what, p) { stop(true); kind = what; place = p || null; pts = []; busy = false; document.addEventListener("keydown", key, true); sync(); }
    function stop(quiet) { if (!kind) return; kind = ""; place = null; pts = []; busy = false; document.removeEventListener("keydown", key, true); if (!quiet) sync(); else k.stage.classList.remove("tool"); }
    function undo() { if (busy || !pts.length) return; pts.pop(); sync(); }
    function done() {
      if (busy || kind !== "pts" || pts.length < 3) return;
      busy = true; sync();
      k.click("pts", null, place, pts.slice()).then(function (ok) { busy = false; if (ok) stop(); else if (kind) sync(); });
    }
    return {
      root: box,
      on: function () { return kind; },
      place: function () { return place; },
      pts: function () { return kind === "pts" ? pts : null; },
      start: start, stop: stop,
      /** asked by the map's clock: a tool that was left on is over. (A window that is only minimised keeps it.) */
      check: function () { if (kind && left()) stop(); },
      /** a click on the map (q: where on the ground, null: past the edge of the body) */
      click: function (q) {
        if (!kind || busy) return;
        if (!q) { k.out(); return; }
        if (kind === "add") { stop(); k.click("add", q, null, null); return; }   // (over before anything else happens: a second quick click is a plain one)
        if (pts.length >= 200) return;
        pts.push([+q[0].toFixed(6), +q[1].toFixed(6)]); sync();
      }
    };
  };
})();
