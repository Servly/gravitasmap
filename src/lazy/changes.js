// ------------------------------------------------------------ v0.99.3 What's new: every release's notes (about 90 KB),
// loaded only when the What's new tab opens (21-updates-window.js). tools/changelog.py makes CHANGELOG.md from it.
// Add a new release at the top of the newest quarter.
export const CHANGES = [
  { q: "2027 Q1", rel: [
    { v: "v0.99.55", k: "minor", d: "1 Jan 2027", t: [
      "New: Mining on the map. Open a body or a ring and \"What May Be Here\" says which materials it may hold, how likely that is, and what the stations of this system pay for them. The Mining button in the filter bar does it the other way round: choose a material and the bodies and rings that may hold it light up. It is always \"likely\" or \"may be\": only a look on the spot is sure.",
      "Fixed: the map trembled. Orbit lines, the grid, rings, belts, stars and planet edges now stay calm in the orrery and in the System map, on Low, Medium, High and Ultra.",
      "Fixed: the sharpness jumped up and down on slower computers, and on 75 Hz screens it went down and stayed down.",
      "Changed: the map opens faster and with less work for the graphics card and the processor.",
      "Fixed: in the System map the planets and their lines now move together.",
      "Fixed: at some window widths the filter bar and the Overview / True Scale switch pushed each other to and fro once a second, which also cost a lot of processor time.",
      "Changed: the download now offers app 0.9.89: a Mining page, Second Screen (a second Windows computer or tablet shows your gaming PC's GRAVITAS), and one Detailed Logbook page with one search box for everything. The full list is in the app's What's new and in app/CHANGELOG.md on GitHub.",
    ] },
  ] },
  { q: "2026 Q4", rel: [
    { v: "v0.99.54", k: "minor", d: "9 Dec 2026", t: [
      "Changed: the download now offers app 0.9.81: a new home screen, a Logbook, Visits and BGS Watch pages, and a lighter app in the background. The full list is in the app's What's new and in app/CHANGELOG.md on GitHub.",
      "Changed: this site now offers only the newest installer. Older installers stay on GitHub.",
      "Changed: the credit line now reads: Developed by CMDR Hongark and CMDR Cyanidex, with Claude, an AI by Anthropic, helping with the coding.",
    ] },
    { v: "v0.99.53", k: "minor", d: "8 Dec 2026", t: [
      "Changed: the download now offers app 0.9.80. Fixed in LOCAL INSTANCE: a player you invited to your wing showed as In wing before accepting. The game puts an invited player into the wing's network session at once, so the app now waits for the line that says the player really joined. The same for an invite you get. Checked on 462 netLogs from August to December.",
    ] },
    { v: "v0.99.52", k: "minor", d: "7 Dec 2026", t: [
      "Changed: the download now offers app 0.9.79. In LOCAL INSTANCE the ms of each player is coloured after a Ctrl+L: green good, yellow noticeable, red 500 ms or more or packet loss above 2 %, grey when the link has just started and is not settled (press Ctrl+L again a little later). Loss above 1 % is shown next to the ms. The colours are kind on purpose and are not meant to keep anyone from playing together. Red uses Frontier's own limits from its support page Network Options & Configuration, the other limits come from about 110 real Ctrl+L readings.",
    ] },
    { v: "v0.99.51", k: "minor", d: "7 Dec 2026", t: [
      "Changed: the download now offers app 0.9.78. LOCAL INSTANCE (the window that was LOOKOUT in 0.9.76) is back, off by default: who is in your instance, with the ping the game measured (Ctrl+L in the game refreshes it). It shows no country and reads no network address. Names are matched by time and shown only when the match is certain. Also fixed in the app: the Logs folder is found again when the app starts before the game, a long system name in BGS Watch, the Profiles pop-up, and a stray dot on the app icon.",
    ] },
    { v: "v0.99.50", k: "minor", d: "7 Dec 2026", t: [
      "Fixed: surface pressure showed about 0 atm on every body (for example 0.000005 instead of 0.51). The data is in atmospheres, the site read it as pascals. The body panel, its comparison bar and the atmosphere chart now show the same value as the game. The look of atmospheres was not affected.",
      "Changed: the blue pin on tidally locked bodies (the point that faces what the body orbits) is shorter and smaller, explains itself when you point at it, and can be turned off in the View panel (\"Facing pin\"). On most bodies this side is an estimate, the data does not say it.",
    ] },
    { v: "v0.99.49", k: "minor", d: "7 Dec 2026", t: [
      "New: in the View panel, \"Grid to orbit plane (True scale)\". The gravity well grid is a flat reference plane and does not follow any orbit, so in a system with steeply tilted orbits (for example two stars whose orbit is tilted by 50 degrees) the orbits looked far off the grid. With the box ticked, the grid in the True scale view is turned to the main orbital plane of the system, found from the sum of all orbital motion weighted by mass. Bodies and orbits do not move. It is off by default and changes nothing in the Overview view.",
    ] },
    { v: "v0.99.48", k: "minor", d: "7 Dec 2026", t: [
      "Fixed: the text about tidally locked bodies in ABOUT GRAVITAS (section 4) said such a body turns once per orbit. The game's flag is looser. In a sample of about 1,700 scanned planets it was set when the spin was close to the orbit, and for the two bodies of a pair that circle a common centre also when the body spins much more slowly. A body that spins backwards never had it. The text now says so, and that the map, which keeps the face fixed, is only an estimate on those bodies. The map itself did not change.",
    ] },
    { v: "v0.99.47", k: "minor", d: "6 Dec 2026", t: [
      "Changed: the download now offers app 0.9.77. LOOKOUT, which came with 0.9.76, is taken out of the app for now, and the 0.9.76 installer is no longer offered. Settings you saved for it are kept in case it comes back. Nothing else changed in the app.",
    ] },
    { v: "v0.99.46", k: "minor", d: "6 Dec 2026", t: [
      "New: the download now offers app 0.9.76 with LOOKOUT, a small window over the game that shows who is in your instance and, in a lobby or an operation, your wing. It only reads the files the game writes itself (netLog, Journal and the Ctrl+L bookmark files). It writes nothing into the game, reads no game memory and sends nothing over the network. The country comes from a table inside the app and the address is not kept. The full description is in docs/lookout.md in the GitHub copy.",
    ] },
    { v: "v0.99.45", k: "minor", d: "4 Dec 2026", t: [
      "Changed: the credit now reads: Developed by CMDR Hongark, CMDR Cyanidex and Claude, an AI by Anthropic. The two commanders link to their Inara pages.",
    ] },
    { v: "v0.99.44", k: "minor", d: "3 Dec 2026", t: [
      "New: day and night is now right for five tidally locked bodies: Hyades Sector ZU-Y d68 4 b, Col 285 Sector XK-O d6-90 2 a, Sosong B 1 a, Col 285 Sector FQ-L b9-3 4 c and 4 d. Which meridian faces the body they orbit is not in the game's data, so it was measured in the game: from a cockpit picture of 4 b (the ship's place and the camera were fitted from the distances and screen places of the three construction sites, the sun's direction from the lit part of the disc) and from the star's height at the spots on the others. On 4 b the Devil's Tower is dark and Drakhyr Point and Camp Bucky are lit, as in the game. Their cards now say Day or Night right now and give sunrise and sunset, and the blue pin on the 3D map stands on the true face. Every other tidally locked body still says unknown, because no formula for this meridian was found. More bodies will be added as they are measured."
    ] },
    { v: "v0.99.43", k: "minor", d: "3 Dec 2026", t: [
      "Fix: on some tidally locked bodies the construction sites, ports and settlements stood on the 3D globe as a mirror image of the game. A user compared the three sites on Hyades Sector ZU-Y d68 4 b with the game: the game shows them in one order, the map in the opposite order. Since 0.99.41 the 3D globe of a locked body whose pole is turned over (see How it works, section 4) turned only the latitude of every spot, which is a mirror, not a turn. The longitude is now turned too. Checked by computer on every body with three or more known sites in Colonia (10 bodies, all right now, 4 of them were mirrored) and on 4 b. Bodies that spin freely were always right.",
      "New: a tidally locked body now says so. Its label shows \"tidally locked\" when you select it, and on the 3D map a short blue pin stands on the spot that faces the body it orbits. When time runs fast, the pin stays on the same side of the parent while the parent moves around, so you can see that the same face always looks at it."
    ] },
    { v: "v0.99.42", k: "minor", d: "3 Dec 2026", t: [
      "Fix: the GRAVITAS APP window said that Kaspersky Premium found no threat in the installer. That was true on 28 Nov, but since 29 Nov Kaspersky flags the same file with a generic detection (UDS:Trojan-PSW.Win32.Fusory.h). The window now says both, as they are, next to the VirusTotal numbers. The file did not change, and the source code is public on GitHub."
    ] },
    { v: "v0.99.41", k: "minor", d: "3 Dec 2026", t: [
      "Fix: tidally locked bodies no longer say \"Always day\" when it is dark. A user reported the Devil's Tower construction site on Hyades Sector ZU-Y d68 4 b, which is dark in the game. The pole of a locked body was turned the wrong way for many bodies. A new rule, found by measuring the star's height from the surface on five bodies in the game, now gives the right pole and the right polar day or night.",
      "Changed: for a tidally locked body the Sky tab now shows only what the data can tell: polar day or night, the star's highest and lowest height, the share of the day that is lit and the day length. Whether it is day at one spot right now, and sunrise times there, say unknown, because the meridian that faces the parent is not in the data. The sunrise and sunset events of those bodies are gone from the event list for the same reason.",
      "New: on the 3D map a tidally locked body now has its pole up and keeps one meridian toward what it orbits, so its lit and dark sides match the card. Add ?dn3d=0 to the address to turn this off.",
      "New: How it works has a new part, Day and night on a tidally locked body, with the pole rule and the formula for the star's height. Accuracy lists the in-game checks."
    ] },
    { v: "v0.99.40", k: "minor", d: "28 Nov 2026", t: [
      "Tip: to clear your target in the system you are in, target the Nav Beacon and let it go.",
      "Fix: only the Nav Beacon and the Compromised Navigation Beacon clear the target now. Resource Extraction Sites and wreckage are targets like any other place again."
    ] },
    { v: "v0.99.39", k: "minor", d: "28 Nov 2026", t: [
      "New: the game does not say when you let go of a target in the system you are in, so the map cannot know. To clear the Target tag and the route arrows, target a Nav Beacon (or a Compromised Navigation Beacon) and let it go: the map now reads that as no target. Targeting any other place works as before."
    ] },
    { v: "v0.99.38", k: "minor", d: "28 Nov 2026", t: [
      "Fix: the orange Target tag I added to the 3D map stayed hanging in the middle of the System map after you switched from the 3D map. It now shows only on the 3D map, and only while the arrows show.",
      "Fix: there could be two Target tags on the 3D map (the map's own and mine). Mine now shows only when the map's own tag is not on screen.",
      "Fix: my Target tag trailed the camera by a frame and shook while you moved. It now uses the camera of the current frame."
    ] },
    { v: "v0.99.37", k: "minor", d: "28 Nov 2026", t: [
      "Fix: the route arrows did not show at all when the map was opened while your ship was already in supercruise, for example when the GRAVITAS app's map window starts or the page is reloaded. In supercruise the game says nothing about where you are, and the page had forgotten where you started. It now keeps the last place your ship was at in this system from the journal lines (a drop at a body, a landing approach, a login), also the ones it reads when the page opens, and starts the arrows there."
    ] },
    { v: "v0.99.36", k: "minor", d: "28 Nov 2026", t: [
      "Fix: on the 3D map the route arrows could jump or slide to a new place while you moved the mouse. The arrow ends were being eased toward their place, and when the 3D map moves its own origin as you turn and zoom, that easing showed as a sudden shift. The ends now follow the bodies exactly, every frame.",
      "New: on the 3D map the target now has the same orange Target tag at the end of the arrows as on the System map, with its name."
    ] },
    { v: "v0.99.35", k: "minor", d: "28 Nov 2026", t: [
      "Fix: in the GRAVITAS app's map window, route mode messages such as ROUTE RECALCULATED and ROUTE CLEARED never went away, and the System map could open with an empty gap on the right as if a panel were half open. The page's calm mode (which stops the endless little animations) also stopped the one-shot ones: a panel opening or closing, the route bars sliding in and out, the route messages fading. Now it stops only the endless ones, so those one-shot animations finish as they should and the app's savings stay.",
      "Fix: the Next jump strip no longer sits on top of the route messages (it waits for them to fade) and goes away together with route mode."
    ] },
    { v: "v0.99.34", k: "minor", d: "28 Nov 2026", t: [
      "Removed: the Journey preview (the ship, the camera show and the Watch the journey button) is gone for good. The route arrows stay.",
      "Changed: the Next jump strip that shows while a jump route is plotted now sits at the top middle of the System map's picture, right under the filter buttons."
    ] },
    { v: "v0.99.33", k: "minor", d: "28 Nov 2026", t: [
      "Paused: the Journey preview is switched off for everyone. In the last two versions the ship did not always sit on the arrows and the camera could make the 3D map slow. It comes back only after it is rebuilt and tested on a real graphics card.",
      "Fix: the route arrows are no longer drawn while the 3D map is still preparing itself (its shaders), so opening the 3D map is as before, and the arrows cost less work per frame."
    ] },
    { v: "v0.99.32", k: "minor", d: "28 Nov 2026", t: [
      "Fix: the Journey preview could make the picture jump back and forth between two camera angles, like a strobe. The start and the target of the arrows flickered between a station's own place and its body as the game's file updated, which turned the ship and the camera with them. The ends are now steady (the station's place is kept for a few seconds and the ends move gently), the way of the show is frozen when it starts, and nothing else can move the camera during the show.",
      "Changed: the Journey preview is calmer and clearer. The side panels fade out during the show, a small bar at the top says where you are going and how far along the show is, the head looks around slower and less, the ship becomes see-through while you sit in it, and the camera starts farther from the ship. If your system asks for reduced motion, the arrows stand still and the head does not turn."
    ] },
    { v: "v0.99.31", k: "major", d: "28 Nov 2026", t: [
      "New: Journey preview. When the route arrows show on the System map, a button \"Watch the journey\" appears at the top left of the map. It opens the 3D map with a small ship (a box with a canopy and a seat) at the start of the arrows. \"Start the journey\" runs a short show of about 10 seconds: two seconds from outside into the cockpit, the way along the arc seen from inside with a head that looks around, two seconds back outside at the target, and a line of text. It is a show, not your real position. Esc leaves at any time.",
      "Changed: the route arrows now appear as soon as you set a target in the system and the map knows where your ship is, for example when you are docked, not only in supercruise. They start at the station's own place and end at the target's own place. The arc is a fixed, simple curve that does not change when you zoom, and on the System map the arrows keep one size. The flight report, the times and the model are gone: the arrows are all that is shown.",
      "New: while a jump route is plotted, the top of the System map shows a flat \">>>\" and the name of the next system to jump to. The in-system target (the arc) and the jump route are separate: the game keeps the target in the system apart from the plotted route. The View menu switch is now called \"Route arrows\"."
    ] },
    { v: "v0.99.30", k: "major", d: "28 Nov 2026", t: [
      "Changed: the SC flight now shows only the route, not a ship. No file tells where the ship is, so the cube and the square are gone. While you are in supercruise with a target set, the map draws ONE ARC from where you started to the target, lined with neon green \">\" chevrons that get brighter toward the target and drift slowly toward it (a light, calm flow; on Low quality they stand still). In 3D the arc bulges away from the star and bends further around any body in the way; the chevrons keep their size as you zoom and turn to face the camera. On the System map the arc goes through the empty space, clear of the planets and their names. The arc ends at the target station's own place when it has one.",
      "New in the View menu: \"SC flight route\" switches the route on or off (on by default, remembered).",
      "The small SC flight report is simpler: start, target, distance, elapsed time, the estimated total (with a range) and, after the flight, the real supercruise time next to the estimate. The SCO selector and the Estimated now line are gone."
    ] },
    { v: "v0.99.29", k: "major", d: "28 Nov 2026", t: [
      "New (experimental): SC flight. While your ship is in supercruise and Sync is on, the map shows an ESTIMATED ship: a cube on the 3D map and a square on the System map. It moves along a route from where you started to the target you set in the game. The route follows the system's roads: the ring around the primary star, a gate for each planet, and the moons hanging on their planet. A small report in the lower left shows the start, the target, the distance, the elapsed time and the estimated total time (with a range), and an estimate for a short SCO burst of 3, 4 or 5 seconds. The game does not tell whether SCO is on, so you can mark it in the report.",
      "When the game gives a real position (the latitude and longitude it shows near a body), the estimate snaps to it and the route bends through that body. When the flight ends, the report keeps the real SC time (from entering to leaving supercruise) next to the estimate, so you can see how close it was. \"Copy\" copies the last flights as text. Everything modelled is called an estimate: speed, acceleration and distance covered are not read from the game. The last 30 flights are kept only in your browser (\"Clear\" forgets them)."
    ] },
    { v: "v0.99.28", k: "minor", d: "27 Nov 2026", t: [
      "Fix: in the GRAVITAS app's System map panel over the game, the planets and stars vanished (only rings and labels stayed) whenever the quality was not Low. The map's \"live\" mode, which draws the bodies from the 3D view under the map, was switched on in that panel, where the 3D view is hidden. It stays off there now."
    ] },
    { v: "v0.99.27", k: "minor", d: "27 Nov 2026", t: [
      "Fix: in the GRAVITAS app's System map panel over the game, planets and stars no longer turn empty after a while. That panel now draws every body as a shaded disc instead of a picture, which also saves graphics work. The map in the normal window and on the site is unchanged."
    ] },
    { v: "v0.99.26", k: "minor", d: "27 Nov 2026", t: [
      "Fix: a planet or star picture that the graphics card lost (it showed as an empty, ghost-like body on the System map, seen in the GRAVITAS app's panel over the game) is now noticed and the map keeps its normal shaded disc instead."
    ] },
    { v: "v0.99.25", k: "minor", d: "27 Nov 2026", t: [
      "Fix: the GRAVITAS app's own windows no longer show the note \"Last time GRAVITAS stopped unexpectedly\" and no longer drop to Low quality after the app was closed or updated. The app closes its windows from outside without a goodbye, which looked like a crash to the page. A browser still gets the note when it really stops unexpectedly."
    ] },
    { v: "v0.99.24", k: "minor", d: "26 Nov 2026", t: [
      "Much lighter on the graphics card inside the GRAVITAS app's map window: the page's two endless little animations (the logo's orbiting dot and the breathing Sync dot) kept the browser's graphics process busy all the time, about one full processor core on our test PC even while the map drew only three pictures a second. They now stand still in the app's map window, and in any browser while the page is not the one in front. Nothing else on the page changes. The map window of the GRAVITAS app now also slows down whenever it is not the window in front, even with a fast clock or while a system is still loading (before, those kept it drawing 15 to 60 pictures a second next to the game)."
    ] },
    { v: "v0.99.23", k: "minor", d: "25 Nov 2026", t: [
      "Fix: with Sync remembered from an earlier visit, pressing the switch could do nothing at all when the browser's own folder-permission bubble did not show. The switch now never waits for that bubble: a folder the browser still allows starts Sync at once, otherwise the Sync window opens, with a Use the folder I chose before button that asks for the permission from a fresh click."
    ] },
    { v: "v0.99.22", k: "minor", d: "25 Nov 2026", t: [
      "Sync with the game never fails silently any more: when the browser refuses the Journal folder or something goes wrong while Sync starts, the page now says what happened (a message under the folder button, or a notice) instead of doing nothing."
    ] },
    { v: "v0.99.21", k: "minor", d: "25 Nov 2026", t: [
      "When Sync is on but the map shows a different system than your ship's (a visit opened from the GRAVITAS app, a search, a link), the Sync card now turns grey and says VIEWING, with the line \"Viewing X · ship in Y\" and a To my ship button. It goes back to LIVE by itself as soon as you look at your ship's system again.",
      "Fix: since v0.99.20 a page whose address already had ?system= (every reload or restored tab has one) could stop Sync from taking the map along with your ship, and showed a Go button instead. Sync follows your ship again as before. Only a system opened on purpose from the GRAVITAS app's Visits page stays on screen."
    ] },
    { v: "v0.99.20", k: "minor", d: "25 Nov 2026", t: [
      "A system you open on purpose now stays on screen while Sync is on: from a shared link, or with Show on the map in the GRAVITAS app's Visits page. Sync still shows where your ship is and offers a Go button, but it no longer takes the map back there by itself. It follows your ship again when you press Go."
    ] },
    { v: "v0.99.19", k: "minor", d: "24 Nov 2026", t: [
      "The \"Get the Windows app\" card on the main screen now stays where it is (it no longer hides after you use it, and nothing is remembered in your browser). The App button of the Sync card is gone, because the card replaces it.",
    ] },
    { v: "v0.99.18", k: "minor", d: "24 Nov 2026", t: [
      "A small \"Get the Windows app\" card on the main screen, between GRAVITAS MODES and Sync. It opens the app page (the installer, its checksum and scan result). It does not show inside the GRAVITAS app, on a paired phone or on small screens, and you can hide it: your browser then remembers that for 90 days, on this device only.",
    ] },
    { v: "v0.99.17", k: "minor", d: "24 Nov 2026", t: [
      "The App window explains a scanner flag: the installer is not signed yet, automatic engines are often cautious with new unsigned files, and signing comes with the Microsoft Store version.",
    ] },
    { v: "v0.99.16", k: "minor", d: "24 Nov 2026", t: [
      "The App window keeps the VirusTotal result of the installer current: our server asks VirusTotal about the installer's file hash at most every 6 hours and the window shows the latest number, the engine names and the date it was checked. If that is not available it shows the result written when the version was released.",
    ] },
    { v: "v0.99.15", k: "minor", d: "24 Nov 2026", t: [
      "The App window shows the public VirusTotal result for the installer as it is: how many engines flagged the file, their names, and a link to the full report. A new version carries no scan line until it has been scanned.",
    ] },
    { v: "v0.99.14", k: "minor", d: "24 Nov 2026", t: [
      "The App window is redesigned: the app icon, what the app does, a Microsoft Store card (coming soon), the installer with its version and size, the SHA-256 with a Copy button to check the download, and three calm steps for the Windows SmartScreen notice. Inside the GRAVITAS app the same window helps you share the link with a friend. When the installer was scanned with Kaspersky Premium, the window says so for that exact file (it disappears for a version that was not scanned), with a link to its VirusTotal report once the file is uploaded there.",
    ] },
    { v: "v0.99.12", k: "minor", d: "24 Nov 2026", t: [
      "The Plugin button in the Sync card is now App. It opens a short page about the GRAVITAS app for Windows with a link to the latest installer (its version and SHA-256 are read from the same signed file the app uses). The Microsoft Store entry says Coming soon until it is listed. The old EDMC plugin is retired.",
    ] },
    { v: "v0.99.11", k: "minor", d: "24 Nov 2026", t: [
      "Link this browser with the GRAVITAS app: in Devices, Link with the GRAVITAS app takes the short code the app shows (valid two minutes, single use) and this page then shows and manages the same list of phones and tablets as the app. Wrong codes are limited to five tries per address every ten minutes.",
    ] },
    { v: "v0.99.10", k: "minor", d: "24 Nov 2026", t: [
      "Phones and tablets, in one list everywhere: the Devices window now shows who follows and whether each device is awake, lets you remove a device or stop sharing, and keeps the list in step with the GRAVITAS app and its map window (a change in one place shows in the others within seconds). Remove only drops a device: Stop sharing is what locks the pairing.",
      "A pairing can be opened in this browser from the GRAVITAS app (Open in browser).",
    ] },
    { v: "v0.99.9", k: "minor", d: "25 Nov 2026", t: [
      "Safer phone and tablet pairing: the pairing code works once (it can be repeated from the same address for 90 seconds), lookups are limited, and only the computer that created the pairing can host it. A pairing saved before this update has to be started again from Devices.",
      "The team board and the data a paired computer sends are cleaned before they are shown. Problem reports are checked more strictly. Systems are kept longer in the cache and a system that Spansh does not know yet is looked for less often, so the map stays quick when many people use it.",
    ] },
    { v: "v0.99.8", k: "minor", d: "24 Nov 2026", t: [
      "For the GRAVITAS app: its Visits list can open a system in the map window, and Sync does not take you back to your ship while you look at it. The page itself now asks Cloudflare not to add its own analytics script to it (Cache-Control: no-transform): the site never had analytics of its own.",
    ] },
    { v: "v0.99.7", k: "minor", d: "24 Nov 2026", t: [
      "For the GRAVITAS app: its map window (?app=window) is handed your Journal by the app itself, so Sync with the game starts by itself there and never asks for the Journal folder. The window can also open straight on Collisions, Sonification or Lenses. In a browser nothing changes: you still choose your Journal folder once.",
    ] },
    { v: "v0.99.6", k: "minor", d: "20 Nov 2026", t: [
      "When Spansh, where all the data comes from, does not answer, the map now says so calmly, in amber, instead of showing an error: \"Spansh, where the data comes from, is not answering right now. It may be updating.\" Before, Cloudflare replaced our message with a plain \"error code: 502\" page, so the real reason never reached you.",
      "Sol always opens: the site keeps a saved copy of Sol, with its date, and sends it only when Spansh does not answer, with a line that says so. Other systems still need Spansh.",
    ] },
    { v: "v0.99.5", k: "minor", d: "17 Nov 2026", t: [
      "For the GRAVITAS app: ?app=smap shows only the System map, see-through, so the app can show it as a window over the game. The app tells it which system to show and moves or zooms it. Nothing changes on the site itself"] },
    { v: "v0.99.4", k: "minor", d: "13 Nov 2026", t: [
      "Fixed: after v0.99.3 the page could stay empty in Chrome. Its early loading of three.js was sent by Cloudflare as a header, so Chrome loaded three.js before it knew where \"three\" is. That early loading is taken out and three.js loads as before. The smaller system data and the early system request stay"] },
    { v: "v0.99.3", k: "minor", d: "13 Nov 2026", t: [
      "Systems load much faster: a system now comes without its stations' market, outfitting and shipyard lists (Sol: 93 KB instead of 1851 KB). The Station window asks for them the first time you open a station, and shows Loading… for that moment",
      "The first system and three.js are asked for as soon as the page opens, at the same time as the app itself, not one after the other",
      "What's new loads only when you open it: the app's own file is 80 KB smaller",
      "A new check for Sync with the game: open gravitasmap.com/?selftest=sync. It puts Sync's states on screen without the game (You are here, In supercruise, every state of the Sync panel, auto-jump) and checks that no title is squeezed or cut and that auto-jump never takes back a system you opened"] },
    { v: "v0.99.2", k: "minor", d: "13 Nov 2026", t: [
      "A loading screen: the GRAVITAS logo in the middle and what is loading under it, until the first system is drawn. It is part of the page itself, so it shows at once, and it never stays: it goes as the system is drawn or cannot be loaded, and after 12 seconds in any case",
      "While a system loaded, the 3D view's buttons (Find me, Follow, zoom, Reset view, names) sat for a moment at the top left, over the System panel. They now show only once they are in their place"] },
    { v: "v0.99.1", k: "minor", d: "13 Nov 2026", t: [
      "Collisions: Watch stays on the moment with Sync on. Auto-jump took the map back to your ship's system after 3 seconds. The same for Back in Journey",
      "A long system name next to You are here was squeezed to one word per line. The name now keeps the top line, You are here and the buttons go under it",
      "Sync: a long state (GAME CLOSED, RECONNECTING) no longer cuts the title to SYNC WITH THE G…. The state goes under the title instead"] },
    { v: "v0.99.0", k: "minor", d: "12 Nov 2026", t: [
      "Moons are in the right place now. A moon of a planet (or a moon of a moon) had its orbit tilted the wrong way. Checked against the Spansh scan distances in Swoiwns TR-T b8-1: every moon of planets 6, 9 and 10 now matches to a few km (before: up to 51,000 km off). This changes eclipse and collision times for such moons",
      "Bodies that orbit a barycentre are not changed. The Eoch Flyuae YK-K c10-56 three-body event stays the same",
      "Body panel: a new Model check row. It shows where GRAVITAS puts the body at the time of its Spansh scan, and how far that is from the scan's distance to arrival",
      "Sonification: the part counter no longer shows \"part 2 of 1\" at the end",
    ] },
    { v: "v0.98.1", k: "minor", d: "31 Oct 2026", t: [
      "Sonification has three parts now: Listen, Studio and Patterns. Patterns is the old Rhythm lens (the patterns two orbits draw, the resonances, the melody card). Lenses keeps Landscape and Time",
      "Studio: every change plays at once, while the music goes on. Nothing starts again: not the instrument, the tempo, the pitch or the effects",
      "Studio: a mixer of channel strips. Each body has its instrument, its place left or right, a volume fader, mute, solo and a light that flashes with its notes. The drone, the drum and the ring shimmer have their own strips, and a master strip shows the level",
      "Studio: twelve instruments in three groups: marimba, vibraphone, glass bars, celesta, kalimba, handpan, electric piano, harp, nylon guitar, bell, singing bowl and a soft pad",
      "Each body gets its instrument from its kind: gas giants by their class, rocky, icy, metal-rich, water and Earth-like worlds. Bodies of one kind take turns among close instruments, so a family sounds more varied",
      "Studio: presets (Space, Close, Cathedral, Dreamy, Lo-fi), reverb with the size of the room, echo with repeats and a time set by the fastest orbit, chorus, warmth and width. Tempo from ×0.5 to ×2 and transpose",
      "The mark next to Play says Real rhythm (the system's own timing and true ratios) or Edited (tempo changed, or the notes on a scale)",
    ] },
    { v: "v0.98", k: "major", d: "31 Oct 2026", t: [
      "New in GRAVITAS MODES: System Sonification. The orbits of the system on screen, as music",
      "The bodies around one centre come in one by one, from the fastest. Then the inner ones play alone, the outer ones alone, and all together. A system with many families plays them part by part: the planets first, then the moons",
      "Each body plays when it crosses the line below its centre, marked with a small circle that ripples. Its orbit lights up with the note. The view glides out as bodies join and back in when only the inner ones play",
      "Fast bodies play short, bright notes, an octave up. Slow bodies ring longer and darker, an octave down, and the slowest swell in like a held tone",
      "A soft drum when two neighbours line up with their centre. A shimmer on ringed bodies. A drone from the star, which rests while the inner bodies play alone",
      "Studio: each body's instrument, volume, mute and solo. Reverb, echo, warmth and width. Tempo and a musical scale, marked Edited because they change the system's own timing or ratios",
      "Save the part as a sound file (WAV), or as notes (MIDI) for FL Studio, Ableton or any music program. Made in your browser",
      "Lenses: the melody moved to Sonification. Rhythm keeps the patterns, the resonances and the melody card, with a button to hear the system",
    ] },
    { v: "v0.97", k: "major", d: "31 Oct 2026", t: [
      "New in GRAVITAS MODES: Lenses. Three new ways to look at a system, all from its own orbit data",
      "Rhythm: two bodies around the same centre, joined by a line again and again. Near a simple ratio the lines close into a pattern with petals. GRAVITAS picks the best pairs, and you can pick any other",
      "Seen from: the path one body draws across the sky of another, with a loop each time it seems to walk backwards",
      "Resonances: pairs and chains of bodies close to a simple ratio, such as 8 : 5 or 4 : 2 : 1",
      "Play the system: the melody of the system, part by part. Each body plays its note when it passes between its centre and the star. The rhythm is the real one, sped up. The pitch keeps the true ratios of the orbits, or moves by whole octaves when they spread too far, and each part says which",
      "The sounds are instrument models made in your browser: marimba, vibraphone, glass bars, harp and bell, chosen by the kind of body, over a drone that follows the star. No sound files",
      "Landscape: the pull of two bodies in a frame that turns with the smaller one, the five Lagrange points, and the Hill sphere with each moon in it. Pairs of stars show the room each one rules",
      "Time: years of motion in one picture, and a body with its moons moving through space. A moon that loops back is marked",
      "Melody card: a picture of the pattern and the resonances, to share. Copy link opens the same lens",
      "A lens that cannot work in a system stays grey and says why",
      "The Lenses load only when you open them. While the window is open the map behind it rests, and the sound stops when you close it or switch tabs",
    ] },
    { v: "v0.96.2", k: "minor", d: "29 Oct 2026", t: [
      "Collisions: each pair says how far it is from Sol, and from you (where you are in the game with Sync on, or the system on the screen). The card and its text say the distance from Sol too",
      "Collisions: new times show at once after they are worked out again. The browser used to keep the old list for up to a day",
    ] },
    { v: "v0.96.1", k: "minor", d: "29 Oct 2026", t: [
      "Rasmussen (and any system like it) did not open: Spansh gives its star the orbit of its planet and the star itself as its parent. A body is never its own parent now, and no chain of parents can loop",
      "A planet with the same name as its system keeps its name in the list (Rasmussen's Earth-like world was shown as a second Primary)",
      "Collisions: two rows of the list named a star and its own planet as a pair. They are left out",
      "Found by CMDR Hongark",
    ] },
    { v: "v0.96", k: "major", d: "29 Oct 2026", t: [
      "Collisions: Card. A picture for Discord with the two bodies drawn true to size at their deepest moment, the date and time, how long it lasts and how deep it goes. Copy image, Save image, Copy text, Copy link and Add to calendar",
      "The card's link opens the system at that moment and watches the pair in true size",
      "Add to calendar: an .ics file for your phone or computer, with a reminder an hour before",
      "Upcoming in groups: happening now, the next 24 hours, 7 days, 30 days and later, with the next pass on top",
      "How old the orbit data is: \"older data\" or \"old data, be there early\" on each pass. After many orbits a time can be off by an hour or more",
      "Close passes: two bodies that miss by only a few hundred km with the current data. Newer data may show them touching. Some pairs only meet in some years, when they line up at the right place on their orbits",
      "With Sync on, your own scans set where the bodies are on their orbits, on the map and in every collision time, at once. Kept only while the page is open",
      "Near you: from where you are in the game when Sync is on",
      "The Collisions button shows a dot when a pass starts within the hour",
    ] },
    { v: "v0.95.2", k: "minor", d: "29 Oct 2026", t: [
      "Collisions: Watch is shown only when the map can show the two bodies. In many pairs part of what the bodies orbit (their planet, or the centre of a pair of planets) is not on Spansh yet, so the map cannot place them. Those rows now say so, and what to scan, instead of opening an empty view",
      "Collisions: a pass that lasts days or weeks shows its end date and how long it lasts (some moons stay inside each other for weeks)",
      "Found by CMDR Hongark",
    ] },
    { v: "v0.95.1", k: "minor", d: "29 Oct 2026", t: [
      "Collisions: passes between bodies on eccentric orbits could be missed. Each window around a conjunction is now wide enough, checked against a step-by-step search of the same orbits",
      "Collisions: a pair that meets only once every few years is now followed far enough ahead (up to 15 years) to find its next pass",
    ] },
    { v: "v0.95", k: "major", d: "29 Oct 2026", t: [
      "GRAVITAS MODES: Collisions. Bodies whose orbits cross pass through each other in the game. The window lists such pairs across the galaxy, the habitable worlds among them, the pairs near the system you are looking at, and the next time each pair meets",
      "Every time is worked out by GRAVITAS from the latest Spansh data: first where the two bodies can line up (once every synodic period), then their true positions and true sizes decide when they touch, how deep they go and when they part. Years ahead, in a moment",
      "Watch opens the system at that moment, in true size",
      "Needs data: the pairs whose bodies Spansh cannot place on their orbits yet, and what to scan so they can be timed",
      "The list of pairs is from Canonn Research, who shared it openly. Thank you, Canonn and LCU",
      "GRAVITAS MODES is two by two, so Bodies is a little shorter",
    ] },
    { v: "v0.94.1", k: "minor", d: "29 Oct 2026", t: [
      "Search: a system added to Spansh today opens with its full name and Enter, even before it shows in the suggestions (they can be hours behind)",
      "Data updated: a wrong date in the future (one station in Sol said 2198) is no longer shown as the newest",
      "Found by CMDR Hongark",
    ] },
    { v: "v0.94", k: "major", d: "29 Oct 2026", t: [
      "Bookmarks: the star beside the search box keeps the system you are looking at. Your bookmarks and recent systems open from the search box, and × removes one",
      "A button beside the system's name copies it, exactly as the game writes it (for the galaxy map or a message)",
      "Time: 15 and 30 minutes a second, and any speed of your own (minutes a second, ◀ backwards or ▶ forwards)",
      "Keyboard, like a media player: Space plays and pauses, ← and → go slower or faster, held down they wind back or forward fast. On the system map, ← and → move the map only when you reach it with Tab",
      "Sync with GRAVITAS: the devices that follow you are listed (for example \"Android phone · Chrome\"), and × stops one. New link stops every device and makes a fresh link and code, so a link you shared no longer works",
      "Data updated now shows Spansh's newest date. Its search could show a date days behind the system's own data",
      "Spansh's data is kept on GRAVITAS's server for 15 minutes instead of an hour, so new scans show sooner",
      "A new system that Spansh's search does not know yet opens anyway: paste its Spansh link, or its number, into the search box. A link with ?id64= opens it too",
      "Asked by CMDR Hongark and the squadron",
    ] },
    { v: "v0.93.1", k: "minor", d: "26 Oct 2026", t: [
      "GRAVITAS for EDMC (in testing) draws with its own overlay: nothing else to install. Cards like the site's combat screen, with columns, bars and the game's orange, placed as a percent of the game window so they stay in place at any resolution",
      "Asked by CMDR Hongark",
    ] },
    { v: "v0.93", k: "major", d: "26 Oct 2026", t: [
      "GRAVITAS for EDMC, in testing: Combat Mode on top of the game, for CMDRs who play on one screen. A plugin for E:D Market Connector. It works out the fight on your computer, with the same Combat Mode code as this site, and sends nothing anywhere. Asked for by many CMDRs",
      "Sync card: the Plugin button tells what it is and what it needs. It takes the place of Show me, which is on the map already (Find me)",
      "Combat Mode's code is now in two parts: the fight itself (one file, the same on the site and in the plugin) and the screen. Nothing changes on the site: every combat test and CMDR Hongark's own journals give the same results as before",
    ] },
    { v: "v0.92.6", k: "minor", d: "25 Oct 2026", t: [
      "GRAVITAS MODES holds only the modes: Combat, Thargoid and On Foot. Combat glows red in a fight and amber when hostiles are near. A small blue dot means a team board is open",
      "Combat Mode's window has three parts: Overview, Past combats and Team board. Past combats and the team board open there, in a window, not over the whole screen",
      "Past combats: ✕ deletes a report from this browser, with Undo for a few seconds. The totals follow",
      "A combat report opens as a window too. The live fight stays full screen",
      "Team board: what it is and how to start one, step by step, in its own part of the window",
      "Asked by CMDR Hongark",
    ] },
    { v: "v0.92.5", k: "minor", d: "25 Oct 2026", t: [
      "GRAVITAS's source code is public on GitHub, under the MIT licence: github.com/Servly/gravitasmap",
      "How GRAVITAS reads your journal, step by step in the code, and how to check it yourself: linked from the Privacy tab and the Sync window",
      "Every release now also goes to GitHub with its version number and these notes",
    ] },
    { v: "v0.92.4", k: "minor", d: "25 Oct 2026", t: [
      "GRAVITAS MODES: a new panel on the left, between Bodies and Sync. Combat Mode, and Thargoid and On Foot (planned) each open in their own tab, like About GRAVITAS. Past combats and the team board moved there from the Sync card. Asked by CMDR Hongark",
      "While a fight or a team board is live, the panel shows it, and one click opens it. The board no longer floats over the system map (it still does on phones)",
      "Team board: one CMDR counted as 1, 2, 3... while sitting idle. Each time the link dropped and came back, the board added a new row. Now a CMDR keeps one row, the count shows who is on the board now, and a quiet link is kept open. Found by CMDR Hongark",
      "The GitHub links are hidden until the repository opens",
    ] },
    { v: "v0.92.3", k: "minor", d: "25 Oct 2026", t: [
      "Combat Mode no longer opens for a look: pirates scanning you, or a wanted ship you lock, only light the small HOSTILES NEAR chip. The screen opens when the shooting starts. If nothing happens in 20 seconds, the chip goes out. Found by CMDR Hongark",
      "Cycling targets no longer keeps a fight going",
      "After an Operation, the game writes a few late attack lines while you are docked. They no longer start an empty fight that hid your real report. Your report stays on screen",
      "A fight with no kills, no shields lost and under a minute of fire leaves no report",
    ] },
    { v: "v0.92.2", k: "minor", d: "25 Oct 2026", t: [
      "Getting GRAVITAS's source code ready for GitHub, under the MIT licence",
      "Privacy tab: how to check it yourself in your browser (F12, Network tab)",
      "Privacy tab, more exact: Cloudflare's short technical logs include the names of the systems your map asks for, and from v0.91 to v0.91.7 a paired device's combat screen was kept for up to 12 hours (changed in v0.92)",
      "Once the GitHub repository is open, every release will also go there with its version number and these notes",
    ] },
    { v: "v0.92.1", k: "minor", d: "25 Oct 2026", t: [
      "3D: the mouse wheel works again with the browser zoomed below 100 % (for example 90 % in Chrome). One turn of the wheel threw the camera onto the body or five billion units out. The cause was one line in the 3D library's controls, now fixed",
      "3D: the camera also stays within a few times the size of the system, and comes back at once if it is ever further out",
      "3D: the camera no longer goes inside the body it looks at, where the screen turned black",
      "The measuring box (?perf=1) has a Close button. Found by CMDR War Khan",
    ] },
    { v: "v0.92", k: "major", d: "25 Oct 2026", t: [
      "Combat Mode: Targets by value. Cycle \"next hostile\" and every ship you scan lands in a list, the most valuable first, with its bounty, shields and hull. Sort by value or by your own ship order (Fer-de-Lance, Corsair, Python Mk II first, change it as you like). Clean ships are marked: firing on them is a crime. Idea by CMDR Cyanidex",
      "Team board: one link, everyone's fight on one screen. Each CMDR adds their own fight from their own game, anyone with the link can watch, and when everyone is done it shows the results, ready to copy as an image. GRAVITAS's server keeps nothing. Idea by CMDR Cyanidex",
      "The combat report lists the ships you locked that are not among your kills: they got away, or someone else finished them",
      "A fight now lasts until its last hot moment, not until the calm was noticed, and going into supercruise ends it at once",
      "A new Combat Mode intro: a cinematic cue made for GRAVITAS, a rising swell and two huge brass blasts over war drums",
      "Your privacy: with a phone or tablet paired, the combat screen now only passes through GRAVITAS's server and is never kept. The Privacy tab tells exactly what Sync and Combat Mode read",
      "About GRAVITAS: a Thanks tab, and the Turkish Galactic Empire [TRGE] squadron. The tabs no longer jump when you switch between them",
      "GRAVITAS's source code is going public on GitHub (MIT licence), so anyone can check what GRAVITAS reads and what it sends",
    ] },
    { v: "v0.91.7", k: "minor", d: "25 Oct 2026", t: [
      "Combat Mode comes in like a screen cutting over: a bright line, COMBAT MODE in the middle, then the combat screen",
      "A new alert: a warship's battle-stations klaxon, made for GRAVITAS (three rising horns over a low impact)",
      "Operation places show their names (\"Docked at Frontline Runner\") instead of the game's codes",
      "Team tab: each teammate's ship, rank and squadron once you have locked them, how often they were in your sights, their lines in team chat (only the count), how your kills were shared (solo, with 1, 2 or 3), and your combat rank",
      "A teammate in your sights is marked in blue in the ships list and on the timeline. Fire on a teammate is shown when the game records it",
      "An enemy's last words under its kill, \"critically hit\" for ships that cried out, and the game's large-fight moments shaded on the timeline",
    ] },
    { v: "v0.91.6", k: "minor", d: "25 Oct 2026", t: [
      "Combat Mode: \"~21 enemies seen · 12 you helped destroy\" with a 12/21 ring, on the combat screen, the report, the Discord card and Past combats. Seen means a ship you locked or a pilot who spoke to you in the fight (their threats and cries carry their name). The game lists no ships around you, so it is an estimate, and a kill counts when you damaged it",
    ] },
    { v: "v0.91.5", k: "minor", d: "25 Oct 2026", t: [
      "Combat report on big screens: the card is drawn at twice the size (sharp on large and high-density screens, and when pasted into Discord), and the page keeps to the card's size instead of stretching it",
      "The timeline's dots stay round at any width (they were stretched into ovals)",
      "A teammate's crew or fighter (\"Crew CMDR …\") no longer appears among the ships you fought",
    ] },
    { v: "v0.91.4", k: "minor", d: "25 Oct 2026", t: [
      "Sync panel: the buttons no longer spill out of the panel. Past combats moved into the Sync card (bottom right)",
      "Phone is now Devices (a phone or a tablet), up to 4 at once, as the Show on a phone or tablet window now says",
      "The computer knows whether its devices are really there: green only while a device follows, amber while waiting, and \"asleep\" when a linked device went quiet (screen off, app in the background) for 40 s. It catches up as soon as it wakes",
    ] },
    { v: "v0.91.3", k: "minor", d: "24 Oct 2026", t: [
      "Interdiction in stages: the combat screen comes up the moment the tether pulls you (the game's own flag), then shows who dropped you, whether you submitted, or that you escaped (an escape with nothing else closes the screen 12 s later)",
      "Lock the same target again and the combat screen shows how much shield and hull came off since your last lock, and how fast (%/s)",
      "The report has a timeline of the whole fight: phases, every kill (bigger dots for bigger bounties), waves of fire, heat warnings, interdiction",
      "The Operation's name (from the journal, e.g. Terminal Prosecution) on the combat screen, the report, the card and Past combats",
      "Past combats shows your career totals from the game: bounties, combat bonds, highest single reward",
    ] },
    { v: "v0.91.2", k: "minor", d: "24 Oct 2026", t: [
      "Combat Mode in Operations: the lulls between phases no longer end the fight. One Operation is one combat, with its phases marked (PHASE 2 at the top, phase breaks in the kill feed, \"3 phases\" in the report)",
      "Takedown speed: how long each kill took from your first lock, the average and the fastest, and how fast shields and hull came down (%/s). The game writes no damage numbers, so this comes from the shield and hull % at each lock and the moment of the kill, your team's fire included",
      "Past combats: every combat report is kept in this browser (the last 30), with totals. Open them from the crossed-swords button in the Sync panel, or from a report",
      "No combat screen from the game's menu music while docked",
    ] },
    { v: "v0.91.1", k: "minor", d: "24 Oct 2026", t: [
      "Combat Mode shows only what the cockpit does not: the module you target on your target (its health, e.g. the FSD before it can run), every ship you fought this fight (destroyed ones struck through), the kill feed (solo or shared with the team) and the fight",
      "Solo and Team tabs in a team: the team, your kills shared with them and your solo kills. Your teammates' own kills are not in your journal",
      "The combat report is now an image card: Copy image and paste it straight into Discord, or save it",
      "Times under fire count waves (a burst of hits is one), not every hit",
    ] },
    { v: "v0.91.0", k: "major", d: "24 Oct 2026", t: [
      "Combat Mode (with Sync on): the moment a fight starts, GRAVITAS turns red and becomes a combat screen. The locked target (ship, pilot, rank, faction, bounty, shield and hull as last scanned), a kill feed with every bounty, the fight's tally (kills, credits, time, kills per minute, times under fire, heat warnings) and your own ship (shields, pips, fire group, fuel, hull and ammo at launch)",
      "In an Operation: the site, the threat, the team and the time on a strip at the top",
      "When the fight calms down, a combat report stays on screen, with a short text to copy for Discord",
      "Your paired tablet shows the same combat screen, as a second screen beside the keyboard",
      "While the combat screen is up, the map and the 3D view are not drawn at all: the graphics card is the game's. The Map button (or Esc) shows the map again, with a red COMBAT chip at the top",
    ] },
    { v: "v0.90.8", k: "minor", d: "24 Oct 2026", t: [
      "Target: a targeted carrier now also says which body it is parked at (Target JBY-46M · near A, or orbiting A)",
      "Your carrier parked at a star itself now sits on the star's line on the system map, in order of distance like the game's map, instead of hanging on the star. The distance comes from the journal when you dock aboard; until then it is placed first",
      "Sync: the computer could end up showing another system than the ship's (the tablet was right). An older system request that answered late could replace the newer one. Now only the newest request is drawn, and with auto-jump on, if the map shows a system you did not open yourself, the ship's system comes back within a few seconds",
    ] },
    { v: "v0.90.7", k: "minor", d: "24 Oct 2026", t: [
      "Your own carriers, from your journal (with Sync on): your fleet carrier and your squadron's carrier are placed where the journal says, beside the right body, even when Spansh still has them somewhere else or not at all",
      "A planned carrier jump counts down to departure, on the carrier, in the Sync card, and in the system it is jumping to (\"jumping here\"). A cancelled jump disappears, and at departure the carrier moves to its new system",
      "Target: a carrier you target in the game is recognised by its callsign or name, so the target is the carrier, not the body it parks at",
    ] },
    { v: "v0.90.6", k: "minor", d: "24 Oct 2026", t: [
      "Event card: \"Show the body\" appears only when that body is not already open (from the station window, say), and opens its Sky tab",
    ] },
    { v: "v0.90.5", k: "minor", d: "24 Oct 2026", t: [
      "Event cards open on the first press. The Sky tab and the station window refresh their times several times a second, and a press that landed during a refresh was lost, so it could take a few presses",
    ] },
    { v: "v0.90.4", k: "minor", d: "24 Oct 2026", t: [
      "Route mode: an old, finished route no longer comes back after a fleet carrier jump. The game leaves the last route in its file, and when the ship moved without it (on a carrier) GRAVITAS showed it again from its start, as a route back to where it ended. A route that does not include the ship's system is now ignored",
    ] },
    { v: "v0.90.3", k: "minor", d: "24 Oct 2026", t: [
      "System map: no more dark flashes while zooming, dragging or changing the quality. When the drawing resolution changed, the map could stay blank for a frame or more. It is now redrawn at once, and a picture whose shader is still being prepared is simply left out for that moment",
    ] },
    { v: "v0.90.2", k: "minor", d: "24 Oct 2026", t: [
      "System map: the live pictures no longer switch off while a shader is prepared (the map could blink dark and back). They wait only once, when a system first opens, and after that a wait just keeps the last picture on screen",
      "A system with a black hole no longer re-checks the map's shaders on every frame",
    ] },
    { v: "v0.90.1", k: "minor", d: "24 Oct 2026", t: [
      "Fixed: an error message could open by itself on the system map (\"Cannot read properties of undefined (reading 'isReady')\"). It came from three.js's background shader compile when a map picture was thrown away while its shader still compiled. GRAVITAS now waits for the compile itself and simply skips a picture that is gone. Thanks for the report",
    ] },
    { v: "v0.90", k: "major", d: "24 Oct 2026", t: [
      "v0.9, the complete version. From here on: testing and fixes on the way to v1.0, then the code goes public on GitHub (MIT licence)",
      "Day and night at settlements: on tidally locked moons (one face always to their planet, like 7 c to 7 g here) every settlement and surface port shows whether it is day or night now, how high the star is, the next sunrise and sunset, how long a day lasts there and whether its planet hangs in the sky. In the station window and in the Sky tab. Bodies that spin freely: the data has no rotation phase, so no times, and the panel says so",
      "Being checked: which side of a locked moon faces its planet and which way is east are assumed (marked on the panel) until compared with the game",
      "Event cards: the next eclipse (Sky tab, ⏰ Event card) and every sunrise or sunset at a settlement open a card with a live countdown, game time and your own time, a link that opens the same card for a friend, and Add to calendar (.ics) with a reminder 15 minutes before",
      "Watch: a new group, System state: Boom, War and Civil War, with the factions and the date of the report",
      "No freeze when the camera enters an atmosphere: the shell seen from inside needed a new shader in the middle of the zoom. Both sides are now prepared with the rest, so zooming close or landing in the surface view compiles nothing new",
      "A nicer page for addresses that do not exist",
    ] },
    { v: "v0.83", k: "major", d: "23 Oct 2026", t: [
      "First step to v0.9, the complete version: stability. GRAVITAS no longer uses a graphics shader before the driver has finished compiling it. Using one earlier made the browser wait on the spot, and on Windows that wait happens in the browser's one graphics process, so every Chrome tab could freeze with it (the \"whole browser froze when I zoomed in\" reports)",
      "The surfaces, the Milky Way, the map pictures, the live map, the glow and the 3D scene now compile their shaders in the background first. The 3D view waits behind the loading screen until they are ready, and the loading screen no longer goes away while they still compile",
      "The loading screen now prepares the exact shader versions the 3D view uses (three.js keeps one for drawing into a picture and one for the screen; the wrong one was prepared before)",
      "The surface shader is prepared, and drawn once on 8 pixels, a few seconds after a system opens, so the first zoom onto a planet no longer stalls",
      "Measured on a software graphics card (the slowest case): entering 3D blocked the page for 1.7 s in total, now 0.7 s; the first zoom's longest stall went from 1.4 s to 0.13 s",
      "For the curious: ?perf=sync measures each part of a frame on any card, also without a GPU timer (slow while open)",
    ] },
    { v: "v0.82.5", k: "minor", d: "21 Oct 2026", t: [
      "Watch: tick what you do not want to miss on the way (Watch ▾ at the top of the route column). Earth-like, water and ammonia worlds, terraformable bodies, biological and geological signals, landable worlds with an atmosphere, ring hotspots, neutron stars, black holes, white dwarfs, Wolf-Rayet, carbon and giant stars, water giants, helium-rich gas giants and gas giants with life",
      "Matches show as small badges on the system you are in and your next three jumps, in the column and the bars below. Only those four systems are checked, and only a few numbers of each are kept, so it stays light",
      "Arriving at a match: a short WATCH note, one soft chime (you can turn it off in the menu), and the matching bodies glow on the map",
      "Fuel stars in the route column: an amber edge and a little fuel pump",
      "3D on a computer now has the same buttons as the map: Find me, Follow, zoom in and out, Reset view and names, top right beside the open window",
    ] },
    { v: "v0.82.4", k: "minor", d: "21 Oct 2026", t: [
      "Your ship's target from the game, in orange, on the system map and in 3D (overview and true scale): under the body or station, pointing up. You are here stays above, pointing down, so the two never cover each other, even on the same body. A target in another system (your next jump) is not marked",
      "Follow: a lock beside Find me, on the system map and on the 3D buttons of phones and tablets. While locked, a dashed ring turns around it and the view keeps your ship in sight: the map glides to it when it moves on, 3D stays on it. Dragging the map or picking another body unlocks it",
      "Out in supercruise with no exact place known, the green tag stays where your ship was last seen, as an outline: \"In supercruise · last seen near 3\". The system chip says so too",
    ] },
    { v: "v0.82.3", k: "minor", d: "20 Oct 2026", t: [
      "A new route starts a new journey: the bar above the map says \"Your journey starts here\" and also where you were last (\"last time you left … 9 h ago\", tap it to open that system). The systems you pass on this route then fill it",
      "Earlier trips are not lost: scroll up past the line \"Earlier trips above · this journey below\". A jump after more than an hour without one also starts a new journey. A reload or a recalculated route keeps the journey you are on",
    ] },
    { v: "v0.82.2", k: "minor", d: "20 Oct 2026", t: [
      "The last jump: the game clears the route as the last jump starts. GRAVITAS took that as a cleared route, said ROUTE CLEARED during hyperspace and showed the system you were leaving on the normal map. Now route mode stays through the jump and ends with ROUTE COMPLETE once you arrive",
    ] },
    { v: "v0.82.1", k: "minor", d: "20 Oct 2026", t: [
      "Route column on a computer: wider on wide screens, and long system names wrap to two lines instead of being cut",
      "The bar above the map now always shows the system you just left (it could stay on an earlier one when route mode opened)",
      "The green \"In supercruise · heading to …\" chip stays inside the system panel (hover it for the full text)",
    ] },
    { v: "v0.82", k: "minor", d: "20 Oct 2026", t: [
      "A new route while on one: the map stays in route mode and says ROUTE RECALCULATED with the new destination, jumps and distance. The column and the bars refresh with a short motion",
      "When the game clears the route for a moment before the new one, the old route stays for a few seconds, faded, with \"Route changing in the game…\". Only if no new route comes does it say ROUTE CLEARED",
      "The last jump: route mode stays while your last system is drawn, with an Arrived bar, and leaves a moment later with ROUTE COMPLETE. No more jump back to the normal map before the last system appears",
      "Route mode comes and goes with motion: the column slides in from the left, the bars from above and below, and the map's edges glide to their new place. Leaving, it is the other way round, and the map is fitted again",
      "Phones and tablets ask your computer every 10 seconds whether they are in step, and at once when they wake up or come back online. If they fell behind, the computer sends the news again. A link that went quiet while the device slept is rebuilt at once",
    ] },
    { v: "v0.81", k: "minor", d: "20 Oct 2026", t: [
      "Route mode: when you plot a route, a short message says the system map now follows your route, and another says when you leave it (route cleared, or route complete when you arrive)",
      "The whole route in a column on the left of the map: jumps done, the system your ship is in, and every jump ahead with its star, length and distance so far. It scrolls, and after each jump your ship's row moves to the top. Tap any row to open that system",
      "Jumps are numbered by their place in the route: Jump 7/50, then 8/50 after the next jump, instead of always 1st jump",
      "The next three bars now show each system's summary: bodies, landable ones, stations, people, economy, security and Earth-like, water or ammonia worlds. Until it arrives, the bar says what the star means for you (fuel scoop or boost). Only the summary is kept, the data itself is dropped",
      "A clear jump motion: the map you leave slides up and shrinks into the bar above, the new system unfolds up from the next bar, and the bars below move up one stop",
      "Back to (your ship's system) now shows that system whole, fitted to the screen",
    ] },
    { v: "v0.80", k: "major", d: "20 Oct 2026", t: [
      "The journey. When Sync knows your plotted route, the system map becomes a column: the system you just left as a thin bar above the map (scroll up for the ones before it), the map of where you are, and your next three jumps as thin bars below it: 1st, 2nd and 3rd jump, the star (fuel or a boost), the jump's length, and for the next one its bodies, landable ones, stations and people",
      "When your ship jumps, the map you leave rises into the bar above and the new system grows up from below. The next system is fetched while you fly to it, so the new map is there at once",
      "Tap any bar to open that system. Its bar then carries Back to (your ship's system) at its right end",
      "Light on memory: only the system behind you, the one you are in and the next one are kept; every other stop is just a name until you tap it",
      "On phones and tablets the bar left behind takes the route strip's place at the top, and the next jumps sit above the clock. Only on the system map: 3D keeps the route strip",
    ] },
    { v: "v0.79.9", k: "minor", d: "20 Oct 2026", t: [
      "Find me: a target button above the zoom buttons, on the system map and in 3D on phones and tablets. One tap goes straight to your ship, like a navigation app: the map glides and zooms in on it, 3D flies there. It is green when your ship is known (Sync with the game, on this computer or followed from one)",
    ] },
    { v: "v0.79.8", k: "minor", d: "20 Oct 2026", t: [
      "The station window now has its own room like the Body window: the system map (and in 3D the filter bar) moves aside instead of lying under it, and the station is marked on the map and its name in 3D, like a selected body",
    ] },
    { v: "v0.79.7", k: "minor", d: "20 Oct 2026", t: [
      "The station window works like the Body window: same place, same title bar with Collapse and Close, and a click on empty space (map or 3D) closes it. Picking a body brings the Body window back",
      "Stations in orbit: the body is named with much more certainty. A second body is offered only when it really was as close at the reported time (within 0.1 ls), so \"7 e or 7 f\" now shows only when it truly cannot be told apart",
      "Shipyard: S, M, L now simply say small, medium or large ship",
    ] },
    { v: "v0.79.6", k: "minor", d: "20 Oct 2026", t: [
      "Outfitting is tables all the way: every module shows one plain line, and a tap opens its table. Weapons: sizes down the side, fixed, gimballed and turret across, the grade in each cell. Other modules: a dot for each size and grade on sale",
      "Armour is one table: ships down the side, the five kinds across, ● for the usual armour and ◆ for the Mk II ablative kind",
      "The newer ships are named in the armour list too (Kestrel Mk II, Lynx Highliner, Caspian Explorer)",
    ] },
    { v: "v0.79.5", k: "minor", d: "20 Oct 2026", t: [
      "Outfitting says plainly what is sold: \"Sizes 2–8 · grades A–E · every grade\". A tap shows a small table with a dot for each size and grade on sale. Weapons with one grade per size keep their short chips (1F 2E 3D). A line explains sizes and grades",
      "Market: the column titles stay in place when categories open and close",
    ] },
    { v: "v0.79.4", k: "minor", d: "20 Oct 2026", t: [
      "Station window: every group starts closed, open only what you need. Expand all and Collapse all, beside the search, open or close a whole tab at once. A search still opens the groups with a match",
    ] },
    { v: "v0.79.3", k: "minor", d: "20 Oct 2026", t: [
      "Outfitting has a second level, like the game's menu. Hardpoints: lasers, cannons, missiles and torpedoes, mines, plasma and rail, mining tools, Guardian and anti-xeno weapons. Utility: shield boosters, countermeasures, scanners. Core: armour, frame shift drives, thrusters, power plants and the rest. Optional: shields, protection, limpet controllers, cargo and fuel, hangars and cabins, docking, exploration and more",
      "Each weapon once, with a line for each mount (fixed, gimballed, turret) and its sizes and grades",
      "Armour by ship: each ship with the armour grades sold for it",
    ] },
    { v: "v0.79.2", k: "minor", d: "20 Oct 2026", t: [
      "Outfitting: a module's sizes and grades come as one chip per size (8 ABCDE, 7 ABCDE…). When they do not fit beside the name they go under it, so they never run over the name. The same size and grade twice is shown once",
      "Shipyard: the newer ships have their makers and pads too: Caspian Explorer (Zorgon Peterson, L), Lynx Highliner (Zorgon Peterson, M), Corsair (Gutamaya, M), Kestrel Mk II (Core Dynamics, S), Type-11 Prospector (Lakon). No \"Other\" group: a ship GRAVITAS does not know yet is listed last",
    ] },
    { v: "v0.79.1", k: "minor", d: "20 Oct 2026", t: [
      "Station window: the market is grouped by category (Metals, Chemicals, Technology…), each group opens and closes. Sorting by a price, stock or demand lists everything in one order across the categories",
      "Outfitting comes in the game's four kinds (hardpoints, utility mounts, core and optional internals), each module once, with its sizes and grades side by side and fixed, gimballed or turret where it matters",
      "Shipyard: the ships by maker, each with the landing pad it needs (S, M, L)",
      "Long lists start closed, short ones open. A search opens every group with a match",
    ] },
    { v: "v0.79", k: "major", d: "20 Oct 2026", t: [
      "Stations have their own window. Click or tap a station, a settlement, a construction site or a fleet carrier: on the system map, on its name in 3D, in the System panel or in a body's panel",
      "In it: where it is, its landing pads (can a large ship dock?), its services (refuel, repair, black market, Interstellar Factors, material trader and more), its economy, government and faction",
      "Its market: what it sells and buys, prices, stock and demand. Sort by any column, show only what it sells or buys, or search. Illegal goods are listed too",
      "Search a commodity and the window also shows where else in this system it is cheapest to buy and pays most to sell",
      "Its outfitting by kind of module, and the ships its shipyard sells. Each list says how old it is: these come from players' tools through Spansh",
      "Several stations on one mark of the map: the window lists them first",
      "Phones and tablets: the 3D buttons (zoom, Reset view, names) now also show while following a computer",
    ] },
    { v: "v0.78.6", k: "minor", d: "19 Oct 2026", t: [
      "Sync with GRAVITAS keeps its pace behind the game. With the game in front, the browser slowed the GRAVITAS tab's timers to about once a minute after a few minutes. The Journal was read late, and the phone or tablet showed \"Last seen in…\" and \"Connecting…\" now and then. Sync now keeps its own one-second clock in a small background worker",
    ] },
    { v: "v0.78.5", k: "minor", d: "19 Oct 2026", t: [
      "Phones and tablets following a computer: the route is on the main screen, on the map and in 3D. Jumps left, light years to go and the next stop with its star class, just under the Sync pill. A tap opens the Sync window with every jump",
    ] },
    { v: "v0.78.4", k: "minor", d: "19 Oct 2026", t: [
      "Phones and tablets: the 3D view has the map's buttons too, at the bottom right: zoom in, zoom out, Reset view (⤢) and names on or off (Aa)",
      "Filters close with a tap anywhere outside them. That tap only closes them, it does not pick a body",
    ] },
    { v: "v0.78.3", k: "minor", d: "19 Oct 2026", t: [
      "Phones and tablets: after a drag that started on a name in 3D, turning and pinching stopped working. Fixed: the finger is handed to the 3D view and its lift always reaches it, so every gesture keeps working",
      "Sync with GRAVITAS: the link server now answers a closing link, so both sides end it cleanly",
    ] },
    { v: "v0.78.2", k: "minor", d: "19 Oct 2026", t: [
      "In 3D, the mouse wheel over a name (a body, a station, a carrier) zooms like anywhere else. In a crowded system the names covered much of the view and the zoom seemed stuck",
      "A drag that starts on a name turns the view. A plain click on a name still selects it",
      "After an unexpected stop, GRAVITAS runs on Low for that one visit only, no longer for good",
      "The system map's live surfaces also wait while the graphics card is behind",
    ] },
    { v: "v0.78.1", k: "minor", d: "19 Oct 2026", t: [
      "The 3D orrery opens behind a loading screen: shaders, the Milky Way and the surfaces in view are made ready first, so the view moves smoothly from the start. It shows the first time for each system and after a quality change. Skip or Esc ends it",
      "No more frozen browsers: GRAVITAS now checks after every frame whether the graphics card has finished it. When the card falls behind, background work stops and new frames wait, so the browser and other windows stay responsive. This works in every browser, also with ?perf=1 open",
      "Medium is lighter: surfaces are painted in smaller pieces each frame",
      "Auto is more careful: it tries Medium only when the card had room to spare, steps back to Low at the first long wait, and remembers that for two weeks on that computer",
      "The Sync switch on the computer stays inside its window with every status word",
    ] },
    { v: "v0.78", k: "major", d: "19 Oct 2026", t: [
      "Sync at a glance: one light, the same on the computer and the phone. A green dot that breathes: live. Amber half disc: waiting (game closed, computer not sharing). Red cross: the link dropped and is being rebuilt by itself. Grey ring: off",
      "A new Sync panel: the system, where your ship is (docked, landed, in supercruise, jumping…) and how fresh the news is. Its buttons have the site's own icons, Auto-jump is a switch, and a line under it shows the phones that follow",
      "Your route: Sync reads the route you plotted in the galaxy map. Jumps left, light years to go, the next stop, and every jump with its star class (fuel stars and neutron boosts marked) and its length against your ship's jump range",
      "An arrival card for five seconds after each jump: the system, its star, bodies, landable, life, stations and the jumps still to go",
      "A short jump sound when the jump starts (switch in View). The background hum now plays in the 3D view only, the system map stays quiet",
      "A phone or tablet notices a link that went quiet and rebuilds it by itself. The route and the card come to the phone too",
      "Measuring box (?perf=1): no old numbers on the map, and on a phone it sits low, clear of the buttons"] },
    { v: "v0.77.2", k: "minor", d: "18 Oct 2026", t: [
      "Finished colony buildings show again, on the map, in 3D and in the panels. Spansh keeps calling them \"Construction Depot\" after they are built, so GRAVITAS took them for building sites and hid them with the construction switch. Only a name that still starts with \"Construction Site\" counts as one now",
      "Phones and tablets: Sync has its own window (left edge), with its state, the code box and short steps. About no longer holds it",
      "Filters are a small card beside their tab: the view stays visible and usable, the tab shows how many are on, and a tap on it closes them",
      "Map | 3D stays at the top right, also while following a computer",
      "The surface view's controls sit under the top bar. A tap on its title shows the long note",
      "Phones and tablets start on Low quality. View can raise it"] },
    { v: "v0.77.1", k: "minor", d: "18 Oct 2026", t: [
      "T Tauri stars looked like T brown dwarfs (striped and dim), because both classes start with T. They now look like the young sun-like stars they are"] },
    { v: "v0.77", k: "major", d: "18 Oct 2026", t: [
      "Phones and tablets get their own layout, upright or sideways. The system map or the 3D view fills the screen",
      "A slim bar on top: the system's name (tap it to search) and Map | 3D. In 3D, Overview | True scale sits just below",
      "Every window waits on the screen edge as a named tab: Bodies, System, View and About on the left, Body and Filters on the right. Tap a tab or pull it. Tap beside a window or push it back to close it",
      "The clock sits at the bottom: tap it for real time, speed, the date and Reset view",
      "A body you tap opens on the right, the map stays usable beside it. Filters work from their own window in both views",
      "Uses the whole screen on phones with a notch or rounded corners. Nothing extra runs while you look: the windows move with the browser's own animation",
      "New icons for every structure type: clearer at small size, on the map and in the panels"] },
    { v: "v0.76.4", k: "minor", d: "18 Oct 2026", t: [
      "Every kind of structure now has a little model of its own, in 3D and as an icon on the system map and in the panels",
      "Outposts in orbit by what they do (industrial, scientific, military, civilian, extraction, tourism, agriculture, anarchy), and installations: satellite, communication, space farm, pirate base, mining, relay, military, security, government, medical, research, tourist and space bar",
      "On the surface: civilian, industrial and scientific outposts, Odyssey settlements by economy (farms, mines, industry, military, bio labs, tourism) and the hubs",
      "The look comes from the type and main economy Spansh reports. The real layout of a station is not in the data. Installations and hubs have no landing pads, so Spansh may not list them: they show when it does"] },
    { v: "v0.76.3", k: "minor", d: "18 Oct 2026", t: [
      "Phones and tablets: every window now has a named tab on the screen edge (Bodies, System, View, About on the left, Body on the right). Tap it or pull it. A finger on a tab no longer moves the map",
      "The windows slide in with a soft glow. About GRAVITAS and Report a problem are in the About window, also while following a computer",
      "No more false \"stopped unexpectedly\" note on phones and tablets. iPad Safari and Android Chrome close pages in the background without notice, and GRAVITAS took that for a crash and started on Low",
      "A tablet that follows a computer keeps its smooth pace (iPad Safari often says the page has no focus, which slowed it to a few frames a second)"] },
    { v: "v0.76.2", k: "minor", d: "18 Oct 2026", t: [
      "A phone or tablet that follows your computer now shows only the system map, full screen, upright or sideways",
      "Everything else waits at the edges: pull the left edge (or tap it) for Bodies, System, View and About. Tap a body and its panel slides in from the right. Push a panel back, or tap beside it, to close it",
      "A small bar on top says where your ship is and how the link runs. Its switch stops following. The Sync bar no longer covers the About panel"] },
    { v: "v0.76.1", k: "minor", d: "18 Oct 2026", t: [
      "Asteroid bases appear again, in their belt: on the system map under the belt's name, in 3D among its rocks, in the System panel (\"in the A Belt\") and under You are here when you dock there"] },
    { v: "v0.76", k: "major", d: "18 Oct 2026", t: [
      "Sync with GRAVITAS: your phone or tablet becomes a second screen. With Sync on, click 📱 Phone on the computer and scan the QR code (or type the 6-digit code under About on the phone). The phone follows your jumps, shows You are here and your target, live",
      "It goes through the GRAVITAS server, or straight over your own network when that is clearly faster. The way is chosen once and remembered",
      "Only the small summary Sync shows is shared. Your Journal stays on your computer",
      "After a jump, You are here sits on the arrival star only for the first minute (\"Arrived here\"). Out in supercruise it says \"In supercruise · heading to …\" instead of pinning the star",
      "Lighter again: the little moon in the GRAVITAS logo no longer keeps the browser busy all the time (it circles when the page opens and under the pointer). On the map at rest the browser now does about a fifth of the work"] },
    { v: "v0.75.7", k: "minor", d: "18 Oct 2026", t: [
      "Lighter on every computer: the same pictures with much less work. Orbit lines, the clocks, the 3D names and the sound bars no longer redo their work every frame when nothing changed (about two thirds less script work in our measurements)",
      "The system map no longer runs at full speed for as long as you stay on it (it waited for the 3D Milky Way, which is only drawn in 3D)",
      "Safer zooming in: new surface pictures are finished in one step instead of being rebuilt again and again while they are drawn, and shaders no longer stop the page to check themselves. Laptop graphics cards start at Medium",
      "On Medium the glow is worked out at half resolution: about half its cost, the look is the same",
      "Star flames are calmer, lighter to draw and no longer flicker. While a star is big on screen it moves at 30 frames a second",
      "You are here points at your surface port's pin on the map when you are docked there",
      "Sync says \"Last seen in …, the game is closed\" after you quit the game",
      "If GRAVITAS ever stops unexpectedly, the next problem report carries what was on screen, even after a reload",
      "For the curious: add ?perf=1 to the address to see what each frame costs on your computer"] },
    { v: "v0.75.6", k: "minor", d: "18 Oct 2026", t: [
      "Sync carries on where you left it. With Sync on, the next visit opens the system your ship was last in (not Sol), and follows the ship by itself if you jumped while the site was closed",
      "When Chrome asks for the Journal folder again, choose \"Allow on every visit\": then Sync starts by itself on every visit",
      "A link to another system still opens that system. Sync then only offers to jump to your ship",
      "Screen readers: the main part of the page is now the view on screen, the map or the 3D view"] },
    { v: "v0.75.5", k: "minor", d: "18 Oct 2026", t: [
      "Safety: the browser is told to always use https here, and the site turns off what it never needs (camera, microphone, location and similar)",
      "three.js, the 3D engine, now comes from this site instead of an outside server. One less outside dependency, and nobody else sees your visit",
      "Problem reports: one a minute from the same place, and only from GRAVITAS itself. This keeps bots from filling the inbox, so real reports always get through",
      "Systems you look up are remembered by the server for an hour, so Spansh is asked less often"] },
    { v: "v0.75.4", k: "minor", d: "17 Oct 2026", t: [
      "The pop-out map is gone. A browser window over the game took the game's focus on a click, and browsers do not let a website place it or keep it out of the way. Thanks to everyone who tried it",
      "Sync, You are here and the ship's target on the site's own map stay as they were"] },
    { v: "v0.75.3", k: "minor", d: "17 Oct 2026", t: [
      "Pop-out map: two kinds to try in the game. Classic is a small window with Chrome's own bar. Frameless (test) plays the map in Chrome's video window, with no bar around it. The weaker one goes in a later version",
      "Classic: a thinner strip at the very top middle of the screen, a smaller bar, and no \"back to tab\" button",
      "Classic: when a click on the window takes the game's focus, it says so. Click the game once to fly again",
      "Placing note: a second monitor is best. On one screen the top edge is the safest place"] },
    { v: "v0.75.2", k: "minor", d: "17 Oct 2026", t: [
      "Pop-out map: planets and stars show their pictures again. With a graphics card the site draws the bodies on a live 3D layer under the map, and the pop-out copy was hiding the pictures as if that layer were there"] },
    { v: "v0.75.1", k: "minor", d: "17 Oct 2026", t: [
      "Pop-out map: always shown now, at the top middle of the canopy. The first time it opens at the right size for your screen (any resolution) and the guide shows you where to drag it",
      "Planet and star pictures now show in the pop-out window too",
      "No tilt any more, so the map fills the whole window. When you and your target are far apart in a big system, it frames both",
      "A thank-you line in the pop-out window and under the credits"] },
    { v: "v0.75", k: "major", d: "17 Oct 2026", t: [
      "Pop-out map, second test: it is meant to sit in the canopy right above the game's left panel. The first time it opens at the right size for your screen and a live arrow guides you there (browsers let only you move such a window). Chrome remembers the place after that. \"⇱ Place\" shows the guide again",
      "It looks like part of the game's panel: orange HUD lines, a light orange tint and the panel's slight tilt",
      "By default the map shows only while the game's left panel (1) is open. With the panel closed the window stays plain dark (a browser window cannot hide itself)",
      "You are here and Target no longer cover each other: one tag when they point at the same place, the target below when they are close",
      "The Pop out button moved to the map's upper left, clear of the legend. Planet pictures are now made even while the GRAVITAS tab is behind the game"] },
    { v: "v0.74", k: "major", d: "17 Oct 2026", t: [
      "New, first test: the pop-out map. \"⧉ Pop out · always on top\" in the system map's lower left opens a small window that stays above the game (Chrome or Edge, Elite Dangerous in borderless window mode). Place it once over the game's left panel, it remembers where",
      "It wears the game's HUD colours, follows Sync with the game (jumps, You are here) and marks your ship's current target from the game in orange",
      "Click its top bar to choose: always shown, or only while the game's left panel (the 1 key) is open. The map itself never catches the pointer, so it does not take the game's focus"] },
    { v: "v0.73", k: "major", d: "17 Oct 2026", t: [
      "You are here tells a station from a body: docked at a station in orbit, a fleet carrier (squadron carriers too) or a megaship, the green tag sits on that station's own name in 3D, and on the system map it points at the station's icon instead of the planet",
      "A surface port is marked on its planet as \"Docked at … (on the surface)\", with the green pin at the port's spot when Spansh knows it",
      "Your station always shows, even when it is a construction site and Construction sites is switched off"] },
    { v: "v0.72.2", k: "minor", d: "17 Oct 2026", t: [
      "Graphics card watchdog: where the browser allows it, GRAVITAS measures how long your graphics card really spends on each 3D frame. If it is too long, background work stops at once and the 3D view uses fewer pixels. If it stays far too long, quality steps down one level by itself, so the card is never pushed into a reset",
      "Video memory guard: High and Ultra never draw more than a 4K screen's worth of pixels, and anti-aliasing is reduced until the drawing buffers fit in about 200 MB (on a sharp 1440p screen Ultra could ask for close to 1 GB before)",
      "Surfaces are generated in smaller pieces on every quality (at most 0.5 M pixels a frame, 0.26 M in one go)",
      "The 3D view changes sharpness only in three steps and rarely, because each change is itself a short hitch",
      "You are here in 3D: its name stays on screen even for a far moon at Reset view, and a new \"📍 Show me\" button in the Sync panel takes you there (on the map too)"] },
    { v: "v0.72.1", k: "minor", d: "17 Oct 2026", t: [
      "Zooming in is gentler on the graphics card: a large planet surface is started only once the zoom has settled, and it begins with small slices",
      "If the graphics card resets while drawing, GRAVITAS no longer freezes: it says so and reloads on Low",
      "If a visit stopped unexpectedly, the next one starts on Low and says so once. The Report window then includes what was on screen at that moment (system, view, nearest body, distance), which helps us find the cause"] },
    { v: "v0.72", k: "major", d: "17 Oct 2026", t: [
      "Smoother when you zoom in: if 3D frames get slower than about 45 a second, the 3D view is drawn with fewer pixels until there is room again. Panels and text stay sharp. It never goes below half the chosen sharpness",
      "Low: lighter planets up close (a single-sample ring shadow, 4 steps through the air instead of 10). Eclipses and shadows stay exact",
      "The system map opens faster: on Low its planet pictures come from the ready textures, all pictures are made in batches of sixteen, and the browser encodes them in the background",
      "The first switch to 3D for a system gets its shaders ready in the background, with a small \"Preparing the 3D orrery\" card if that takes more than a moment",
      "You are here now follows stations, fleet carriers (squadron carriers too) and megaships: docked at one, it marks the body it belongs to and names it",
      "Landed, in the SRV or on foot: GRAVITAS reads the game's Status.json (only latitude, longitude and what you are in) and puts a green pin at your live position on the planet in 3D"] },
    { v: "v0.71", k: "major", d: "17 Oct 2026", t: [
      "GRAVITAS now opens on the system map, the lightest view. SYSTEM MAP is the first option in VIEW. The 3D orrery opens in Overview, with a small hint the first few times that True scale is one click away",
      "Much less work for your computer in 3D: a planet that is a few pixels wide is now drawn with a few hundred triangles instead of 36,000. In a busy system one frame went from about 2.6 million triangles to about 0.2 million",
      "The gravity well grid is lighter on Low and Medium (fewer lines, same wells). Without a graphics card it starts off and can be turned on in View",
      "Low: stars keep a still, lighter surface without flares, Overview belts use fewer rocks, and planets use ready pictures (about 190 KB in all, made by GRAVITAS's own surface generator) instead of generating surfaces on your graphics card. Medium and up still generate every surface from its seed",
      "Quieter when nothing moves: 15 frames a second at normal speed, 4 while paused, and 3 while the game (or any other window) is in front",
      "Sync with the game: a green \"You are here\" marks the body or station you are at, on the system map and in 3D, and a chip by the system name shows it is your system"] },
    { v: "v0.70", k: "major", d: "17 Oct 2026", t: [
      "New: Sync with the game (Chrome and Edge on a computer). Turn it on in the panel above the GRAVITAS panel and choose your Journal folder once. When you jump in Elite Dangerous, GRAVITAS jumps with you",
      "While you jump, GRAVITAS already asks Spansh for the next system, so the map is ready when you drop out. Approaching a body, landing or docking selects that body",
      "Looking at another system? You get a note with a Go button instead. Auto-jump can be turned off, and a system Spansh does not know yet is tried again for ten minutes",
      "Your journal files are read in your own browser. They are never uploaded or stored. Only the system's name is sent, the same as a search",
      "GRAVITAS now opens light on every computer and browser. Quality starts on Auto: it begins at Low and steps up to Medium only when your computer stays smooth. High and Ultra are always your own choice in View",
      "No more freezes on laptop graphics: heavy background work (planet surfaces, the Milky Way) is cut into small slices that shrink at once when frames slow down, and the first seconds after opening are kept free of it",
      "At most 60 frames a second. When nothing moves on screen GRAVITAS draws 30 a second, or 10 while paused, so a quiet tab barely uses your graphics card",
      "Low is truly light: smaller surfaces, no Milky Way, no glow, no live map. On Low and Medium the panels are solid instead of blurred",
      "For the sharpest 3D, use Chrome or Edge with hardware acceleration on. GRAVITAS tells you once if it had to lower the quality, and it never blocks the page"] },
    { v: "v0.64.2", k: "minor", d: "17 Oct 2026", t: [
      "Rings keep their own colour when hovered or selected: hover draws thin white edges, selection pink edges and a soft pink tint, on the map and in 3D, so hover and selection are easy to tell apart",
      "System map: no more thin seam line across the rings, no heavy dark line between two rings, and hovering a ring no longer lights up the planet's circle too"] },
    { v: "v0.64.1", k: "minor", d: "17 Oct 2026", t: [
      "Each ring of a planet is now its own band on the system map, coloured by its type, so two-tone rings read at a glance",
      "Hover and selection work ring by ring, on the map and in 3D: the ring under the pointer lights up, a click selects just that ring and its panel shows all the planet's rings with the chosen one marked"] },
    { v: "v0.64", k: "major", d: "17 Oct 2026", t: [
      "Planetary rings can be selected like a body, on the system map and in 3D (Overview and True scale): hover for a tooltip with each ring's type and edges, click for a panel with type, edges, width and mass from Spansh",
      "A selected ring turns pink with bright edges, a hovered one lights up, and a click on empty space lets go and closes the panel. Double-click a ring on the map to fly to its planet"] },
    { v: "v0.63.5", k: "minor", d: "17 Oct 2026", t: [
      "Among a belt's rocks, flying with WASD no longer makes rocks suddenly turn: each rock keeps its own shape, turn and tumble as the field around you is refreshed",
      "Ringed planets: the rings' shadow on the planet is now soft and banded, without the fine stripes (moiré) that showed on some giants"] },
    { v: "v0.63.4", k: "minor", d: "17 Oct 2026", t: [
      "A click on empty space now lets go of a selected belt too, on the map and in 3D, and closes its panel",
      "System map: opening or closing the body panel no longer makes the map zoom back and forth. Only a change of the window size refits the whole system"] },
    { v: "v0.63.3", k: "minor", d: "17 Oct 2026", t: [
      "System map: zooming in on several big bodies no longer makes some of them go dark, and panning no longer flickers. Sharper surfaces are made one at a time, and a body on screen keeps its surface"] },
    { v: "v0.63.2", k: "minor", d: "17 Oct 2026", t: [
      "System map: zoomed far in, the star keeps its flares and its whole disc stays evenly lit (before, the flares vanished and one side went flat)"] },
    { v: "v0.63.1", k: "minor", d: "17 Oct 2026", t: [
      "System map: the names from the 3D view no longer stay on screen after switching to the map",
      "System map: bodies keep turning after the map redraws (before, they sometimes stopped until you switched views)",
      "System map: bodies under a very thick atmosphere show their banded cloud deck instead of a plain disc"] },
    { v: "v0.63", k: "major", d: "17 Oct 2026", t: [
      "A living system map: bodies and stars are drawn with the same surfaces and the same star as the 3D view, and every body turns at its real rotation period on the app's clock. Play faster to see which spin fast and which slow. The flares on the star move too. Low quality keeps still pictures",
      "Asteroid belts in True scale stay true: at a distance, two dashed edge lines and a faint band show where the belt is, like an orbit line. Fly in and the guides fade while real-sized rocks (tens of metres to a few km) appear around you, with fainter ones farther out. This now also works in belts far from their star, like Sol's",
      "In the Overview, belt rocks now lie on the gravity well like the orbits, stay smaller than the planets, and get denser with the belt's mass (from Spansh)",
      "Metal belts are dark grey with glints, as in the game",
      "A belt is now selected on its own, like a body: its own panel with its edges, width and mass, a hover ring and selection colour on the system map, its row in the Bodies list and its name in 3D. Share links can open a belt",
      "Belt names are short now (\"A Belt\", not the full system name)"] },
    { v: "v0.62", k: "major", d: "17 Oct 2026", t: [
      "One picture everywhere: Overview, True scale and the system map now use the same light, the same stars and the same surfaces. Only the sizes and distances differ",
      "The system map draws each star with the same surface as in 3D",
      "Stations on a surface now stand on the ground. Before, they floated above it",
      "The boiling of star surfaces and their flares follow the clock: pause stops them, playing backwards runs them backwards, and fast playback only makes them a little faster",
      "Asteroid belts around stars are drawn as rocks from seven different models, like the game's belt view. In True scale the rocks have their real size, so you see them only up close: double-click the belt's name to fly in among them",
      "A belt can be selected like a body: its name in 3D, a row in the Bodies list and the belt on the system map show its details, and a click opens it in the panel",
      "The grid-like ring around the star in the Overview is gone"] },
    { v: "v0.61", k: "major", d: "16 Oct 2026", t: [
      "Overview | True scale now has its own small panel to the right of the filters. Your choice is remembered in this browser, and Overview is the default",
      "True scale keeps everything: stations, megaships and fleet carriers stay beside their body, and stations on a surface keep their model. They are drawn enlarged, because at real size they would be invisible, and their spot is not in the data",
      "The system map now shows each body with the same surface as the 3D view",
      "Icy bodies are white unless their colour was checked in the game. Which icy bodies are red is not in the data, so we no longer guess. Bodies checked against in-game screenshots get their real colour, and the panel says so",
      "Stars have a boiling surface with hot bright patches, and prominences and flares rise from their edge",
      "Asteroid belts: scattered rocks in True scale, and a band with spokes in the Overview, as in the game's orrery. The old flat disc is gone",
      "New in View: \"Bodies sit in the wells\". Switch it off to keep every body and orbit on one flat plane, so only the grid shows the wells. Thanks to the Canonn commanders",
      "The date box reads a year like 2026 as a real-world date and moves to game time 3312",
      "Collisions: \"older data\" now says how old the orbit data is, and \"happening now\" follows the clock within seconds",
      "Checked in the game: Saturn and Uranus in Sol stand where GRAVITAS puts them"] },
    { v: "v0.60", k: "major", d: "16 Oct 2026", t: [
      "A new look for the 3D orrery. True scale now uses realistic light: a filmic tone curve, soft day and night lines, glints on oceans and darker edges on gas giants",
      "Every body gets its own surface, made on your graphics card from its data and its id, so it always looks the same: craters, ridges, ice cracks, lava, oceans, continents and clouds. Up to 4096 px on Ultra (Low 512, Medium 1024, High 2048)",
      "Gas giant colours now follow the game's own cloud layer model, as worked out by the EDGGG team. Class, temperature and density set the colours of its 7 layers. A layer that lands exactly on a band edge stays green, as in the game. Checked on in-game screenshots of every class",
      "Atmospheres scatter light: a thin halo on thin air, a soft veil on thick ones. As in the game, very thick atmospheres hide the surface and ammonia worlds still show theirs",
      "Rings are lit from the right side, show the planet's shadow and glow softly when the star is behind them",
      "Stars glow, with darker edges and moving granules",
      "The Milky Way in the background, drawn from where the system really is in the galaxy, with its dust lanes and the bright core. Its direction is calibrated from in-game screenshots taken on moon 9 a in Col 285 Sector VR-E b27-1, so it is approximate. Switch it off in View",
      "Surface details stay illustrative and the panel says so. Positions, sizes, light and shadows come from the data as before"] },
    { v: "v0.58.1", k: "minor", d: "16 Oct 2026", t: ["The list of bodies passing through each other no longer shrinks after Watch. It always starts from the moment the system was opened. Found by CMDR Hongark"] },
    { v: "v0.58", k: "major", d: "16 Oct 2026", t: [
      "New in the System panel: bodies passing through each other in the next 90 days. In the game, bodies whose orbits cross pass right through each other, and commanders go to watch",
      "When several bodies meet at once, they share one row, with the window when all of them touch",
      "Watch jumps to a minute before, plays at 1 min/s and shows the bodies at their true size",
      "Times use true positions and radii from the Spansh orbit data. They are not yet checked against the game. Thanks to CMDR LCU No Fool Like One for the systems to test"] },
    { v: "v0.57", k: "major", d: "16 Oct 2026", t: [
      "True scale for the 3D orrery: real sizes and real distances, as in space. The switch is at the right of the filters, and in View",
      "In True scale the bodies are not enlarged, so Body size is switched off there. Stations and carriers are hidden, because their exact spot is not in the data",
      "Leaving the surface view brings you back to the scale you were in. Thanks to CMDR DaftMav and the Canonn commanders"] },
    { v: "v0.56", k: "minor", d: "16 Oct 2026", t: [
      "When the system's data was last updated now stays in view under its name, with how long ago. Idea from CMDR Cyanidex",
      "The search box shows your recent systems. They are kept only in this browser, and one click clears them",
      "Rings are calmer: less glow, and the fine bands no longer shimmer from far away. Thanks to CMDR DaftMav"] },
    { v: "v0.55", k: "major", d: "11 Oct 2026", t: [
      "Stations on a surface now stand on their body in 3D too, at the latitude and longitude Spansh gives. Which way a body faces right now is not in the data, so the spot turns with an illustrative spin, and the tooltip says so",
      "The filters now work over the 3D orrery as well. Matches get a soft pulsing ring that can be seen from anywhere, the rest fades back. What you choose is kept when you switch views",
      "Hover a body in 3D, or its name, for the same details as on the system map. Stations and carriers have tooltips too",
      "A switch under the search box skips the jump animation, and is remembered",
      "Stronger atmosphere haze on the system map. New construction site icons",
      "The Tutorial bar and the Report, FPS and View buttons now stand exactly as tall as the time panel"] },
    { v: "v0.54", k: "major", d: "11 Oct 2026", t: [
      "On the system map, stations on a surface now stand on their body's edge. Only stations in orbit and fleet carriers hang off a body on a line",
      "Construction sites are hidden unless you switch them on, at the right end of the filters. The switch hides them in 3D too",
      "Bodies with an atmosphere show a haze in its colour, the same colours as in 3D",
      "Eclipses are shown by a small badge with the time: when the next one starts, or how long the shadow lasts. The dashed ring that looked like an atmosphere is gone",
      "Reset view works on the system map too",
      "The VIEW switch is wider, with both views side by side. The Tutorial button is a slim bar above Report, FPS and View",
      "In 3D, a click on empty space closes the body panel, as on the map",
      "Loading a system by dropping a file was removed. Moving the map could set it off by mistake"] },
    { v: "v0.53", k: "major", d: "11 Oct 2026", t: [
      "The system map is now one picture laid out like the game's: each star with its planets on a line, moons hanging below, a moon's own moons and every station branching to the right, one line down the left joining the stars",
      "Drag to move the map, scroll or pinch to zoom, and fit it back with one button. Names can be hidden",
      "Hover a body for its details: landable, atmosphere, stations, biological and geological signals, distance and light right now. Hover an icon for the station",
      "Stations filter: choose in orbit, on the surface or a large landing pad",
      "Clicking a body opens its panel at once. Clicking empty space closes it and the map slides wider",
      "Phones held sideways get their own layout instead of overlapping panels",
      "The VIEW button, the Tutorial button and the time panel are equally tall again"] },
    { v: "v0.52", k: "major", d: "11 Oct 2026", t: [
      "Stations in orbit: Coriolis, Orbis, Ocellus, Dodec, outposts, asteroid bases, megaships and construction sites, each matched to the body it was reported at, with a simple 3D model beside it",
      "The system map shows stations, settlements and fleet carriers as small icons under each body. Hover an icon for its name. New Carriers filter",
      "The System panel lists the stations in orbit. A body's Signals tab lists its stations in orbit and on the surface",
      "An open System panel now pushes the system map to the side instead of squeezing it from the top",
      "The VIEW and Tutorial buttons are as tall as the time panel beside them",
      "New tagline: every orbit, every shadow, every eclipse"] },
    { v: "v0.51", k: "minor", d: "11 Oct 2026", t: [
      "The system map now draws the game's lines: one line through each star and its planets, the moons hanging below their planet, and brackets over bodies that circle each other, nested as in the game",
      "Each star's row names its star",
      "The VIEW switch shows both views at once. The one you are in is lit, the other is faded, and a frame slides between them",
      "The Tutorial button is smaller and sits level with the buttons next to it"] },
    { v: "v0.50", k: "major", d: "11 Oct 2026", t: [
      "New system map: every star with its planets in orbit order and the moons below, like the game's System Map. Asked for by our squadron, TRGE",
      "On the map, live: which bodies are in shadow now, when the shadow ends, and when the next eclipse starts. Buttons highlight landable bodies, signals, rings, stations and eclipses within a day",
      "The big VIEW button switches between the 3D orrery and the system map. Flat orbits moved into the View panel",
      "Search suggestions are much faster and are kept for a day. Large systems load with far less work on the server, and stay in the cache for an hour",
      "A clear message if the site ever reaches its host's free daily limit",
      "Strong graphics cards start at High quality. Without a graphics card the system map opens first",
      "The tutorial shows the system map and no longer stops if one frame fails"] },
    { v: "v0.49.4", k: "minor", d: "10 Oct 2026", t: ["The browser now runs only GRAVITAS's own code and the 3D library. This blocks a visitor-counting script that Cloudflare added by itself", "Privacy tab updated"] },
    { v: "v0.49.3", k: "major", d: "10 Oct 2026", t: ["The sky seen from a surface was the mirror image of the game. Found from moon 9 a and fixed", "Distances and eclipse times do not change", "How it works and Accuracy explain the finding"] },
    { v: "v0.49.2", k: "minor", d: "10 Oct 2026", t: ["A page opened during an update could stay without its styles. Fixed"] },
    { v: "v0.49.1", k: "minor", d: "10 Oct 2026", t: ["New Privacy tab: what GRAVITAS keeps, what it sends and to whom", "three.js is credited in the CMDR Hongark tab", "Requests to Spansh now name the site, so Spansh knows who to contact"] },
    { v: "v0.49", k: "minor", d: "10 Oct 2026", t: ["Typing in a text box no longer moves the map. Thanks to the first live report"] },
    { v: "v0.48", k: "minor", d: "10 Oct 2026", t: ["Online at its own address, hosted on Cloudflare", "GRAVITAS is free and without ads, now and later. The CMDR Hongark tab explains the plan for the first year"] },
    { v: "v0.47", k: "minor", d: "10 Oct 2026", t: ["How it works checked line by line against Curtis, Meeus and Gallardo. Every formula matched. References now give chapter and equation numbers",
      "The textbook rotation formula is shown first. The sign difference in Elite Dangerous is now stated openly, with how we found it",
      "New paragraphs on barycentres, on fixed two-body orbits, and on limb darkening in the starlight percentage",
      "Figure 2 shows the direction of motion"] },
    { v: "v0.46", k: "major", d: "10 Oct 2026", t: ["Public beta. Tested on 22 very different systems, from Sol and Colonia to Maia, Jackson's Lighthouse and Sagittarius A*",
      "Report a problem: describe what you saw, add in-game screenshots, and the report goes straight to the developers with a link to your exact view",
      "FPS counter next to the View button",
      "If the browser is not using the graphics card, quality drops to Low and a note explains how to turn hardware acceleration on",
      "Surface view: asteroid belts are hidden unless you switch them on, because the game shows them clearly only up close"] },
    { v: "v0.45", k: "minor", d: "3 Oct 2026", t: ["Moon pairs: orbit lines of two moons that circle each other now sit with their moons on the overview map, instead of floating above it",
      "Eclipse calendar shows the selected body's own family: a planet with its moons, a moon with its planet and sister moons, a star with its planets. A button shows every body",
      "Starlight readout names the body in front of a star when the star is partly covered"] },
    { v: "v0.44", k: "major", d: "3 Oct 2026", t: ["Axial tilt rule corrected after two new tests in the game. Planet 3 seen from moon 3 a showed the old rule was wrong for a barycentre inside another barycentre. The eclipse of moon 9 a by planet 9 confirmed the new rule within 2 minutes",
      "Surface view: a Default button puts height, spot and field of view back",
      "Shorter, simpler sentences across the site. Wide text is justified"] },
    { v: "v0.43", k: "minor", d: "3 Oct 2026", t: ["How it works: redrawn figures, references as superscripts and checked again, no more scroll bars around equations", "Each release is marked major or minor", "The Feedback tab is simply 'Feedback'"] },
    { v: "v0.42", k: "minor", d: "3 Oct 2026", t: ["'How it works' now explains the orbit and eclipse equations like a textbook, with figures and references", "Contact and Feedback merged into one tab", "Tutorial: the surface-view card waits until you have landed"] },
    { v: "v0.41", k: "minor", d: "3 Oct 2026", t: ["View from the surface now lands: the camera descends from orbit to the ground and levels out to the sky, and climbs back to orbit when you exit"] },
    { v: "v0.40", k: "major", d: "3 Oct 2026", t: ["Guided tour: the new Tutorial button warps you to the reference system and walks you through the map step by step"] },
    { v: "v0.39", k: "minor", d: "3 Oct 2026", t: ["'What's new' became 'About GRAVITAS', with new CMDR Hongark, Contact and Feedback tabs", "Fleet carrier models drawn at a quarter of their former size", "The site is now built from separate source parts into compact files, with search-engine information in the page"] },
    { v: "v0.38", k: "major", d: "3 Oct 2026", t: ["Axial tilt now leans the way the game shows: found from the rings of planets 7 and 8 and the eclipse of moon 2 a, and re-checked against every earlier test",
      "Eclipse calendar times are exact to the minute and no longer jump as the clock runs. An eclipse that passes midnight shows its end date. Your local time is shown too",
      "New 'How it works' tab: where the data comes from, the equations in plain words, and how we test against the game"] },
    { v: "v0.37", k: "minor", d: "2 Oct 2026", t: ["Eclipse labels give both moments: when the star's edge first reappears and when it is fully clear. During the partial phase the label shows the starlight percentage"] },
    { v: "v0.36", k: "minor", d: "2 Oct 2026", t: ["Rings seen almost exactly edge-on fade out with their real on-screen thickness (seen from moon 2 a, the rings of planet 2 vanish, as in the game)", "The unlit face of a ring is drawn darker", "Shadow guide lines are hidden in the surface view"] },
    { v: "v0.35", k: "minor", d: "2 Oct 2026", t: ["A body in shadow now says when the shadow ends (game time, UTC). The first prediction, for moon 2 a, was checked in the game"] },
    { v: "v0.34", k: "minor", d: "2 Oct 2026", t: ["This window: what's new, what's planned, and how accurate the map is",
      "Your view settings, sound on/off and volume are remembered in this browser. A button puts the view settings back to defaults",
      "Sound starts at half volume",
      "Search only opens a system whose name matches exactly. Anything else gets a list of suggestions instead of a jump"] },
    { v: "v0.33", k: "minor", d: "2 Oct 2026", t: ["Opens live: the clock follows real game time until you choose another speed or moment",
      "Surface view: a 'Your spot' slider, so the tilt of a ring or crescent can be matched to what you see in the game"] },
    { v: "v0.32", k: "minor", d: "2 Oct 2026", t: ["View menu checked option by option: hidden fleet carriers no longer leave their names behind, hidden rings no longer cast shadows, the shadow switch turns off every shadow, the true-tilt guide lines follow the grid switch"] },
    { v: "v0.31", k: "major", d: "2 Oct 2026", t: ["Surface view at true scale: stand on a body and look at the sky with real sizes and distances",
      "Fleet carriers from Spansh, with the body they were last reported at and when",
      "Rings seen edge-on show as a thin line, as in the game",
      "Clear notes on what is illustrative (surface patterns, spin angle) and what comes from the data"] },
    { v: "v0.30", k: "minor", d: "2 Oct 2026", t: ["Rings and spin axes point the way they do in the game (checked from the surface of a moon)", "A planet and its moons are drawn as one rigid system"] },
    { v: "v0.28 – v0.29", k: "major", d: "2 Oct 2026", t: ["True tilt view: real 3D directions of orbits. It is now the default", "In true tilt, light and shadows come from the star's real direction"] },
    { v: "v0.26 – v0.27", k: "major", d: "2 Oct 2026", t: ["Orbit positions checked against the game: distances in the navigation panel and angles in the system map orrery", "A built-in self-test repeats that check"] },
    { v: "v0.24 – v0.25", k: "minor", d: "2 Oct 2026", t: ["New spacing so bodies and rings never overlap. Overlapping labels make way for each other", "Materials chart with chemical symbols"] },
    { v: "v0.21 – v0.23", k: "minor", d: "2 Oct 2026", t: ["Phone layout", "Warp jump with countdown voice and sound effects when you search a system", "Built-in self-test page"] },
    { v: "v0.16 – v0.20", k: "minor", d: "1 – 2 Oct 2026", t: ["Powers, factions and system politics", "Share links (system, body, tab and moment)", "Graphics quality presets", "Space ambience sound"] },
    { v: "v0.09 – v0.15", k: "major", d: "1 Oct 2026", t: ["Body panel with charts: orbit, sky, signals, rings, habitable zone", "Eclipses and starlight, sky panorama and eclipse calendar", "Gravitational lensing around black holes"] },
    { v: "v0.03 – v0.08", k: "major", d: "1 Oct 2026", t: ["First prototype: a gravity-well map of any system, built live from Spansh data, with a game-time clock"] },
  ] },
];
