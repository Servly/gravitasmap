"use strict";
// The windows, in one table for Edit HUD (editor.js) and the menu and app pages (combatui.js): their names, "Shows with", how long the timed
// ones stay, and which tab of Edit HUD each is in. The three never differ: change them here only. Every page loads this file before those two.
window.GVHud = (function () {
  var NAMES = { status: "Status", alert: "Interdiction", target: "Target", targets: "Targets by Value", feed: "Kill Feed", fight: "Current Fight", speed: "Time to Kill", bounty: "Bounty Counter", report: "Combat Report", banner: "COMBAT Banner", shortcuts: "Keys", sysmap: "System Map", modecard: "Mode Card", lookout: "Local Instance", lookwarn: "Local Instance Warning", thargoid: "Thargoid", xenoreport: "Xeno Hunt Report", inputs: "Input Display", pvp: "PVP Mode Chip", slingshot: "Slingshot Card", waypoints: "Waypoints", wpcompass: "Waypoint Compass", wpmap: "Waypoint Map" };
  // "Shows with": the value and its name (the game's panel names), and the same values in one group for each panel
  var WHEN = [["always", "Main Panel"], ["main_l", "Main Panel Left"], ["main_r", "Main Panel Right"], ["main_t", "Main Panel Top"], ["ext", "Left Panel (1)"], ["comms", "Comms Panel (2)"],
              ["role", "Role Panel (3)"], ["int", "Right Panel (4)"], ["role_l", "Role Panel (3) Left"], ["role_t", "Role Panel (3) Top"], ["int_t", "Right Panel (4) Top"]];
  var PANELS = [["menu.w.g.main", ["always", "main_l", "main_r", "main_t"]], ["menu.w.g.left", ["ext"]], ["menu.w.g.comms", ["comms"]], ["menu.w.g.role", ["role", "role_l", "role_t"]], ["menu.w.g.right", ["int", "int_t"]]];
  // these windows have no "Shows with": they stay with the main view
  var NO_WHEN = { thargoid: 1, xenoreport: 1, inputs: 1, pvp: 1 };
  // how long the timed windows stay, seconds: the engine's own defaults (combat.rs SECS, a cargo test keeps them equal).
  // The Combat Report's duration is the report_s setting.
  var SECS = { alert: 120, banner: 4, shortcuts: 10, modecard: 4, lookwarn: 5, xenoreport: 60 };
  var TABS = ["combat", "xeno", "pvp", "instance", "travel", "side"];
  // "Shows with" values that wait for a side panel of the game (combat.rs WHEN): such a window is never on screen with the front ones
  var SIDE = { ext: 1, comms: 1, role: 1, int: 1, role_l: 1, role_t: 1, int_t: 1 };
  // the tab of each window that is not Combat's
  var HOME = { thargoid: "xeno", xenoreport: "xeno", inputs: "pvp", pvp: "pvp", lookout: "instance", lookwarn: "instance", slingshot: "travel", sysmap: "travel", waypoints: "travel", wpcompass: "travel", wpmap: "travel" };
  // short-lived windows are left out unless chosen in Edit HUD's list: they would lie over the ones that stay
  var BRIEF = { report: 1, banner: 1, shortcuts: 1, modecard: 1, lookwarn: 1, xenoreport: 1 };
  /** every window is in exactly one tab: Side Panels when it waits for a side panel, else its own */
  function tabOf(k, when) { return SIDE[when] ? "side" : HOME[k] || "combat"; }
  function inTab(tab, k, when) { return tabOf(k, when) === tab; }
  /** a timed window's duration: the setting's key, its range, its default and the seconds now (null: not a timed window) */
  function timed(S, k) {
    if (k === "report") return { key: "report_s", min: 5, max: 600, def: 10, now: S && S.report_s != null ? Math.round(S.report_s) : 10 };
    if (SECS[k] == null) return null;
    var w = S && S.win && S.win[k];
    return { key: "win." + k + ".secs", prop: "secs", min: 1, max: 600, def: SECS[k], now: w && w.secs > 0 ? w.secs : SECS[k] };
  }
  /** what to send for what was typed: nothing or not a number = the window's own default (-1, the report: its 10 seconds) */
  function secsValue(d, text) {
    var n = Math.round(parseFloat(text));
    if (!isFinite(n)) return d.prop ? -1 : d.def;
    return Math.max(d.min, Math.min(d.max, n));
  }
  return { NAMES: NAMES, WHEN: WHEN, PANELS: PANELS, NO_WHEN: NO_WHEN, SECS: SECS, TABS: TABS, BRIEF: BRIEF, tabOf: tabOf, inTab: inTab, timed: timed, secsValue: secsValue };
})();
