"use strict";
// THE MINING PAGE and WAYPOINTS together (feedback row 8): a body becomes a waypoint with what is mined there, then the Waypoints page's own small window asks for the ring,
// the size and the rigs. A place that is saved already is opened, not added twice. "Go": the system's name for the Galaxy Map, and the guide to the saved place there.
(function () {
  if (!window.GVC) return;
  var h = GVC.h;
  function tr(k, v) { return h.tr(k, v); }
  function call(n, a) { return h.invoke(n, a); }
  function same(a, b) { return String(a || "").trim().toLowerCase() === String(b || "").trim().toLowerCase(); }
  function all() { return call("wp_all").then(function (v) { return (v && (v.items || v.list)) || (Array.isArray(v) ? v : []); }); }
  /** f: { system, body, mined, location_no, lat, lon } , back: the element that gets the keyboard back */
  function add(f, back) {
    return all().catch(function () { return []; }).then(function (l) {
      var m = l.filter(function (w) { return same(w.body, f.body) && (f.location_no ? w.location_no === f.location_no : !w.mined || same(w.mined, f.mined)); })[0];
      if (m) { h.toast(tr("mine.wp.there")); return m; }
      return window.GVWp.addPlace(f).then(function (w) { h.toast(tr("mine.wp.added", { body: f.body })); return w; });
    }).then(function (w) {
      if (window.GVWpPlace) GVWpPlace.dialog(w, { live: function () { return null; }, toast: h.toast, saved: function () { }, points: function () { var b = document.querySelector('.nav[data-view="waypoints"]'); if (b) b.click(); }, closed: function () { if (back && back.isConnected) back.focus(); } });
      return w;
    }).catch(function () { h.toast(tr("mine.wp.no")); });
  }
  /** Many places at once, without a window: one after the other, only those that are not there. */
  function addAll(l) {
    var n = 0, have = [];
    return all().then(function (w) {
      have = w.slice();
      return l.reduce(function (p, f) { return p.then(function () {
        if (have.some(function (w) { return same(w.body, f.body) && w.location_no === f.location_no; })) return;
        return window.GVWp.addPlace(f).then(function (w) { n++; have.push(w || f); });
      }); }, Promise.resolve());
    }).then(function () { h.toast(tr("mine.log.saved", { n: n })); }, function () { h.toast(tr("mine.wp.no")); });
  }
  function go(system, body) {
    var say = function (k) { h.toast(tr(k, { system: system })); };
    var copied = navigator.clipboard && navigator.clipboard.writeText ? navigator.clipboard.writeText(system).then(function () { return true; }, function () { return false; }) : Promise.resolve(false);
    return copied.then(function (ok) {
      if (!body) { say(ok ? "mine.go.copied" : "mine.go.no"); return; }
      return all().then(function (l) {
        var w = l.filter(function (w) { return same(w.body, body) && typeof w.lat === "number"; })[0];
        if (!w) { say(ok ? "mine.go.copied" : "mine.go.no"); return; }
        return call("wp_set_guide", { id: w.id }).then(function () { say(ok ? "mine.go.guide" : "mine.go.no"); });
      }).catch(function () { say(ok ? "mine.go.copied" : "mine.go.no"); });
    });
  }
  window.GVMineWp = { add: add, addAll: addAll, go: go };
})();
