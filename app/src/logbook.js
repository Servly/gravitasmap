"use strict";
// GRAVITAS Logbook (0.9.81): the latest Journal lines, kept in the app's memory only (logbook.rs, the `logbook_get` command).
// A quick look at what the game just wrote: the home screen's box shows the newest few, the Logbook page shows all of them, and a
// click on a line opens everything the game wrote in it. Separate from Visits (which keeps a travel archive on disk).
// Every event has an icon: its own (OWN) or its family's (FAM, FICON). Events this file has never heard of get a family by their
// name's start (PREFIX), or the "other" icon. A Rust test (logbook.rs) checks that every event the app knows is listed in FAM.
// Only the main window loads this file (index.html), and it asks Rust only while the home screen or the Logbook page is shown.
(function () {
  var L = window.GVL = {};

  /*EVENTS*/
  var FAM = {
    jump: ["FSDJump", "StartJump", "FSDTarget", "NavRoute", "NavRouteClear", "JetConeBoost", "JetConeDamage"],
    cruise: ["SupercruiseEntry", "SupercruiseExit", "SupercruiseDestinationDrop", "USSDrop"],
    dock: ["Docked", "Undocked", "DockingRequested", "DockingGranted", "DockingDenied", "DockingCancelled", "DockingTimeout"],
    planet: ["ApproachBody", "LeaveBody", "Touchdown", "Liftoff", "ApproachSettlement"],
    scan: ["Scan", "FSSDiscoveryScan", "FSSAllBodiesFound", "FSSBodySignals", "FSSSignalDiscovered", "SAAScanComplete", "SAASignalsFound",
      "DiscoveryScan", "NavBeaconScan", "ScanBaryCentre", "DataScanned", "DatalinkScan", "CodexEntry", "ScanOrganic", "Scanned"],
    combat: ["Bounty", "FactionKillBond", "CapShipBond", "CombatBond", "PVPKill", "UnderAttack", "ShipTargeted", "Interdiction", "Interdicted",
      "EscapeInterdiction", "ShieldState", "FighterDestroyed", "LaunchFighter", "FighterRebuilt", "CrewLaunchFighter", "DockFighter"],
    danger: ["HeatWarning", "HeatDamage", "HullDamage", "CockpitBreached", "SystemsShutdown", "Died", "SelfDestruct", "Resurrect"],
    law: ["CommitCrime", "CrimeBountyPayoff", "CrimeVictim", "PayFines", "PayBounties", "PayLegacyFines", "ClearImpound"],
    trade: ["Cargo", "CollectCargo", "EjectCargo", "CargoDepot", "CargoTransfer", "Market", "MarketID", "MarketBuy", "MarketSell", "BuyTradeData"],
    mining: ["MiningRefined", "ProspectedAsteroid", "AsteroidCracked"],
    money: ["RedeemVoucher", "DatalinkVoucher", "SellExplorationData", "MultiSellExplorationData", "BuyExplorationData", "SellOrganicData",
      "NpcCrewPaidWage"],
    engineer: ["MaterialCollected", "MaterialDiscovered", "MaterialDiscarded", "MaterialTrade", "Materials", "Synthesis", "EngineerCraft",
      "EngineerContribution", "EngineerProgress", "EngineerApply", "EngineerLegacyConvert", "TechnologyBroker"],
    ship: ["Loadout", "ModuleBuy", "ModuleSell", "ModuleSellRemote", "ModuleStore", "ModuleRetrieve", "ModuleSwap", "ModuleInfo", "MassModuleStore",
      "FetchRemoteModule", "Outfitting", "Shipyard", "ShipyardBuy", "ShipyardNew", "ShipyardSell", "ShipyardSwap", "ShipyardTransfer",
      "ShipyardRedeem", "ShipRedeemed", "StoredShips", "StoredModules", "SetUserShipName", "SellShipOnRebuy"],
    service: ["RefuelAll", "RefuelPartial", "FuelScoop", "Repair", "RepairAll", "BuyAmmo", "BuyDrones", "SellDrones", "RestockVehicle", "Resupply",
      "AfmuRepairs", "RebootRepair", "RepairDrone", "LaunchDrone", "ReservoirReplenished"],
    mission: ["MissionAccepted", "MissionCompleted", "MissionFailed", "MissionAbandoned", "MissionRedirected", "Missions", "Passengers",
      "SearchAndRescue", "CommunityGoal", "CommunityGoalJoin", "CommunityGoalReward", "CommunityGoalDiscard", "ScientificResearch"],
    comms: ["ReceiveText", "SendText"],
    people: ["Friends", "WingInvite", "WingJoin", "WingAdd", "WingLeave", "CrewAssign", "CrewHire", "CrewFire", "CrewMemberJoins", "CrewMemberQuits",
      "CrewMemberRoleChange", "JoinACrew", "QuitACrew", "KickCrewMember", "EndCrewSession", "ChangeCrewRole", "NpcCrewRank", "SquadronStartup",
      "SquadronCreated", "JoinedSquadron", "LeftSquadron", "AppliedToSquadron", "InvitedToSquadron", "KickedFromSquadron", "SquadronPromotion",
      "SquadronDemotion", "DisbandedSquadron", "SharedBookmarkToSquadron", "WonATrophyForSquadron"],
    rank: ["Rank", "Progress", "Promotion", "Reputation", "Statistics", "Powerplay", "PowerplayJoin", "PowerplayLeave", "PowerplayDefect",
      "PowerplayCollect", "PowerplayDeliver", "PowerplayMerits", "PowerplayRank", "PowerplaySalary", "PowerplayVote", "PowerplayVoucher",
      "PowerplayFastTrack"],
    game: ["Fileheader", "Continued", "LoadGame", "NewCommander", "ClearSavedGame", "Commander", "GameModeChange", "Shutdown", "Status", "Music",
      "Screenshot", "Location", "ReservedNewContactDetails"],
    foot: ["Embark", "Disembark", "Backpack", "BackpackChange", "BackpackMaterials", "ShipLockerMaterials", "BuyMicroResource", "BookDropship", "CancelDropship", "BookTaxi", "CancelTaxi", "DropshipDeploy",
      "CollectItems", "DropItems", "ShipLocker", "SuitLoadout", "SwitchSuitLoadout", "CreateSuitLoadout", "DeleteSuitLoadout", "RenameSuitLoadout",
      "LoadoutEquipModule", "LoadoutRemoveModule", "UpgradeSuit", "UpgradeWeapon", "BuySuit", "SellSuit", "BuyWeapon", "SellWeapon",
      "BuyMicroResources", "SellMicroResources", "TradeMicroResources", "TransferMicroResources", "DeliverPowerMicroResources",
      "RequestPowerMicroResources", "UseConsumable"],
    srv: ["LaunchSRV", "DockSRV", "SRVDestroyed", "VehicleSwitch", "LaunchVessel"],
    carrier: ["CarrierJump", "CarrierBuy", "CarrierStats", "CarrierJumpRequest", "CarrierJumpCancelled", "CarrierLocation", "CarrierFinance",
      "CarrierBankTransfer", "CarrierDepositFuel", "CarrierCrewServices", "CarrierTradeOrder", "CarrierNameChange", "CarrierNameChanged",
      "CarrierDecommission", "CarrierCancelDecommission", "CarrierDockingPermission", "CarrierModulePack", "CarrierShipPack", "FCMaterials"],
    colony: ["ColonisationBeaconDeployed", "ColonisationConstructionDepot", "ColonisationContribution", "ColonisationSystemClaim",
      "ColonisationSystemClaimRelease", "CompleteConstruction"]
  };
  /*END*/

  // a new event the game starts writing one day: its family by how its name starts (the first match wins)
  var PREFIX = [["Carrier", "carrier"], ["Colonisation", "colony"], ["Squadron", "people"], ["Crew", "people"], ["Wing", "people"],
    ["Powerplay", "rank"], ["Mission", "mission"], ["CommunityGoal", "mission"], ["Module", "ship"], ["Shipyard", "ship"], ["Docking", "dock"],
    ["Supercruise", "cruise"], ["FSS", "scan"], ["SAA", "scan"], ["Scan", "scan"], ["Engineer", "engineer"], ["Material", "engineer"],
    ["Market", "trade"], ["Cargo", "trade"], ["Fighter", "combat"], ["Suit", "foot"], ["Weapon", "foot"], ["Repair", "service"],
    ["Refuel", "service"], ["Sell", "money"], ["Buy", "money"], ["Pay", "law"], ["Crime", "law"]];

  // one icon per family (24 x 24, lines only, drawn in the theme's cyan by hub.css)
  var FICON = {
    jump: '<path d="M3 12h10"/><path d="M10 8l4 4-4 4"/><circle cx="18.5" cy="12" r="2.5"/>',
    cruise: '<path d="M5 7l5 5-5 5M12 7l5 5-5 5"/>',
    dock: '<rect x="5" y="5" width="14" height="14" rx="3"/><path d="M9.5 12h5"/>',
    planet: '<circle cx="12" cy="12" r="6"/><path d="M2.5 15c3 2.6 16 2.6 19 0"/>',
    scan: '<circle cx="6" cy="18" r="1.6"/><path d="M6 12a6 6 0 0 1 6 6M6 7a11 11 0 0 1 11 11"/>',
    combat: '<circle cx="12" cy="12" r="6"/><path d="M12 3v4M12 17v4M3 12h4M17 12h4"/>',
    danger: '<path d="M12 4l9 16H3z"/><path d="M12 10v4.5M12 17.2v.3"/>',
    law: '<path d="M12 4v16M8 20h8M5 8h14"/><path d="M5 8l-2.5 5a2.5 2.5 0 0 0 5 0zM19 8l-2.5 5a2.5 2.5 0 0 0 5 0z"/>',
    trade: '<path d="M4 8l8-4 8 4v8l-8 4-8-4z"/><path d="M4 8l8 4 8-4M12 12v8"/>',
    mining: '<path d="M5 15l2-7 6-3 6 4 1 6-5 4H9z"/><path d="M9 11l3 2 3-2"/>',
    money: '<circle cx="12" cy="12" r="8"/><path d="M14.5 9.5c-.4-.9-1.4-1.5-2.5-1.5-1.4 0-2.5.8-2.5 2s1.1 1.6 2.5 2 2.5.8 2.5 2-1.1 2-2.5 2c-1.1 0-2.1-.6-2.5-1.5M12 6.5V8M12 16v1.5"/>',
    engineer: '<path d="M12 3l7.5 4.5v9L12 21l-7.5-4.5v-9z"/><circle cx="12" cy="12" r="2.5"/>',
    ship: '<path d="M12 3l7 16-7-4-7 4z"/>',
    service: '<path d="M14.5 5.5a4 4 0 0 0-5 5L4 16l4 4 5.5-5.5a4 4 0 0 0 5-5L16 12l-2.5-.5L13 9z"/>',
    mission: '<rect x="6" y="4.5" width="12" height="16" rx="2"/><path d="M9.5 4.5V3h5v1.5M9 10h6M9 14h4"/>',
    comms: '<path d="M4 6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4 3.5V16H6a2 2 0 0 1-2-2z"/>',
    people: '<circle cx="9" cy="9" r="3"/><path d="M3.5 19a5.5 5.5 0 0 1 11 0"/><path d="M15 6.5a3 3 0 0 1 0 5.5M17 14.3a5.5 5.5 0 0 1 3.5 4.7"/>',
    rank: '<path d="M5 11l7-5 7 5M5 17l7-5 7 5"/>',
    game: '<path d="M12 3v8"/><path d="M7 6.5a7 7 0 1 0 10 0"/>',
    foot: '<circle cx="12" cy="5.5" r="2.2"/><path d="M12 8.5v6M8 11.5h8M12 14.5l-3 6M12 14.5l3 6"/>',
    srv: '<rect x="4" y="9" width="16" height="6" rx="2"/><circle cx="7.5" cy="17.5" r="2"/><circle cx="16.5" cy="17.5" r="2"/><path d="M8 9l2-3h4l2 3"/>',
    carrier: '<path d="M3 14h18l-2 4H5z"/><path d="M7 14V9h5v5M14 14v-3h3v3"/>',
    colony: '<path d="M6 21V4"/><path d="M6 4h11l-2 4 2 4H6"/>',
    other: '<circle cx="12" cy="12" r="2.5"/><path d="M12 3.5v2M12 18.5v2M3.5 12h2M18.5 12h2"/>'
  };

  // the events seen most often get an icon of their own
  var OWN = {
    FSDJump: '<circle cx="12" cy="12" r="3.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>',
    FSDTarget: '<circle cx="12" cy="12" r="2"/><path d="M5 9V5h4M15 5h4v4M19 15v4h-4M9 19H5v-4"/>',
    NavRoute: '<circle cx="5" cy="18" r="1.8"/><circle cx="12" cy="10" r="1.8"/><circle cx="19" cy="5" r="1.8"/><path d="M6.2 16.5l4.6-5M13.6 9l3.8-3"/>',
    Undocked: '<rect x="3" y="6" width="12" height="12" rx="3"/><path d="M7 12h4M14 12h7M18 9l3 3-3 3"/>',
    Touchdown: '<path d="M12 3v11M8 10l4 4 4-4M4 20h16"/>',
    Liftoff: '<path d="M12 16V4M8 8l4-4 4 4M4 20h16"/>',
    ApproachSettlement: '<path d="M4 20V10l5-3v13M9 20V5l6 3v12M15 20v-8l5 2v6M3 20h18"/>',
    FSSDiscoveryScan: '<circle cx="12" cy="12" r="2"/><path d="M7.8 7.8a6 6 0 0 0 0 8.4M16.2 7.8a6 6 0 0 1 0 8.4M5 5a10 10 0 0 0 0 14M19 5a10 10 0 0 1 0 14"/>',
    CodexEntry: '<path d="M4 5h6a2 2 0 0 1 2 2v13a2 2 0 0 0-2-2H4zM20 5h-6a2 2 0 0 0-2 2v13a2 2 0 0 1 2-2h6z"/>',
    ScanOrganic: '<path d="M5 19C5 10 10 5 19 5c0 9-5 14-14 14z"/><path d="M5 19l8-8"/>',
    Interdicted: '<path d="M3 12h5M16 12h5"/><path d="M9 8l3 4-3 4M15 8l-3 4 3 4"/>',
    UnderAttack: '<path d="M12 3l2 6 6-2-4 5 4 5-6-2-2 6-2-6-6 2 4-5-4-5 6 2z"/>',
    ShieldState: '<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/>',
    HeatWarning: '<path d="M12 21c-3.5 0-6-2.5-6-6 0-4 4-6 4-10 2 1.5 3 3.5 3 5.5 1-1 1.5-2 1.5-3 2 1.5 3.5 4.5 3.5 7.5 0 3.5-2.5 6-6 6z"/>',
    HeatDamage: '<path d="M12 21c-3.5 0-6-2.5-6-6 0-4 4-6 4-10 2 1.5 3 3.5 3 5.5 1-1 1.5-2 1.5-3 2 1.5 3.5 4.5 3.5 7.5 0 3.5-2.5 6-6 6z"/><path d="M10 15l4 3"/>',
    Died: '<path d="M6 12a6 6 0 1 1 12 0v3h-2v3H8v-3H6z"/><circle cx="9.5" cy="11.5" r="1"/><circle cx="14.5" cy="11.5" r="1"/>',
    Resurrect: '<path d="M5 12a7 7 0 1 0 2-5"/><path d="M5 4v4h4M12 9v6M9 12h6"/>',
    MissionCompleted: '<rect x="6" y="4.5" width="12" height="16" rx="2"/><path d="M9.5 4.5V3h5v1.5M9 13l2 2 4-4"/>',
    MissionFailed: '<rect x="6" y="4.5" width="12" height="16" rx="2"/><path d="M9.5 4.5V3h5v1.5M9.5 10.5l5 5M14.5 10.5l-5 5"/>',
    RefuelAll: '<path d="M12 3c3 4 6 7.5 6 11a6 6 0 0 1-12 0c0-3.5 3-7 6-11z"/>',
    FuelScoop: '<circle cx="7" cy="7" r="3"/><path d="M12 9c2.5 3.2 5 6 5 8.8a5 5 0 0 1-10 0c0-1 .3-2 .8-3"/>',
    Music: '<path d="M9 18V6l10-2v12"/><circle cx="7" cy="18" r="2"/><circle cx="17" cy="16" r="2"/>',
    Screenshot: '<rect x="3" y="7" width="18" height="12" rx="2"/><path d="M8.5 7L10 4.5h4L15.5 7"/><circle cx="12" cy="13" r="3"/>',
    Location: '<path d="M12 21s-6.5-6-6.5-11a6.5 6.5 0 0 1 13 0c0 5-6.5 11-6.5 11z"/><circle cx="12" cy="10" r="2.3"/>',
    Statistics: '<path d="M5 20V11M10 20V5M15 20v-7M20 20v-4M3 20h18"/>',
    Synthesis: '<path d="M9.5 3h5M10 3v6l-5 9.5A1.5 1.5 0 0 0 6.3 21h11.4a1.5 1.5 0 0 0 1.3-2.5L14 9V3"/><path d="M7.5 15h9"/>',
    Embark: '<circle cx="8" cy="5.5" r="2"/><path d="M8 8.5v6M8 14.5l-2.5 5M8 14.5l2.5 5M13 12h7M17 9l3 3-3 3"/>',
    Disembark: '<circle cx="16" cy="5.5" r="2"/><path d="M16 8.5v6M16 14.5l-2.5 5M16 14.5l2.5 5M11 12H4M7 9l-3 3 3 3"/>'
  };

  var BY = {};
  Object.keys(FAM).forEach(function (f) { FAM[f].forEach(function (e) { BY[e] = f; }); });

  L.fam = function (ev) {
    if (BY[ev]) return BY[ev];
    for (var i = 0; i < PREFIX.length; i++) if (String(ev).indexOf(PREFIX[i][0]) === 0) return PREFIX[i][1];
    return "other";
  };
  L.iconOf = function (ev) { return OWN[ev] || FICON[L.fam(ev)] || FICON.other; };
  L.svg = function (ev) { return '<svg class="lgi" viewBox="0 0 24 24" aria-hidden="true">' + L.iconOf(ev) + "</svg>"; };

  /* ---------- one line in a few words, from the game's own fields (names stay as the game wrote them) ---------- */
  // the game's own codes, when it wrote no readable text (0.9.81): "$ShipName_General; Kara Vance" gives the name after the ";",
  // "$npc_name_decorate:#name=Kara;" the name, "$UtilitySuit_Class1_Name;" "UtilitySuit Class1"
  function tidy(v) {
    if (v.charAt(0) !== "$") return v;
    var m = /:#name=([^;]*)/.exec(v); if (m && m[1].trim()) return m[1].trim();
    var i = v.indexOf(";"), rest = i >= 0 ? v.slice(i + 1).trim() : "";
    if (rest) return rest;
    return v.slice(1, i >= 0 ? i : v.length).split(":#")[0].replace(/_name$/i, "").replace(/_/g, " ").trim();
  }
  function s(d, k) {
    var v = d[k + "_Localised"];
    if (v == null || v === "") v = d[k];
    return v == null || typeof v === "object" ? "" : tidy(String(v));
  }
  L.val = s;   // (jl-say.js: the History page writes the same values into its sentences)
  // numbers, units, times and days in the app's language, never the PC's (setLoc runs again in L.redraw when the language changes)
  var loc = "en", NF = {}, fT = null, fD = null;
  function setLoc() {
    var c = String(H && H.lang ? H.lang() : "en").toLowerCase();
    loc = c === "pt-br" || c === "pt" ? "pt-BR" : ["de", "es", "fr", "ru"].indexOf(c.slice(0, 2)) >= 0 ? c.slice(0, 2) : "en";
    NF = {};
    fT = new Intl.DateTimeFormat(loc, { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" });
    fD = new Intl.DateTimeFormat(loc, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  }
  function num(n, k) { k = k || 0; var f = NF[k] || (NF[k] = new Intl.NumberFormat(loc, { minimumFractionDigits: k, maximumFractionDigits: k })); return f.format(Number(n)); }
  function tt(k, o) { return H ? H.t(k, o) : k; }
  function cr(n) { n = Number(n); return isFinite(n) ? tt("logbook.u.cr", { n: num(Math.round(n)) }) : ""; }
  function join() { return Array.prototype.filter.call(arguments, function (x) { return x !== "" && x != null; }).join(" · "); }
  function pct(x) { x = Number(x); return isFinite(x) ? (NF.p || (NF.p = new Intl.NumberFormat(loc, { style: "percent", maximumFractionDigits: 0 }))).format(x) : ""; }
  function sum(a) { return Array.isArray(a) ? a.reduce(function (t, m) { return t + (Number(m && m.Count) || 0); }, 0) : 0; }
  function owed(d) { var t = Number(d.Fine) || 0; (Array.isArray(d.Jurisdictions) ? d.Jurisdictions : []).forEach(function (j) { t += (Number(j && j.Fine) || 0) + (Number(j && j.Bounty) || 0); }); return t; }
  var SAY = {
    FSDJump: function (d) { return join(s(d, "StarSystem"), d.JumpDist ? tt("logbook.u.ly", { n: num(d.JumpDist, 2) }) : ""); },
    CarrierJump: function (d) { return join(s(d, "StarSystem"), s(d, "Body")); },
    Location: function (d) { return join(s(d, "StarSystem"), d.Docked ? s(d, "StationName") : s(d, "Body")); },
    Docked: function (d) { return join(s(d, "StationName"), s(d, "StarSystem")); },
    DockingGranted: function (d) { return join(s(d, "StationName"), d.LandingPad != null ? tt("logbook.u.pad", { n: d.LandingPad }) : ""); },
    DockingDenied: function (d) { return join(s(d, "StationName"), s(d, "Reason")); },
    SupercruiseExit: function (d) { return join(s(d, "Body"), s(d, "StarSystem")); },
    SupercruiseDestinationDrop: function (d) { return s(d, "Type"); },
    StartJump: function (d) { return join(s(d, "JumpType"), s(d, "StarSystem")); },
    FSDTarget: function (d) { return join(s(d, "Name"), d.RemainingJumpsInRoute != null ? tt("logbook.u.jumps", { n: d.RemainingJumpsInRoute }) : ""); },
    ApproachSettlement: function (d) { return join(s(d, "Name"), s(d, "BodyName")); },
    Touchdown: function (d) { return join(s(d, "Body"), d.Latitude != null ? Number(d.Latitude).toFixed(4) + ", " + Number(d.Longitude).toFixed(4) : ""); },
    Liftoff: function (d) { return s(d, "Body"); },
    Scan: function (d) { return join(s(d, "BodyName"), s(d, "PlanetClass") || s(d, "StarType")); },
    FSSDiscoveryScan: function (d) { return join(s(d, "SystemName"), d.BodyCount != null ? tt("logbook.u.bodies", { n: d.BodyCount }) : ""); },
    FSSSignalDiscovered: function (d) { return s(d, "SignalName"); },
    Bounty: function (d) { return join(s(d, "Target"), cr(d.TotalReward != null ? d.TotalReward : d.Reward)); },
    FactionKillBond: function (d) { return join(s(d, "VictimFaction"), cr(d.Reward)); },
    RedeemVoucher: function (d) { return join(s(d, "Type"), cr(d.Amount)); },
    // 4.5.0.0 (Law & Disorder): the fine or bounty moved into Jurisdictions (one entry per faction or Power); older games wrote Fine on the line itself
    CommitCrime: function (d) { return join(s(d, "CrimeType"), s(d, "Victim"), owed(d) ? cr(owed(d)) : ""); },
    CrimeBountyPayoff: function (d) { return owed(d) ? cr(owed(d)) : ""; },
    ShipTargeted: function (d) { return d.TargetLocked === false ? "" : join(s(d, "Ship"), s(d, "PilotName")); },
    Interdicted: function (d) { return join(s(d, "Interdictor"), d.Submitted ? tt("logbook.u.submitted") : ""); },
    Died: function (d) { return s(d, "KillerName") || (Array.isArray(d.Killers) ? d.Killers.map(function (k) { return k.Name || ""; }).join(", ") : ""); },
    HullDamage: function (d) { return pct(d.Health); },
    ShieldState: function (d) { return tt(d.ShieldsUp ? "logbook.u.up" : "logbook.u.down"); },
    MissionAccepted: function (d) { return s(d, "LocalisedName") || s(d, "Name"); },
    MissionCompleted: function (d) { return join(s(d, "LocalisedName") || s(d, "Name"), d.Reward ? cr(d.Reward) : ""); },
    ReceiveText: function (d) { var f = s(d, "From"), m = s(d, "Message"); return f ? f + ": " + m : m; },
    SendText: function (d) { return join(s(d, "To"), s(d, "Message")); },
    MarketBuy: function (d) { return join((d.Count != null ? num(d.Count) : "") + " × " + s(d, "Type"), cr(d.TotalCost)); },
    MarketSell: function (d) { return join((d.Count != null ? num(d.Count) : "") + " × " + s(d, "Type"), cr(d.TotalSale)); },
    MaterialCollected: function (d) { return s(d, "Name") + (d.Count ? " × " + d.Count : ""); },
    MiningRefined: function (d) { return s(d, "Type"); },
    Loadout: function (d) { return join(s(d, "ShipName"), s(d, "Ship")); },
    LoadGame: function (d) { return join(s(d, "Commander"), s(d, "Ship"), s(d, "GameMode")); },
    Commander: function (d) { return s(d, "Name"); },
    Fileheader: function (d) { return join(s(d, "gameversion"), s(d, "build")); },
    RefuelAll: function (d) { return join(d.Amount != null ? tt("logbook.u.t", { n: num(d.Amount, 1) }) : "", cr(d.Cost)); },
    RepairAll: function (d) { return cr(d.Cost); },
    Embark: function (d) { return join(d.SRV ? "SRV" : d.Taxi ? tt("logbook.u.taxi") : "", s(d, "Body")); },
    Disembark: function (d) { return join(d.SRV ? "SRV" : d.Taxi ? tt("logbook.u.taxi") : "", s(d, "Body")); },
    Cargo: function (d) { return d.Count != null ? tt("logbook.u.t", { n: num(d.Count) }) : ""; },
    ColonisationContribution: function (d) { return Array.isArray(d.Contributions) ? d.Contributions.map(function (c) { return s(c, "Name") + " × " + num(c.Amount); }).join(", ") : ""; },
    ColonisationConstructionDepot: function (d) { return d.ConstructionProgress != null ? tt("logbook.u.built", { n: pct(d.ConstructionProgress) }) : ""; },
    // the snapshots the game writes as it starts: a few counts, not the whole list (the details show it all)
    Missions: function (d) { return Array.isArray(d.Active) ? tt("logbook.u.active", { n: d.Active.length }) : ""; },
    Materials: function (d) { return tt("logbook.u.mats", { a: num(sum(d.Raw)), b: num(sum(d.Manufactured)), c: num(sum(d.Encoded)) }); },
    EngineerProgress: function (d) { return Array.isArray(d.Engineers) ? tt("logbook.u.eng", { n: d.Engineers.length }) : join(s(d, "Engineer"), s(d, "Progress")); },
    WingJoin: function (d) { return Array.isArray(d.Others) ? tt("logbook.u.wing", { n: d.Others.length + 1 }) : ""; },
    Friends: function (d) { return join(s(d, "Name"), s(d, "Status")); },
    Screenshot: function (d) { return join(s(d, "Body"), s(d, "System")); },
    CarrierLocation: function (d) { return join(s(d, "CarrierType"), s(d, "StarSystem")); },
    Promotion: function (d) { return Object.keys(d).filter(function (k) { return k !== "event" && k !== "timestamp"; }).join(", "); }
  };
  ["Undocked", "DockingRequested", "DockingCancelled", "DockingTimeout"].forEach(function (e) { SAY[e] = function (d) { return s(d, "StationName"); }; });
  SAY.Market = SAY.Docked;
  ["ApproachBody", "LeaveBody"].forEach(function (e) { SAY[e] = function (d) { return s(d, "Body"); }; });
  ["SupercruiseEntry"].forEach(function (e) { SAY[e] = function (d) { return s(d, "StarSystem"); }; });
  ["MissionFailed", "MissionAbandoned", "MissionRedirected"].forEach(function (e) { SAY[e] = SAY.MissionAccepted; });
  // the fields worth showing when an event has no rule of its own (the first one the line has)
  var KEYS = ["StarSystem", "SystemName", "StationName", "Body", "BodyName", "Name", "LocalisedName", "Type", "Target", "Ship", "ShipType",
    "Faction", "Engineer", "Category", "Signal", "System", "Destination", "Item", "Module", "Reason", "Message", "SquadronName"];
  // ... and when it has none of them: its first few plain fields ("Combat 6 · Trade 9"), not the numbers that only name things
  function plain(d) {
    var out = [];
    Object.keys(d).forEach(function (k) {
      var v = d[k];
      if (out.length >= 3 || k === "event" || k === "timestamp" || /ID$|Address$|_Localised$/.test(k)) return;
      if (typeof v === "number") out.push(k + " " + (Math.round(v * 100) / 100));
      else if (typeof v === "string" && v && v.charAt(0) !== "$") out.push(k + " " + tidy(String(d[k + "_Localised"] || v)));
    });
    return out.join(" · ");
  }
  L.line = function (d) {
    var f = SAY[d.event], out = "";
    if (f) { try { out = f(d) || ""; } catch (e) { out = ""; } }
    if (out) return out;
    for (var i = 0; i < KEYS.length; i++) { var v = s(d, KEYS[i]); if (v) return v; }
    return plain(d);
  };

  // the words GRAVITAS itself puts beside the game's values in a row: [event, what the line has in it, the words]. The library's search finds them too.
  L.shown = function () {
    var u = function (k) { return tt("logbook.u." + k, { n: " ", a: " ", b: " ", c: " " }).replace(/[:·\s]+/g, " ").trim(); };
    return [["DockingGranted", '"LandingPad":', u("pad")], ["FSDTarget", '"RemainingJumpsInRoute":', u("jumps")], ["FSSDiscoveryScan", '"BodyCount":', u("bodies")],
      ["Interdicted", '"Submitted":true', u("submitted")], ["ShieldState", '"ShieldsUp":true', u("up")], ["ShieldState", '"ShieldsUp":false', u("down")],
      ["Embark", '"Taxi":true', u("taxi")], ["Disembark", '"Taxi":true', u("taxi")], ["ColonisationConstructionDepot", '"ConstructionProgress":', u("built")],
      ["Missions", '"Active":', u("active")], ["Materials", '"Raw":', u("mats")], ["EngineerProgress", '"Engineers":', u("eng")], ["WingJoin", '"Others":', u("wing")]];
  };

  /* ---------- the list: rows kept here, newest first; Rust is asked for the lines after the last number ---------- */
  // A row (0.9.81): one line, or the same event in a row (logbook.rs). { r: its run (the number of its first line), live, c: its lines
  // (the older ones only counted), lines: the kept ones, newest first }. A line whose run is the top row's joins that row.
  var H = null, last = 0, rows = [], keep = 50, busy = false, timer = null, q = "", HOME = 5, EVERY = 2000, on = true;   // (on: the player's switch, from Rust)
  // the Journal stamps UTC ("2026-11-16T09:45:30Z"): shown in this PC's own time, with the day when it is not today
  function when(ts) {
    var d = new Date(ts);
    if (isNaN(d)) return String(ts || "").slice(11, 19);
    if (!fT) setLoc();
    return d.toDateString() === new Date().toDateString() ? fT.format(d) : fD.format(d);
  }
  // the time as the game wrote it, for the tip of a time (the rows show this PC's own)
  function utc(ts) { var m = /^(\d{4}-\d\d-\d\d)T(\d\d:\d\d:\d\d)/.exec(String(ts || "")); return m && H ? H.t("logbook.utc", { t: m[1] + " " + m[2] }) : ""; }
  function clock(el, ts) { el.textContent = when(ts); el.title = utc(ts); }
  function shownView() { var v = H && H.view(); return v === "hub" || v === "logbook" ? v : ""; }

  L.start = function (h) {
    H = h;
    if (timer) clearInterval(timer);
    timer = setInterval(function () { if (!document.hidden && shownView()) L.poke(); }, EVERY);
    var f = document.getElementById("lbFind");
    if (f) f.addEventListener("input", function () { q = f.value.trim().toLowerCase(); filter(); });
    // the switch at the top of the Logbook page: off, Rust keeps no new line (the ones kept stay); kept for the next start
    var sw = document.getElementById("lbOn");
    if (sw) sw.addEventListener("click", function () {
      on = sw.getAttribute("aria-checked") !== "true"; draw(null);
      if (H.invoke) H.invoke("logbook_set", { on: on }).then(function () { L.poke(); }).catch(function () {});
    });
    L.redraw();
  };
  // asks Rust now (the page or the home screen just came into view)
  L.poke = function () {
    if (!H || !H.invoke || busy) return;
    busy = true;
    H.invoke("logbook_get", { after: last }).then(function (r) {
      busy = false;
      if (!r || !Array.isArray(r.entries)) return;
      var was = on; on = r.on !== false; keep = r.keep || keep;
      if (r.reset) rows = [];
      var top = rows[0] || null, grew = 0, fresh = 0, past = false;
      r.entries.forEach(function (e) {   // oldest first
        var h = rows[0];
        if (h && h.r === e.r) {
          h.lines.unshift(e); h.c = e.c || h.c + 1; if (h.lines.length > keep) h.lines.length = keep; h._find = h._all = null;
          if (h === top) grew++;
        } else { rows.unshift({ r: e.r, live: !!e.live, c: e.c || 1, lines: [e] }); fresh++; if (!e.live) past = true; }
      });
      var cap = r.cap || 300, oldest = r.oldest || 0, dropped = 0;
      while (rows.length && (rows.length > cap || rows[rows.length - 1].r < oldest)) { rows.pop(); dropped++; }
      last = r.last || 0;
      if (!fresh && !grew && !dropped && !r.reset) { if (was !== on) draw(null); return; }
      // (a row from before the app started: built again, so the line that marks them stays in its place)
      draw(r.reset || past ? null : { fresh: fresh, grew: grew ? top : null, added: grew });
    }).catch(function () { busy = false; });
  };
  // the texts changed (another language): everything is built again
  L.redraw = function () {
    setLoc();
    var f = document.getElementById("lbFind");
    if (f && H) { f.placeholder = H.t("logbook.find"); f.setAttribute("aria-label", H.t("tip.logbook.find")); }
    // whose clock the rows use
    var tools = f && f.parentNode, z = tools && tools.querySelector(".lbtz");
    if (tools && H) {
      if (!z) { z = document.createElement("span"); z.className = "note lbtz"; tools.appendChild(z); }
      z.textContent = H.t("logbook.tz"); z.title = H.t("tip.jl.time.note");
    }
    draw(null);
  };

  function rowEl(row, open) {
    var li = document.createElement("li"), ev = String(row.lines[0].d && row.lines[0].d.event || "");
    var inner = '<time></time>' + L.svg(ev) + '<span><em></em></span><b class="lbn" hidden></b><span class="lbtx"></span>';
    if (open) {
      li.className = "lbrow";
      li.innerHTML = '<button type="button" class="lbline" aria-expanded="false">' + inner + "</button>";
      li.firstChild.onclick = function () { toggle(li); };
    } else {
      li.innerHTML = inner;
    }
    li._row = row;
    paint(li);
    return li;
  }
  // the row's newest line, how many lines it has, and its tip (again when it grows)
  function paint(li) {
    var row = li._row, d = row.lines[0].d || {}, n = li.querySelector(".lbn"), b = li.querySelector(".lbline");
    clock(li.querySelector("time"), d.timestamp);
    li.querySelector("em").textContent = String(d.event || "");
    li.querySelector(".lbtx").textContent = L.line(d);
    n.hidden = row.c < 2; n.textContent = "×" + num(row.c);
    if (b && H) b.title = row.c > 1 ? H.t("tip.logbook.run", { n: num(row.c) }) : H.t("tip.logbook.row");
  }
  // a click: everything the game wrote in the line; for a run, its lines (each opens the same way)
  function toggle(li) {
    var b = li.firstChild, det = li.querySelector(".lbrun, .lbdet");
    if (det) { det.remove(); b.setAttribute("aria-expanded", "false"); li.classList.remove("open"); return; }
    var row = li._row;
    li.appendChild(row.c > 1 ? subList(row) : fields(row.lines[0].d || {}));
    b.setAttribute("aria-expanded", "true"); li.classList.add("open");
  }
  function fields(d) {
    var det = document.createElement("dl"); det.className = "lbdet";
    Object.keys(d).forEach(function (k) {
      if (k === "event") return;
      var dt = document.createElement("dt"), dd = document.createElement("dd"), v = d[k];
      dt.textContent = k;
      dd.textContent = v !== null && typeof v === "object" ? JSON.stringify(v, null, 1) : String(v);
      if (v !== null && typeof v === "object") dd.className = "obj";
      det.appendChild(dt); det.appendChild(dd);
    });
    return det;
  }
  // built only when the run is opened (never for every row in draw)
  function subList(row) {
    var box = document.createElement("div"); box.className = "lbrun";
    box.innerHTML = '<p class="lbpart"></p><ul class="log"></ul>';
    var ul = box.lastChild;
    row.lines.forEach(function (e) { ul.appendChild(subEl(e)); });
    part(box, row);
    return box;
  }
  // "The latest 50 of 121 lines are kept." (only when some are only counted)
  function part(box, row) {
    var p = box.querySelector(".lbpart");
    p.hidden = row.c <= row.lines.length;
    if (H) p.textContent = H.t("logbook.run.part", { k: num(row.lines.length), n: num(row.c) });
  }
  function subEl(e) {
    var d = e.d || {}, li = document.createElement("li");
    li.className = "lbsr";
    li.innerHTML = '<button type="button" class="lbline" aria-expanded="false"><time></time><span class="lbtx"></span></button>';
    clock(li.querySelector("time"), d.timestamp);
    li.querySelector(".lbtx").textContent = L.line(d) || String(d.event || "");
    var b = li.firstChild;
    if (H) b.title = H.t("tip.logbook.row");
    b.onclick = function () {
      var x = li.querySelector(".lbdet");
      if (x) { x.remove(); b.setAttribute("aria-expanded", "false"); li.classList.remove("open"); }
      else { li.appendChild(fields(d)); b.setAttribute("aria-expanded", "true"); li.classList.add("open"); }
    };
    return li;
  }
  // the top row got `added` new lines: its line and count again; when it is open, the new lines go on top of its list
  function grow(li, added) {
    var row = li._row;
    paint(li);
    var box = li.querySelector(".lbrun");
    if (!box) {
      var det = li.querySelector(".lbdet");
      if (det) { det.remove(); li.appendChild(subList(row)); }   // (one line, open, became a run)
      return;
    }
    var ul = box.lastChild, at = ul.firstChild;
    row.lines.slice(0, Math.min(added, row.lines.length)).forEach(function (e) { ul.insertBefore(subEl(e), at); });
    while (ul.children.length > row.lines.length) ul.lastChild.remove();
    part(box, row);
  }
  function empty(u, key) {
    var e = document.createElement("li"); e.className = "lbempty";
    e.innerHTML = '<span class="empty"></span>'; e.firstChild.textContent = H ? H.t(key) : "";
    u.appendChild(e);
  }
  // the line above the rows that were already in the Journal when the app started
  function pastEl() {
    var li = document.createElement("li"); li.className = "lbpast";
    li.textContent = H ? H.t("logbook.before") : "";
    return li;
  }
  // ch: what changed at the top ({ fresh: new rows, grew: the top row that got lines, added: how many }); null: build it all again
  function draw(ch) {
    var home = document.getElementById("log"), page = document.getElementById("lbList");
    if (home) {
      var shown = []; for (var k = home.firstChild; k; k = k.nextSibling) if (k._row) shown.push(k._row);   // rows already on screen do not slide in again (every new line made all five blink)
      home.innerHTML = "";
      if (!rows.length) empty(home, on ? "journal.empty" : "logbook.paused");
      var sub = home.parentNode && home.parentNode.querySelector(".lbsub"); if (sub && H) sub.textContent = H.t(on ? "logbook.sub" : "logbook.paused");
      rows.slice(0, HOME).forEach(function (row) { var li = rowEl(row, false); if (shown.indexOf(row) >= 0) li.style.animation = "none"; home.appendChild(li); });
    }
    if (page) {
      var keepDom = ch && page.querySelector("li.lbrow");
      if (!keepDom) {
        page.innerHTML = "";
        rows.forEach(function (row, i) {
          if (!row.live && (i === 0 || rows[i - 1].live)) page.appendChild(pastEl());
          page.appendChild(rowEl(row, true));
        });
      } else {
        if (ch.grew) { var first = page.querySelector("li.lbrow"); if (first && first._row === ch.grew) grow(first, ch.added); }
        var at = page.firstChild;
        rows.slice(0, ch.fresh).forEach(function (row) { page.insertBefore(rowEl(row, true), at); });
        var all = page.querySelectorAll("li.lbrow");
        for (var i = rows.length; i < all.length; i++) all[i].remove();
        var pl = page.querySelector(".lbpast");
        if (pl && !(pl.nextElementSibling && pl.nextElementSibling.classList.contains("lbrow"))) pl.remove();
      }
      var old = page.querySelector(".lbempty"); if (old) old.remove();
      if (!rows.length) empty(page, on ? "journal.empty" : "logbook.paused");
      filter();
    }
    var c = document.getElementById("lbCount");
    if (c && H) c.textContent = H.t("logbook.kept", { n: num(rows.reduce(function (t, row) { return t + row.c; }, 0)) }) + (on ? "" : " " + H.t("logbook.paused"));
    var swb = document.getElementById("lbOn"); if (swb) swb.setAttribute("aria-checked", on ? "true" : "false");
  }
  // what a search looks through, made only when someone searches: the short lines first, then everything the game wrote
  function findText(row) {
    if (row._find == null) row._find = row.lines.map(function (e) { var d = e.d || {}; return d.event + " " + L.line(d); }).join("\n").toLowerCase();
    return row._find;
  }
  function allText(row) {
    if (row._all == null) row._all = JSON.stringify(row.lines.map(function (e) { return e.d || {}; })).toLowerCase();
    return row._all;
  }
  function filter() {
    var page = document.getElementById("lbList"); if (!page) return;
    var n = 0, list = page.querySelectorAll("li.lbrow");
    for (var i = 0; i < list.length; i++) {
      var li = list[i], row = li._row, hit = !q || findText(row).indexOf(q) >= 0 || allText(row).indexOf(q) >= 0;
      li.hidden = !hit; if (hit) n++;
    }
    // the "already in the Journal" line only while a row under it shows
    var pl = page.querySelector(".lbpast");
    if (pl) { var nx = pl.nextElementSibling; while (nx && nx.hidden) nx = nx.nextElementSibling; pl.hidden = !(nx && nx.classList.contains("lbrow")); }
    var none = page.querySelector(".lbnone");
    if (q && rows.length && !n) { if (!none) { empty(page, "logbook.none"); page.lastChild.classList.add("lbnone"); } }
    else if (none) none.remove();
  }
})();
