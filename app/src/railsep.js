/* The left menu's separators (0.9.86, players asked): a line between Favourites, as many as wanted, to make groups of one's own. A "+" shows in
   the gap between two buttons under the mouse, a click puts a line there. A line is dragged like a button (app.js), and goes with its x (on
   hover) or the Delete key. In the favourites list (localStorage gv_favs) a line is "-": an older app skips it. */
window.GVSep = (function () {
  var MARK = "-";
  // (translated tips: data-i18n-title, so a language change renames them too; t() gives the key back while the words are not loaded yet)
  function titled(el, key, t) { el.dataset.i18nTitle = key; var s = t(key); if (s !== key) el.title = s; return el; }
  function make(t) {
    var d = titled(document.createElement("div"), "tip.nav.sep", t); d.className = "fsep"; d.tabIndex = 0; d.setAttribute("role", "separator");
    var x = titled(document.createElement("button"), "tip.nav.sep.del", t); x.type = "button"; x.className = "fsx"; x.textContent = "×";
    d.appendChild(x); return d;
  }
  // two lines never lie on each other: neighbours become one, one at the very top merges into the Favourites label's own line, and lines
  // with no button left are gone. A line at the end stays (the next star goes under it).
  function tidy(list) {
    var out = list.filter(function (v, i) { return v !== MARK || (i > 0 && list[i - 1] !== MARK); });
    return out.some(function (v) { return v !== MARK; }) ? out : [];
  }
  // n lines for the menu, in order: the ones already there first, new ones as needed, the ones too many taken out
  function nodes(rail, n, t) {
    var have = Array.prototype.slice.call(rail.querySelectorAll(".fsep"));
    while (have.length > n) rail.removeChild(have.pop());
    while (have.length < n) have.push(make(t));
    return have;
  }
  /* o: t (translate), busy() (a drag is on), changed(move) (runs move() with the buttons gliding, then keeps the new list) */
  function init(rail, o) {
    var add = titled(document.createElement("button"), "tip.nav.sep.add", o.t), before = null;
    add.type = "button"; add.className = "fadd"; add.textContent = "+"; add.tabIndex = -1; rail.appendChild(add);
    function hide() { before = null; add.classList.remove("on"); }
    rail.addEventListener("pointermove", function (e) {
      if (e.buttons && e.target === add) return;   // (a press on the + with a shaking hand is still a click on it)
      if (e.pointerType === "touch" || e.buttons || o.busy()) return hide();
      var across = rail.clientWidth > rail.clientHeight;   // (a narrow window: the menu is a bar at the bottom)
      var list = rail.querySelectorAll(".nav.fv, .fsep"), rr = rail.getBoundingClientRect(), p = across ? e.clientX : e.clientY;
      for (var i = 1; i < list.length; i++) {
        var a = list[i - 1], b = list[i];
        if (!a.classList.contains("nav") || !b.classList.contains("nav")) continue;   // (never two lines next to each other)
        var qa = a.getBoundingClientRect(), qb = b.getBoundingClientRect();
        var gap = across ? (qa.right + qb.left) / 2 : (qa.bottom + qb.top) / 2;
        if (Math.abs(p - gap) > 7) continue;
        before = b;
        add.style.left = (across ? gap : (qa.left + qa.right) / 2) - rr.left + rail.scrollLeft + "px";
        add.style.top = (across ? (qa.top + qa.bottom) / 2 : gap) - rr.top + rail.scrollTop + "px";
        add.classList.add("on");
        return;
      }
      hide();
    });
    rail.addEventListener("pointerleave", hide);
    rail.addEventListener("pointerdown", function (e) { if (e.target !== add) hide(); });
    rail.addEventListener("wheel", hide, { passive: true });
    function remove(line) { o.changed(function () { rail.removeChild(line); }); }
    rail.addEventListener("click", function (e) {
      if (e.target === add) { var b = before; hide(); if (b) o.changed(function () { rail.insertBefore(make(o.t), b); }); return; }
      var x = e.target.closest && e.target.closest(".fsx");
      if (x) { hide(); remove(x.parentNode); }
    });
    rail.addEventListener("keydown", function (e) {
      if ((e.key !== "Delete" && e.key !== "Backspace") || !e.target.classList.contains("fsep")) return;
      e.preventDefault(); remove(e.target);
    });
  }
  return { MARK: MARK, is: function (v) { return v === MARK; }, tidy: tidy, nodes: nodes, init: init };
})();
