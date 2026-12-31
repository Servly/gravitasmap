"use strict";
// WAYPOINTS' System and Body boxes (app 0.9.85): the names are offered while you type, as in Slingshot's destination box and the Logbook search.
// This computer's own names come at once (where you are, the places you saved, the systems your Logbook knows), then, if Online Name Suggestions is
// on, gravitasmap.com's (Rust asks, see waypoints/names.rs). A pick fills the box and goes through the page's own "change" handler, so Rust saves it
// as it saves any typed edit. Nothing is picked unless you press Enter on a name you moved to, or click one. The keyboard stays with the box.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk, tr = function (k, v) { return h.tr(k, v); }, call = function (n, a) { return h.invoke(n, a); };
  var ID = "wp-ac", SEL = 'input[data-f="system"],input[data-f="body"],input[data-f="mined"]', LATER = 220;

  /** `rows`: the element that holds the rows (the boxes are found as they come and go), `scroller`: what scrolls them (the list closes when it moves) */
  window.GVWpNames = function (rows, scroller) {
    var box = document.getElementById(ID), input = null, list = [], at = -1, seq = 0, timer = 0;
    if (!box) {
      box = mk("ul", "wp-ac"); box.id = ID; box.setAttribute("role", "listbox"); box.hidden = true;
      document.body.appendChild(box);
    }
    box.setAttribute("aria-label", tr("wp.ac"));
    // (mousedown, not click: the box keeps the keyboard and the list is not closed under the pointer)
    function down(e) { var li = e.target.closest && e.target.closest("li"); e.preventDefault(); if (li) pick(+li.getAttribute("data-i")); }

    function kind(e) { return e.getAttribute("data-f"); }   // ("mined": what is mined at a place, never asked online)
    function systemOf(e) { var r = e.closest(".wp-row"), s = r && r.querySelector('[data-f="system"]'); return s ? s.value.trim() : ""; }
    function note(n) { return n ? tr("wp.ac." + n) : ""; }

    function close() {
      clearTimeout(timer); seq++; list = []; at = -1; box.hidden = true; box.textContent = "";
      if (input) { input.setAttribute("aria-expanded", "false"); input.removeAttribute("aria-activedescendant"); }
    }
    function place() {
      if (!input || !input.isConnected) { close(); return; }
      var r = input.getBoundingClientRect(), vh = window.innerHeight || 600, vw = window.innerWidth || 800;
      var w = Math.min(Math.max(r.width, 260), vw - 16);
      box.style.width = w + "px"; box.style.left = Math.max(8, Math.min(r.left, vw - w - 8)) + "px";
      var room = vh - r.bottom - 12, need = Math.min(box.scrollHeight + 12, 300);
      if (room < need && r.top > room) { box.style.top = ""; box.style.bottom = Math.max(8, vh - r.top + 4) + "px"; box.style.maxHeight = Math.max(80, Math.min(300, r.top - 16)) + "px"; }
      else { box.style.bottom = ""; box.style.top = (r.bottom + 4) + "px"; box.style.maxHeight = Math.max(80, Math.min(300, room)) + "px"; }
    }
    function show(items) {
      var keep = at >= 0 && list[at] ? list[at].v : null;
      // (the box holds exactly that name already: nothing to offer)
      if (items.length === 1 && input && items[0].v === input.value) items = [];
      list = items; at = -1; box.textContent = "";
      items.forEach(function (it, i) {
        var li = mk("li"); li.id = ID + "-" + i; li.setAttribute("role", "option"); li.setAttribute("data-i", i);
        li.appendChild(mk("span", "n", it.v));
        var t = note(it.n); if (t) li.appendChild(mk("span", "t", t));
        if (it.v === keep) { at = i; li.setAttribute("aria-selected", "true"); }
        box.appendChild(li);
      });
      box.hidden = !items.length;
      if (input) { input.setAttribute("aria-expanded", items.length ? "true" : "false"); if (at >= 0) input.setAttribute("aria-activedescendant", ID + "-" + at); else input.removeAttribute("aria-activedescendant"); }
      if (items.length) place();
    }
    function ask(e, online) {
      var my = ++seq, k = kind(e), text = e.value, sys = k === "body" ? systemOf(e) : "";
      call("wp_suggest", { kind: k, text: text, system: sys, online: online }).then(function (r) {
        if (my !== seq || input !== e || !e.isConnected || !r) return;
        show((r.items || []).filter(function (x) { return x && typeof x.v === "string"; }));
      }).catch(function () {});
    }
    function start(e) {
      input = e; clearTimeout(timer); box.onmousedown = down;   // (one list for every place it is used in: the clicks are the box's that has it now)
      e.setAttribute("role", "combobox"); e.setAttribute("aria-autocomplete", "list"); e.setAttribute("aria-controls", ID);
      ask(e, false);
      // the online names come a moment later (only worth asking once the typing pauses, and only when there is something to ask with)
      var k = kind(e), enough = k === "mined" ? false : k === "system" ? e.value.trim().length >= 2 : systemOf(e).length >= 2;
      if (enough) timer = setTimeout(function () { if (input === e) ask(e, true); }, LATER);
    }
    function pick(i) {
      var it = list[i], e = input; if (!it || !e) return;
      var wasSystem = kind(e) === "system", row = e.closest(".wp-row");
      e.value = it.v; close();
      e.dispatchEvent(new Event("change", { bubbles: true }));
      // (a system picked: the body box is next, with its own names)
      if (wasSystem && row) { var b = row.querySelector('[data-f="body"]'); if (b && !b.value.trim()) setTimeout(function () { b.focus(); }, 0); }
    }
    function mark(i) {
      var ch = box.children;
      for (var j = 0; j < ch.length; j++) ch[j].removeAttribute("aria-selected");
      at = i;
      if (i >= 0 && ch[i]) { ch[i].setAttribute("aria-selected", "true"); input.setAttribute("aria-activedescendant", ch[i].id); ch[i].scrollIntoView({ block: "nearest" }); }
      else input.removeAttribute("aria-activedescendant");
    }

    rows.addEventListener("focusin", function (ev) { var e = ev.target; if (e.matches && e.matches(SEL)) start(e); });
    rows.addEventListener("input", function (ev) { var e = ev.target; if (e.matches && e.matches(SEL)) start(e); });
    rows.addEventListener("focusout", function (ev) { if (ev.target === input) close(); });
    // (capture: the page's own Enter handler, which leaves the box, must not see an Enter that picks a name)
    rows.addEventListener("keydown", function (ev) {
      var e = ev.target; if (!(e.matches && e.matches(SEL)) || e !== input) return;
      var n = list.length, open = !box.hidden && n > 0;
      if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
        if (!open) { start(e); ev.preventDefault(); return; }
        ev.preventDefault(); mark(ev.key === "ArrowDown" ? (at + 1) % n : (at <= 0 ? n : at) - 1);
      } else if (ev.key === "Enter" && open && at >= 0) { ev.preventDefault(); ev.stopPropagation(); pick(at); }
      else if (ev.key === "Escape" && open) { ev.preventDefault(); ev.stopPropagation(); close(); }
      else if (ev.key === "Tab") close();
    }, true);
    if (scroller) scroller.addEventListener("scroll", close);
    window.addEventListener("resize", close);
    return { close: close };
  };
})();
