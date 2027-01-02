# GRAVITAS app changelog

Every version of the GRAVITAS Windows app, newest first. These are the same notes the app shows in its What's new window (English; the app also has them in German, Spanish, French, Portuguese and Russian). The website's history is in [../CHANGELOG.md](../CHANGELOG.md).

## 0.9.91
- Waypoints: scan a mining location in order. Start in the middle with the Rhino: every scan puts a green circle on the map by itself, the route shows where to scan next, and you read how much is done. It stays saved, so you can go on tomorrow. On the page map and on the in-game map.
- Waypoints: hold the right mouse button on a circle to move it, with Undo. The circle sizes are now 2, 5, 7 km and Custom, and Set the Circle to Here makes it as big as the way to its middle.
- In-game Waypoint Map: zoom in and out with two keys, and a third one gives the zoom back to GRAVITAS. Auto Zoom has a switch on the Waypoints page.
- Mining: the answer stands in short lines with a Copy button at every name. Compare the goods with one press, type your tonnes and see what the load brings. After a sale it says what one tonne gave, in credits and merits.
- Mining: for your rigs it says up to which distance this many still fit, and the map writes the metres between them.
- BGS Watch: fewer warnings, a shorter report, and no red line stays after the day is saved.

## 0.9.90
- BGS Watch: one press reads the pages and saves them by itself. It no longer asks again and again whether two names look alike.
- Mining: while you mine on a surface with Waypoints on, GRAVITAS saves the place by itself: the material, the tonnes, the rigs and the location's number. From Your Journals also says how many rigs you had together, and saves every place it knows with one press.
- Mining: see how many rigs fit in the area you drew, in up to five ways, with the distance you choose. The places stand on the page map and, numbered, on the in-game map. A screenshot from straight above can correct the edge you drove.
- Mining: the usual price stands beside the answer, a price that is far too high to last gets a warning, and the next best buyers are listed.
- Second Screen: the two computers find each other. Choose which one is which, compare the number, done. A guide with pictures shows each step.

## 0.9.89
- New: Mining, a page of its own for surface, laser and core mining. Give a system and it says in one sentence what to mine, where to sell it and for how much, with the systems around on a map, for credits or for your Powerplay power. The GRAVITAS Map shows what the bodies and rings of a system may hold.
- New: Second Screen. A second Windows computer or tablet with GRAVITAS shows the pages of your gaming PC over your home network: Logbook, Visits, Claims, Mining and the rest, and on its Live page the in-game panels. You can also change things from there, or switch that off. It is off until you pair the two on its page.
- Detailed Logbook: one page and one search box for everything. It finds every line of your Journals, also by a field name such as crimetier, and what you did a second ago. New readable pages: Statistics, Combat, Missions, Flight, Achievements, Merits and Credits.
- GRAVITAS Map: lines, rings, belts, stars and planet edges no longer tremble, on every quality level. The map opens faster, and its sharpness no longer jumps up and down on slower computers.
- Waypoints: draw a circle of any size around a place, or your own shape, on the page map and on the in-game map. Adding a place with a click on the map is back.
- Local Instance: when you join a group that already has players in it, their names are shown, and names go to the right players.
- BGS Watch: the Report page remembers its checkboxes and your faction name. Influence that seemed to jump up and down though nothing changed in the game is repaired, and the usual tick time with it.
- Claims and Bonds: Claims no longer stays on “reading Journal…”.
- GRAVITAS needs much less work after the start, most of all when you have years of Journals.

## 0.9.88
- New: Live in the Detailed Logbook. Switch Live on in the reading room and it follows the newest Journal while the game writes it, with the newest line on top, and moves on to the next Journal when the game starts one. The same Live button is in the library bar: a search then covers the newest Journal up to the last second, and the counts follow it within a second.
- Waypoints: the map now draws a Guardian site, Bear on Synuefe EU-Q c21-10 A 3: its buildings, the things that lie about and your parked ship. You see it on the in-game Waypoint Map and on the Waypoints page, in 2D and 3D, and the map zooms in on the nearest thing as you come close.
- Waypoints: Smooth Motion keeps up better while you slow down, and a click on an empty spot of the page map no longer adds a place.

## 0.9.86
- New: Local Instance warning sound. When a commander comes into your empty instance, a deep cinematic sound plays with “You are not alone”, also while the game is behind another window. On the Local Instance page you can pick one of ten sounds, set the volume from 0 to 100, test it or switch it off.
- Local Instance: no more warnings about your own wing in chained operations, or when GRAVITAS is opened while you are already in a wing. A commander who comes in while you are in a station menu, a map or on foot is now noticed at once.
- Waypoints: the compass now shows your descent angle, and while you fly the distance to a place is the straight line, not only the way along the ground. Smooth Motion now smooths your height too.
- Left menu: add separators between your Favourites to make groups of your own. Point between two buttons and click +, drag a line to move it, and remove it with × or the Delete key.
- Slingshot: the card no longer says “jump” for a stop your ship cannot reach in one jump. At a neutron star with such a stop, it names a system to target for the supercharged jump and copies it, and tells you how many jumps follow.

## 0.9.85
- New: Waypoints. Save places on planets and moons with their system, body, a note and a latitude and longitude. GRAVITAS shows where you are and which way each place lies, as windows over your game (a list, a compass and a Waypoint Map) and on the Waypoints page, which has a List tab and a Map tab. It only reads the game's Status.json and Journal and never writes to them.
- The Map tab shows your places and your trail on the body you are on, flat (2D) or as a tilted ground with a horizon and a globe (3D), with a quick switch between them. Click a place to see it and guide to it, click an empty spot to add a new one. Follow Me, Fit Places, Whole Body, North Up, Heading Up and a Trail switch are there too, and the Trail switch also hides the trail in the in-game map.
- Save Here stores your position with one key press. Save Here, Next Waypoint and Clear Target have shortcuts under Waypoint Shortcuts in Key Bindings, and the nearest place is guided by itself when you come close to a body (a switch turns this off).
- Smooth Motion: the game writes your position about once a second, so the compass and the map slide on an estimate between two readings. The estimate is never saved, and a switch shows the plain readings instead. A small step of your heading is now slid softly, and the in-game map waits a moment before it changes its zoom.
- Online Name Suggestions: the System and Body boxes offer names from your places, your Logbook and gravitasmap.com. Only the letters you type or the system name go out, and a switch turns the online part off.
- Local Instance: when several people join at the same moment, their names are now given in the order they arrived (right most of the time, but two names can swap), and Edit HUD has Always Show for the Local Instance window.

## 0.9.84
- Edit HUD has a new look: a drawer on the GRAVITAS menu with a tab for each group of windows (Combat, Thargoid, PVP / Debrief, Instance, Slingshot / Map, Side Panels). Choose a window by its name tag on the screen or in the list, switch it on or off, move it, and set its size, opacity, dark background and perspective. Show With and the time a short-lived window stays are there too and match the GRAVITAS menu.
- Every window has its own perspective slider, from flat (-1) through the game's own panel (0) to twice as far (+1). A side panel window with perspective switched off now stays flat.
- Edit HUD tells you why a window will not show in the game: a window whose mode is off has an amber line with a Turn On button, and a window that waits for something says when it comes. A mode you switch in the GRAVITAS menu shows there at once.
- Fixed: the in-game windows stayed hidden after you went to the game's menu and came back, also when GRAVITAS was started while the game was already running. Any music of the world now brings them back.
- Windows keep their place and a small gap stays between them. The System Map window no longer needs Combat Mode.
- The GRAVITAS menu has Instance and Slingshot tabs, Combat in four parts and shorter rows with a switch and a Settings button, and it is never larger than the game window.

## 0.9.83
- New: Slingshot, under Map. It plans neutron highway routes on your own PC, follows your jumps and keeps the next stop on your clipboard, so you just paste it into the galaxy map. It never presses a key in the game. A card over the game shows the next stop, the stars on the way where you can fuel up, a low fuel warning and how fast you are flying (light years and jumps an hour), and your route is drawn over the galaxy on the GRAVITAS MAP. It needs the list of neutron stars once (about 190 MB, from Spansh, thanks to Gareth Harper). The route is live: after every arrival it is looked at again with your fuel, jumps grow longer as the tank empties, and before you run dry a fuel star goes into the route. Names are offered as you type the destination.
- Every Slingshot route is timed: the clock starts when you leave, runs live on the card over the game and stops when you arrive. Then a share card with your time, route and jumps is saved to Pictures\GRAVITAS\Slingshot.
- Detailed Logbook: choose how far back it reads, from the last 7 days to everything. Your files are only read, as before.
- Home: the Logbook box is now the size of the Sync card below it, so its favourite star is easy to see.
- The app's windows no longer open the browser's right-click menu, and Ctrl+R, F5, Ctrl+P and Ctrl+F do nothing in them. Copy and paste in text boxes work as before.
- The English texts were proofread by CMDR War Khan, thank you: clearer wording in the app, the in-game windows and the reports, and buttons and headings now start each main word with a capital. Four sentences that were not accurate are fixed in every language: the map note and three BGS Watch tooltips.

## 0.9.82
- New: the Detailed Logbook, a second tab on the Logbook page. Press "Read all my Journal files" once and it becomes a library of every Journal file on this PC, plus any folder you add (a backup, for example). Just start typing: it finds your word in every Journal as you type and shows the month, the Journal file and the line where it was. Open any Journal as a list of lines with every field the game wrote, or compare two game versions.
- The Detailed Logbook only reads the Journal files, like the rest of the app. It keeps just a small list of the files in memory, writes nothing to disk and sends nothing anywhere. Nothing is read until you press the button, nothing runs while its tab is not shown, and "Close the library" clears it again.
- Elite Dangerous 4.5.0.0 (Law & Disorder): Targets by value shows values again (the game renamed the Bounty field), police and military ships no longer count as foes, and the Logbook shows the new crime lines with their fines and bounties.

## 0.9.81
- New: a new home screen. The modes are in groups (Map, Fight, On Foot, Intel, Sync), and the menu on the left has its own pages for Visits, Local Instance, the Logbook and Sync. On Foot and Waypoints are shown as planned.
- New: the Logbook. It shows what the game just wrote in its Journal, newest first, with an icon for every kind of event. Click a line to see all its details, or search them. The same event several times in a row shares one row (×37), so more of your session fits. Up to 300 rows are kept in memory only, and they are gone when the app closes. Lines from before GRAVITAS started show their day.
- Updates is now a tab in Settings. The update bar at the bottom of the window works as before.
- Map opens the GRAVITAS MAP at once, from the home screen and from the menu on the left. The settings of the System map over the game are behind the Overlay button on the Map card.
- Fixed: after closing the GRAVITAS MAP in its first seconds, the app window could not be clicked for a few seconds. The map window now runs apart from it, and what it saved is kept.
- The left menu has your Favourites under Modes: the star on a mode card or on the Logbook box puts its button there, and you drag the buttons into your own order. Sync now sits above Settings. The Map card is now called GRAVITAS MAP.
- Combat page tidied: Overview has only the Combat mode switch (the Thargoid one is on its own page) and the Quick actions in groups. Windows has short rows, each window's other settings open under Settings. Behaviour is in four groups.
- The Logbook has an on/off switch at the top of its page. Off, it keeps no new line, and it stays off the next time you start GRAVITAS.
- The S, M and L buttons under About make the left menu's icons and words smaller or bigger, and the menu remembers your size. S is the size it always had. While you drag a favourite, the others fade and a line shows where it will go.
- Hide or show the windows (on the Combat page, in the GRAVITAS menu and on its key) no longer hides Local Instance. Its windows stay as they are, in the lobby too.
- BGS Watch: the Tick tab now shows the range each system's tick usually falls in, in the order the ticks come during the day. It uses all your snapshots, not only the month shown, and learns how much each system's tick moves from day to day, so new snapshots usually narrow the range. The Time of day chart is gone: every system ticks at its own time, so one tick time for all of them did not fit.
- BGS Watch: the Faction map tab now has the same bar as the other tabs (search, month, Band, Compare with, View, Show), with the map's own controls as its second row. A change made there is seen in every tab. The search zooms the map in on the system, and its panel tells when a system is outside your Band.
- The window lists on the Thargoid, Debrief, PVP and Instance pages now look like Combat > Windows: each window has its switch and a Settings button that opens the rest.
- Thargoid page: Hunt history is a list of rows, dates follow the app's language, the windows note says how to open Edit HUD, and a button opens the recordings folder.
- Each mode page has its own Preview: it shows only the windows you turned on there, with made-up data, and turns no mode on. A preview lasts 10 seconds by default (was 3 minutes), set from 5 to 60.
- Fight history and PVP fights are lists of rows too, the same as Hunt history. Each window's Settings has its own Dark ground.
- PVP page: the fight files are one row with their folder button. In Compare each side has its own Clear, and the fights found in both sets are rows.
- Debrief now only shows the ship keys you press, live over the game. It keeps no record, and the report after a fight is gone. The What the log shows switch is on the PVP page now.
- On Foot page: one card with the mode's switch and what it does today. Local Instance page: one Always show switch for both windows, how to move them, and what it reads.
- BGS Watch, Setup tab: the BGS Watch switch comes first, the Reading boxes match the theme and line up, Show the population is a switch, and the Inara box shows its whole hint. Import from screenshots is also on the bar of every BGS tab now. Fixed: Export CSV no longer puts an extra invisible character before the first column name.
- Visits: switching the travel history off keeps what was kept, and the card shown then now has Forget travel history too. Forget deletes only GRAVITAS's own copy: the game's files, like your Journals, are only read, never changed or deleted. The distances in a stop's panel use your language's unit, and the page text describes the map.
- Visits: a Filters menu under the search box shows only the stops where one of 23 things happened, each with its icon and how often it happened on the page. Star up to 5 to keep them above the map. New: bodies you scanned, all bodies found, bodies mapped, bio samples, Codex entries, bounties, combat bonds, interdictions, deaths, and missions accepted or failed (counts only, no names). They come from the Journals still on your PC, which are read once more for this. A stop's panel shows an icon for each thing you did, and the page summary lists them all.
- Sync page: Stop sharing now asks for a second click, so one slip cannot end the pairing for every device. When the GRAVITAS server does not answer for a moment, your devices stay listed.
- Lighter on your PC: a page you are not looking at no longer works in the background, and the Key Bindings tab reads the game's key file only when you open it or change a key. Settings texts were corrected, and the empty Thargoid and On Foot key tabs are hidden until they have keys.

## 0.9.80
- Fixed: in Local Instance a player you invited to your wing showed as "In wing" before accepting. The game puts an invited player into the wing's network session at once, so the app now waits for the line that says the player really joined. The same for an invite you get: the one who invited you is in your wing when you accept.

## 0.9.79
- New: in Local Instance the ms is coloured. Green: good. Yellow: noticeable. Red: 500 ms or more, or packet loss above 2 %. Grey: the link has just started and is not settled yet, press Ctrl+L again a little later. Loss above 1 % is shown next to the ms.
- The colours are kind on purpose: a doubt counts for the better, they are not meant to keep anyone from playing together. Red uses Frontier's own limits from its support page Network Options & Configuration (ping above 500 ms is somewhat high, packet loss above 2 % is too high for online play). The other limits come from about 110 real Ctrl+L readings.

## 0.9.78
- New: Local Instance (the window that was LOOKOUT in 0.9.76) is back, off by default. It shows who is in your instance, with the ping the game measured. Press Ctrl+L in the game to refresh the ping.
- Local Instance shows no country and reads no address. People in an Operations lobby say "In lobby", people here say "In local". Names are matched by time and shown only when the match is certain, otherwise Player N.
- Fixed: BGS Watch, a long system name no longer runs into the bars of What changed. The Profiles pop-up stays fully inside the window.
- Fixed: Local Instance finds the game's Logs folder again when the app was started before the game, or when the game is not in the usual Steam folder. The app icon has no stray dot in its corner any more.

## 0.9.77
- LOOKOUT (added in 0.9.76) is taken out of this version for now. Your settings for it are kept in case it comes back.

## 0.9.76
- New: LOOKOUT, a small window over the game that shows who is in your instance and, in a lobby or an operation, your wing. It reads only the files the game writes itself (netLog, Journal and the bookmark files from Ctrl+L). Names are shown only when they are certain, otherwise Player 1, Player 2. Ping (ms) comes from a Ctrl+L bookmark. The country comes from a table inside the app, the address is not kept. Off by default, switch it on in the Modes page.
- New: Lookout in operations and lobbies: your wing stays in the list (In transit, In wing) without a countdown while you jump or drop, and strangers at a station are hidden while you are in a lobby. An Always show switch keeps it up in menus and maps.
- Lookout never writes to the game's files, reads no game memory and sends nothing over the network.

## 0.9.71
- Fixed: the Spansh and Inara links in the Faction map panel now open in your default browser (they were blocked). Spansh opens the system's page on its Factions section.
- Fixed: the two Inara commander links on the About page now open, and the thanks list is tidy (names stay on one line).
- Faction map: a fleet carrier in the system panel shows its own name (for example [TRGE] ZULUMKAR) with its call sign, when Spansh has the name.

## 0.9.70
- Faction map: next to the system name a button copies the name, and links open the system on Spansh or Inara (you choose).
- Start-up: the GRAVITAS logo shows while the window loads, and the window starts dark instead of white.
- Start with Windows is removed (the app no longer adds itself to Windows start-up, and removes an entry made by an older version).
- Debrief: the report of each fight now stays in memory only and is not saved to a file.
- Fixed: after changing the language, the Journal card could show a raw key (journal.empty) instead of its text.

## 0.9.69
- Light on the PC: when the window is in the tray, minimised or under the game, its page is paused and the browser keeps little memory (in our test about 85 MB instead of about 460 MB, and almost no processor).
- Light on the PC: the System map picture window closes when the card is not on the screen, and the overlay loop rests while nothing on the screen changes.
- The app now opens maximised.
- Windows 10: quitting the app now removes its tray icon (a dead icon could stay until the mouse passed over it).
- Faction map: the map fits the window, so Sagittarius A* and Colonia are never below the visible part (they seemed to disappear after Turn 180°).
- Faction map: each station and settlement now shows its body (an orbital station or carrier shows the nearest body, marked with ≈). Open groups stay open when you move the map.
- About: Developed by CMDR Hongark, CMDR Cyanidex and Claude, an AI by Anthropic, with links to the two Inara pages.

## 0.9.68
- Faction map: in the system panel your own faction's influence now comes from your screenshots (it showed Spansh's older number). The others still come from Spansh, with a short note that the sum may not be 100.
- Faction map: the system panel is a drawer that slides over the map, so the map keeps its size.
- Faction map: Sagittarius A* and Colonia are shown at the edge, in their real direction and distance from the centre system. A new Turn 180° button turns the map (shared with the Visits map).
- Faction map: a 500 ly ring, an Extra ring box (type 600 or any distance), and a search box: type a system name, press Enter, the map zooms in and opens its panel.
- Faction map: tidier panel (the your faction tag, the faction groups).

## 0.9.67
- Faction map: opening a system no longer zooms the map out. The zoom stays as you set it.
- Faction map: click empty space to close the side panel.
- Faction map: stations and settlements are grouped under their faction and open with a click. Fleet carriers are shown in one group of their own.
- BGS Watch: an old file you import (for example with 77 systems) stays complete when the list of your systems has grown since.

## 0.9.66
- BGS Watch, fixed: saving a snapshot failed with 'invalid type: null, expected a boolean' as soon as one system in the list had no star (for example a newly added system).
- BGS Watch handles big squadrons: up to 600 screenshots per scan, 500 pages and 5000 systems per snapshot (it was 64, 20 and 500), and the population call covers up to 5000 systems.
- New Faction map tab (between Report and Edit): only your squadron's systems as a network around a centre system you choose, at their real distance in light years. Balloon size is the influence from your screenshots, green is up, red is down. Click a system for its controller, state, population, factions, stations and settlements, and the change in points and percent. Positions come from Spansh (names only go out).
- Monthly pages: every month is its own page with arrows, the newest month opens first. The last reading of the month before is kept as the first column, so the first reading of a new month can still be compared.
- The Edit table now shows the newest snapshot on the left, older ones pile up to the right.
- The two readings that are compared are shown in two colours (blue is the earlier one, pink the newest) in the bar and on the charts. Green, red and yellow keep their meaning.
- Fewer rows to check: systems of your last saved snapshot count as known names, and a new button saves the unsure rows as read (they stay marked as not looked at in the Edit table).

## 0.9.62
- Rebuilt. Nothing changes for you: same features as 0.9.61.

## 0.9.61
- BGS WATCH: the time of every snapshot is now the time you took the screenshots, and nothing else. The game's "LAST UPDATED" text on the page is wrong, so it is no longer read and no longer used anywhere. Snapshots are put in order by that time (before, two checks with the same data time could swap places, a later check landing before an earlier one), and the tick estimate is built on those times. Your saved snapshots are moved to their screenshot times by themselves, once.

## 0.9.60
- BGS WATCH: the Band boxes now work in every tab (before, only the Attention tab read them). The Overview colours are back (0.9.59 had lost them by mistake). New: type a system in the search box and it is lit in Attention, Changes, Overview, Trends and Tick, so you no longer look for it among 77.

## 0.9.59
- BGS WATCH: every change shows now, however small. The Changes tab lists even +0.1, and the Overview colours it (grey only means no change). The Band, Minor and Tick boxes take a point or a comma (62.5 or 62,5), and a wrong value goes back to the saved one and tells you why, so the Band no longer snaps back by itself.

## 0.9.58
- The System map panel over the game now draws every planet and star as a shaded disc instead of a picture. Before, the pictures could turn empty after a while and the bodies disappeared. Textures stay in the normal GRAVITAS MAP window.

## 0.9.57
- The System map over the game now shows a small legend under the map with the keys that move it (pan, zoom, fit), exactly the keys you set. Fixed: a planet or star picture that the graphics card lost could show as an empty, ghost-like body on the System map. The map now keeps its normal shaded disc instead.

## 0.9.56
- SYSTEM MAP OVER THE GAME can now sit on any game panel, like the Combat windows. On the Map page and in the GRAVITAS menu, the new card 'Where the System map shows' has Shows with, Perspective, Colour and Default position. The GRAVITAS MAP window no longer says 'stopped unexpectedly' after the app closed it or updated it.

## 0.9.55
- BGS WATCH now shows two times clearly. 'Data' is the time the numbers are really from (the game's panel is a few minutes old, and the charts and the tick estimate use this time). 'Checked' is when YOU took the screenshots, on your clock. The top bar says both, and every tooltip, table and list of snapshots adds 'checked' next to the data time, so you can always find the snapshot you added at 17:03.

## 0.9.54
- The Visits map now opens with the Galactic core UP, like most community maps (Colonia up-left, Sol below the core). The new Rotate button next to Tilt turns the whole map by 180 degrees to the game's own Galaxy Map view and back, and GRAVITAS remembers your choice.

## 0.9.53
- BGS WATCH no longer says 'This snapshot was already saved' for new screenshots. The game reuses file names, and players delete or rename their pictures, so the app now decides by the time the screenshots were written, never by their names: the same names an hour later are a new snapshot. The bar shows when you last checked (Checked ...). In the GRAVITAS menu over the game, Import from screenshots now tells you the values are waiting in the GRAVITAS window, with a button that opens the window on the BGS page with the table already filled.

## 0.9.52
- BGS WATCH now remembers what you left. The Band edges, Compare with, View, Show and the sorting and filters of every tab come back as you set them, and a new band such as 70 to 80 is no longer pulled back to 50 (both edges are saved together). Next to every system you now see (Pop: number), its population from Spansh. The app asks Spansh only for the system names of your newest snapshot, at most every 6 hours, and the switch in the BGS Setup turns it off completely.

## 0.9.51
- BGS WATCH reads your screenshots whatever the colour, gamma or brightness of your screen. The reader no longer depends on the default HUD colour: it works from the brightness of the picture, so a recoloured HUD, a very dark or very bright screen all read the same. The home system row (its name, SYSTEM OF ORIGIN and the little house) no longer breaks the name, and a name that cannot be read at all gets the one system that is still missing from the list, marked for you to look at.
- A value the reader doubts whose runner-up reading equals the same system's value in your last snapshot now becomes that value (still marked), because values rarely change between two snapshots. All times are on your PC's clock first with UTC in brackets, the Tick tab has vertical date labels, a legend, a how-to-read note and a Show all button, compare can use 6, 12, 18 or 24 hours, Save picture writes the PNG into your Documents folder and tells you where, and the search box opens a system with Enter or Tab.

## 0.9.50
- BGS WATCH has a Tick tab. For every system it shows the range of the day in which that system ticks, worked out from your own snapshots: each time a system's value changed between two readings, its tick fell inside that window, and the windows of several days are laid over each other so the range narrows as you take more snapshots. Systems are listed surest first, in UTC with your local time next to it. It is a range, not an exact time: the game's panels can be up to 12 hours late, and a tick that changes nothing cannot be seen.

## 0.9.49
- BGS WATCH guesses names like a person would. If a name was read with one wrong letter, a stray dash or space, or a 0 as the letter O, it is matched to the one known system it is closest to and counted as sure, with no "please look". It only asks when there is no single closest name, or when two rows want the same name. Tested on real 1080p, 2K and 4K pages: every row read right and none was marked for a look.

## 0.9.48
- BGS WATCH, three small things. A name the reader matched to your faction's list no longer says "please look" when it is trusted: it reads "Matched to a known name". When every value equals the last saved snapshot, Save asks "Nothing changed since the last saved snapshot. Save it anyway?" so you do not store the same reading twice. The compare setting has a new choice, "the end of yesterday" (the last reading before 00:00 UTC), next to the previous snapshot, 24 hours and 7 days.

## 0.9.47
- BGS WATCH reads other screens with far fewer doubts. It was too cautious: on pages it had never seen, including real 4K (3840x2160), it read every value and name right, yet marked most rows to check. Now a row is marked only when there is a real reason. A look-alike digit (6, 8, 9, 0, 3, 5) is cleared when the list order or the same system's last value agrees. Names with a 0 read as the letter O or a lost hyphen now snap to the one known name. A name that has a twin differing by one look-alike digit is still marked when the reading was not clear.

## 0.9.46
- BGS WATCH fixes. Clicking Looks right no longer throws you back to the top of the list: the page and the table keep their place. A page number the reader confused (a 6 read as 8, so one page looked taken twice and another missing) is now repaired by putting the pages in order by their values, so no page is dropped. The View switch has an Automatic setting, now the default: every snapshot is its own column while your data is under 10 days old, then one column per day.

## 0.9.45
- BGS WATCH: a daily view. A new View switch next to the filters: Daily shows one column per UTC day with the last snapshot of that day, Every snapshot shows each one. Every snapshot stays saved. In the daily view each cell's tip lists the changes inside that day with the two readings between which each one happened, so the tick can still be followed.

## 0.9.44
- BGS WATCH layout fixes. Charts keep their natural size, so the text no longer grows on a wide window. The dates on the Overview are written upright, the three groups in Attention line up their columns, the report no longer prints a long number for the minor change, Save looks off when nothing changed, the inputs in Setup have the same height, and the Trends title no longer says 1 days.

## 0.9.43
- BGS WATCH, your chosen charts. Attention shows three groups (below your range, close to an edge, above your range) with the reason for each system. Changes shows diverging bars: red fell, green rose. Overview is a heat map of the change per snapshot, so a tick shows as a whole column lighting up. Trends are small multiples, Squad counts the systems below, inside and above your range over time. Every mark has a tip with the time to the minute, and each system's last change is shown as the two readings it happened between. A search box at the top opens any system. The comparison now defaults to about 24 hours. New Edit tab: a spreadsheet of every snapshot (columns A, B, C, rows 0, 1, 2) where you correct a value, a time, or delete a snapshot, and all charts update at once. Setup is the last tab and is arranged in the order you need it.

## 0.9.42
- BGS WATCH wording now follows the community guide to the Background Simulation. Your band is called your target range and is never presented as a game rule (the game has no safe range: a faction under 2.5 % starts a retreat and above 75 % may start an expansion). A low value means control is easier to lose, a high value is above your range, and a system at 75 or more now says that an expansion may start. The report says BOOST FIRST and ABOVE YOUR RANGE, the Defend tab is called Attention, and the tick notes say that each system ticks at its own time and the game's panels can show it up to 12 hours late.

## 0.9.41
- BGS WATCH, a calmer page. One slim bar stays at the top with the tabs and three filters, and the data starts on the first screen. Six tabs: Setup, Defend (the systems to act on first, with the reason for each, and a system that is falling counts as much as one that is already low), Changes (what moved by a point or more, before and after), Overview (all systems over time), Trends and Report. Every chart title now states what it shows. Import CSV takes several files at once and reads plurals right.

## 0.9.40
- Fix on the BGS page: the Setup panel stayed visible under every tab, so you had to scroll far down to reach the charts. Each tab now shows only its own content.

## 0.9.39
- BGS WATCH: Import CSV reads a CSV that Export CSV wrote (for example from a friend who read the screenshots on his PC). Each snapshot is placed at the time it was read, after a summary you confirm, and rows the sender did not check stay marked. The button that reads the screenshots is now at the top of Setup and is called Import from screenshots. The Inara box takes the whole page address or just the number and shows no example number.

## 0.9.38
- BGS WATCH (new, preview, off by default). Take the pages of your faction's system list in the game with F10 and GRAVITAS reads the influence values from the pictures (it only reads them, nothing is written to the game's folders and nothing is sent anywhere). You confirm doubtful cells with one click, and your confirmed snapshots become charts: what to defend, what is too high, how fast systems move, a tick estimate and a report you can paste into Discord. The system names are checked against a list you load once from the CSV file of your faction's Inara page. KEYS: Custom keys are now set by pressing the keys in a small window. Key Bindings moved into Settings, and every mode page has a Key Bindings button. New jobs: Show claims (the total on the screen for a few seconds) and Restore claims (takes back every Claims reset and works Claims out again from your Journals). THEMES: Settings has an Appearance card with the game's orange and other colour themes, or any colour you pick. EDIT HUD: fixes against the page hanging when windows overlap (the bars lie above the boxes, the menu stays above the editor, and Edit HUD closes itself if the editor stops answering).

## 0.9.37
- Fixes from a first test on Windows 10. CLAIMS: combat bonds now follow the Claims reset like bounties do (a bond could come back after a reset and added money the game's own Claims panel did not show), and a bond redeemed under another spelling of the faction is cleared too. KEYS: Custom now reads the real key press (click the field and press the keys, it is applied at once), and the page no longer takes the box away while you choose. WINDOWS: when two windows overlap in Edit HUD the smaller one lies on top, so the one underneath can be moved; the grey STANDBY chip is gone; the Combat Mode card and the PVP chip no longer sit under the status chip; Preview turns itself off after 3 minutes; the menu cannot stay half open any more (it kept every window on made-up data); the Profiles pop-up stays inside a narrow window. MORE: Default position now resets a window completely (place, colour, size, opacity, panel). Windows can be sent to the front or back of each other in Edit HUD, and windows that share a place are spread apart while you edit. Edit HUD shows a small EDIT HUD tag while it uses made-up data and ends by itself. Claims: the reset time is saved twice and logged, older Journals are read in file name order, Undo goes back one reset and asks first, and bounties earned in a wing after a death keep their wing bonus estimate. The map window starts dark instead of white and now slows down whenever it is not the window in front (before, a fast clock or a slow load could keep it busy next to the game).

## 0.9.36
- The Visits map now faces the same way as the game's Galaxy Map. It was a mirror image before: Colonia sat on the left, and in the game it is on the right of Sagittarius A*. Your stops, the route, the three landmarks and the faint dust of older years all follow the corrected direction. The soft spiral behind the map is decoration only, and the page now says so (Spiral: illustration, not a star map).

## 0.9.35
- Fix: the GRAVITAS MAP window said "Waiting for the game…" while the game was running, when you had stayed in one system for a long time. The map found your position only in the newest part of the Journal, and after a long session without a jump that part held no position. GRAVITAS now also looks further back in the Journal (read only, as always) for your last position, so the map follows you right away.

## 0.9.34
- Visits now works like an archive, so even a history of hundreds of thousands of jumps stays light and fast. GRAVITAS keeps only a small index of your whole history in memory and loads the last 12 months in detail. Click an older month or year on the timeline and just that period is loaded, and it is dropped again when you open another one. The timeline shows your whole history, there is a new Year page, older travels appear as faint dust on the map, and the search finds where you sold or bought something across all your years. A very large archive reads in a few seconds the first time, newest months first, and a new jump in the game updates in an instant. GRAVITAS still only reads your Journal files and never changes them.

## 0.9.33
- Visits is smoother. While your Journals are read for the first time you now see a loading screen with a progress bar, instead of a short "no visits" message. The "last N visits" box takes any number, including 10, 20 and 30. The map keys now follow the usual game layout: W A S D move the map, Q and E zoom, F fits the view, R replays, T tilts, X switches reduced effects and C shows or hides the panel. The details panel opens when you click a stop and closes when you click empty space, and from the summary a Back button takes you to the stop you were looking at.
- Show on the map now keeps the system you picked even when Sync is on. The map still tells you where your ship is and offers a Go button, and it follows your ship again when you press it.

## 0.9.32
- Visits is now a travel diary on a galaxy map. Your route is drawn through the real star positions with glowing lines. Old stops gather into numbered groups so even a very long history stays smooth, and you can page back by session, day, week or month, or ask for your last N visits. Click a stop to see what you did there, or search for where you last sold or bought something. GRAVITAS keeps this history on your PC only (never sent) and you can switch it off or forget it at any time.
- New in About: Send feedback, a form for a problem, an idea or a question, with up to 3 screenshots and an optional diagnostic report. Nothing is sent until you press Send. Settings gained Start with Windows, tray choices, a settings file you can save and load on another PC, and the folders where your data lives. The history lists are taller, the Tests page is gone, and the installer file has the GRAVITAS icon.

## 0.9.31
- The installer now takes care of the Microsoft WebView2 Runtime that GRAVITAS needs. Microsoft's small WebView2 installer travels inside the GRAVITAS installer and runs by itself when a PC does not have WebView2 yet, so nobody has to install it first. If GRAVITAS ever starts without a usable WebView2, it shows one clear message in your language (English when your language is not one of GRAVITAS's six) with a button to open Microsoft's download page, instead of a hard error. The installer's own texts follow your Windows language too.

## 0.9.30
- Free look over an open game panel no longer brings your windows back. When you opened a cockpit panel (for example the left panel with 1) and then used the free look key over it, the GRAVITAS windows appeared again on top of the panel. They now stay hidden for as long as the panel is open, and come back when you close it.

## 0.9.29
- The fight numbers now agree. The Last fight card shows the same credits as the Combat report (the bounties plus the estimated wing bonus), where before one card left the bonus out. And the game sometimes writes the same bounty line twice: GRAVITAS now counts it once (before, such a kill counted twice in kills, credits and Claims). The wing bonus stays an estimate of 7.5 % on what you earn in a wing: checked against the game's own Claims panel it was within a few credits in most fights, and 0.14 % high in one operation.

## 0.9.28
- Clear the Last fight report with a key. Ctrl+Shift+F6 clears the report at once (change it on the Keys page or use the button in the GRAVITAS menu); your Past combats stay untouched, and the report says which key clears it. The hints at the bottom of the windows now show the keys you really set, and no key text at all for a job that has no key (before, they always showed fixed Ctrl+Shift+F-keys, even when nothing was set).
- Tidier settings: every dropdown, switch and button of the same kind now has the same size and lines up on its right edge, on every page and in the in-game menu. The Key Bindings rows keep their place when you pick Custom, and the Updates page is as wide as the others.

## 0.9.27
- The Combat report now explains Claims. The report counts only that fight, while Claims hold every bounty you have not cashed in yet. When Claims hold more, the report adds one line with the exact amount from before the fight, so the two numbers can be read side by side. There is a switch for it in the Claims card (on by default).

## 0.9.26
- Link a browser with a short code. In the Phones and tablets block, Link a browser shows a code for two minutes: type it on gravitasmap.com (Devices, Link with the GRAVITAS app) and that page shows and manages the same list of devices as the app. The version label now says Beta, the About page fits the other pages and its Frontier and Claude names are links, and a few labels and gaps are tidier.

## 0.9.25
- Phones and tablets are now managed in one place. The Modes page has a Phones and tablets block: who follows, whether they are awake, and a Remove button for each, plus Stop sharing. The same list is in the map window and in the browser (Open in browser), and a change made in one place shows in the others within seconds. The pairing now belongs to the app, so it survives closing the map window.
- A tidier look: a redesigned About page (with the TRGE squadron emblem), a better place for the Open the GRAVITAS MAP button, one clean layout for every window setting (On, Perspective, Colour, Default position), no Preview tag on Combat, Thargoid and Debrief, and the Debrief history tab is gone.

## 0.9.24
- Licences complete. The licence list that comes with the app (Licences button in About) now has the full text for every one of the open-source libraries it uses, including eight that were missing before. Nothing else changed.

## 0.9.23
- Safer and easier to look after. The Journal lines handed to the map window no longer carry your commander ID, credits or loan, and player chat text is not passed on. Links the map page opens in your browser are limited to a short list. Updates are saved in a private folder and checked again right before they run, and an older update file can no longer replace a newer one. Problems the app can see in the game's files (a field that changed, a track it does not know) are now noticed: a calm note on the Modes page, and About has a Copy diagnostic report button for bug reports (nothing is sent, you copy it yourself) and a Licences button.
- Also: a damaged Status.json no longer hides every window, the game's newest key bindings file is used, pairing a phone is safer, and a few layout details (the bottom bar in narrow windows, the menu tabs and buttons) are tidier.

## 0.9.22
- Stronger and steadier. A big Journal (30 MB and more) is now read in pieces in well under a second instead of stalling the app at start. If one of the app's own files (settings, Past combats, Hunts, Debriefs) ever cannot be read, it is kept as a .bad copy and the backup copy is used: nothing is wiped any more, and files are written in one safe step. A panic inside one part of the app is written to the log and that part starts again instead of dying silently. Hand-edited profile colours, huge or broken PVP files, oversized files and a wrong update download can no longer crash or freeze it.
- Lighter at rest: hidden windows (the menu, the editor, the app in the tray) really stop polling, the app window asks less often when you are in the game, settings sliders are saved when you stop moving them, and the Thargoid recordings and the log no longer grow for ever.

## 0.9.21
- The GRAVITAS MAP's Sync is lighter and safer: it no longer sends everything again every minute, it keeps only the newest lines for a page that reloads, starts again cleanly after a long gap, skips a half-written Status.json, looks for a new Journal every 10 s instead of every second, and the window opens only our own site (a link to another place opens in your browser).
- Clearer wording: the Visits and On-foot tabs say they are planned, the Updates page no longer repeats its title, the System map card says Edit HUD is in the GRAVITAS menu over the game, and some translations were corrected (orrery in German and Russian, On-foot history, PVP, Debrief).
- New: the Visits tab on the Map page lists the systems you jumped to, newest first, read from your Journal each time it opens (nothing is stored). Pick one and it opens in the GRAVITAS MAP.

## 0.9.19
- The GRAVITAS MAP now belongs to the app. Map, Collisions, Sonification and Lenses are marked Ready and open in the GRAVITAS MAP window (a button on the Map page and in the in-game menu). The map follows your jumps by itself: the app reads your Journal and hands it to the window, so there is no folder to choose and nothing to confirm each time. Nothing is uploaded.
- New: the Sync with the game card on the Modes page, Updates has its own place in the side bar, and About now thanks the people and projects behind GRAVITAS and lists the tools we support. Sub-tabs have clearer names (Visits, Fight history, Hunt history), the main buttons have colours of their own, and the Map page no longer says Planned.

## 0.9.17
- PVP mode: the new Compare tab. Load your fight files and the other commander's: GRAVITAS finds the fights that are the same fight, puts the two PCs' clocks together (a death and a kill are one moment, and an interdiction both wrote; else the clocks as they are, with a slider to move one side) and shows both fights on one timeline: shields, hull steps, attacks, heat, Flight Assist, what each scan showed of the other, deaths, and the two ship builds side by side. With Observations switched on it adds up to four plain facts. Files are only read, never sent.

## 0.9.16
- New mode: PVP (off until you switch it on). Each fight with another commander is saved as a file on your computer: XXX_vs_YYY_fight_N.gravitas, with what the game wrote about you (attacks, shields, hull steps, Flight Assist, heat, the ships you locked, your ship's build if you allow it). It holds no keys and no mouse data and no commander ID. You send the file to the other commander yourself. The PVP page lists your fights with a timeline. Next version: load your friend's file and read the two fights together.

## 0.9.15
- New mode: Debrief (off until you switch it on). A small window shows the ship keys you press while you fly (a tap flashes, a hold counts the seconds) with the game's action name first and your key in brackets, Flight Assist, and the mouse's direction. After each fight a report shows a timeline: shields, hull steps, attacks, heat, kills, the ship you locked, Flight Assist, your keys and the mouse. Only the keys the game binds to ship actions are followed, and only while you are in your ship with the game in front. Everything stays on your computer.

## 0.9.14
- Fix: after you dock, the Targets by value list is cleared. A ship you scanned in a fight but did not kill no longer stays on the card for 10 minutes.

## 0.9.13
- The Xeno Hunt report now compares the hunt with your other hunts: its time against your average, bonds per hour, the time since your last hunt, and a short summary of the session. It also names the build you flew (read from the Journal, nothing to type in) and shows your average on that build, plus your total overheating time.

## 0.9.12
- The Xeno Hunt report now shows your hull as a range (for example 40-60 %, marked as an estimate). The game writes the hull only in 20 % steps, and 12 of 12 real hunts fell inside the range. No step at all means 80-100 %. Attacks are counted as waves, not as Journal lines.

## 0.9.11
- The Xeno Hunt report no longer shows a hull number when the game wrote no hull step (it only writes one every 20 %). It says no step instead, and a new Damage taken block lists the attacks received and the heat damage events the Journal counted.

## 0.9.10
- The Xeno Hunt report no longer claims a lowest hull it cannot know. The game writes the hull only in 20 % steps and not at all for heat damage, so the tile now says Last hull with max in front after heat damage, and the timeline notes it.

## 0.9.9
- The modes switch by themselves. A small card at the top says Combat Mode On in a ship fight, Thargoid Mode On in a Xeno Hunt and On Foot Mode On when you leave the ship. All three are on by default. The switches in Modes only turn one off completely.
- A Xeno Hunt no longer shows a Combat report with 0 kills. The Xeno Hunt report shows instead, and the hunt goes to Past Thargoid with the system, the kills named by bond (Cyclops, Scout...) and the overheating time.
- Past Thargoid and Past combats refresh by themselves while they are open.
- Fixed: after a settings reset the Combat mode started off and no window showed.

## 0.9.7
- Your settings, Past combats and Past Thargoid now get a second copy in %LOCALAPPDATA%\GRAVITAS-backup, outside the app's folders, so an uninstall or a repair does not take them with it. A lost file comes back by itself at the next start.
- A blocked update now says so and what to do, instead of "Could not check".
- Build changes. The app is being prepared for code signing.

## 0.9.6
- Past Thargoid keeps your Xeno Hunts: system, what you killed (Scout, Cyclops, Orthrus, Basilisk, Medusa or Hydra, named by the bond), time, bonds and the full report. Copy for Discord and Show in the game work there too.
- Thargoid fights no longer land in Past combats with 0 kills.
- Star your best fights: a star button in Past combats and Past Thargoid. Starred ones stay on top and are never removed when the list is full.
- Overheating time: the Thargoid card shows how long the ship was really overheating, and the report lists each stretch.

## 0.9.5
- Xeno Hunt ends at the last kill: a Cyclops hunt ends the moment the Cyclops dies, a scout hunt when the last scout the signal promised is down (threat 3 = 2 scouts, threat 4 = 4 scouts). The report shows at once instead of about a minute later.
- The Thargoid card shows scout kills as 2/4 while the signal's promise is known.
- Fixed: when the game played its Exploration music right at the drop, the signal's threat level was lost and the card showed no threat.

## 0.9.4
- The Shutdown Field warning window is gone: the game gives no sign before a shutdown, and you feel it anyway.
- The Thargoid page is tidied: the two Xeno Hunt windows show by themselves while Thargoids are about, the page text says what is shown and what the game does not write, and the recording folder path is fixed.

## 0.9.3
- The three Xeno Hunt windows (Thargoid card, Xeno Hunt report, Shutdown Field warning) moved from the Combat page to the Thargoid page, in the app and in the GRAVITAS menu. Their settings stay as they were.

## 0.9.2
- Xeno Hunt: three new windows for Thargoid fights. The Thargoid card takes the place of Targets by value while Thargoids are about: threat level and likely enemy, time, kills and bonds, attacks, shutdowns, heat, your hull steps.
- Xeno Hunt report: when the hunt ends, a report shows for a minute: kills by type, timeline, lowest hull, salvage.
- Shutdown Field warning, at the very top: a hint to have the Shutdown Field Neutraliser ready in an Interceptor fight, and a red alert the moment your systems are shut down.
- The game writes no Thargoid hull, shield or hearts, so none are shown. Windows are in the Windows list and can be moved in Edit HUD.

## 0.9.1
- The System map follows the keys much faster: its picture is drawn about 8 times quicker.
- Size, opacity and dark ground in Edit HUD are now each window's own. "Same as all windows" puts a window back on the shared settings.
- The map's width and height sliders move the card live, without rebuilding it.
- Open the map window closes the menu and opens the site big, in front.

## 0.9.0
- NEW: the System map as a window over the game, like the Bounty counter. It shows the map of the system you are in, at the top of the screen by default, with the same eased perspective, Edit HUD and profiles. Switch it on in the Windows list (System map) or on the Map page.
- Move and zoom the map with Ctrl+Shift and the number pad (8 up, 4 left, 5 down, 6 right, + and - zoom, 0 the whole system). Every key can be changed on Key Bindings, Map tab.
- The Map page can also open the whole site in a window of its own.

## 0.8.5
- The windows hide while the game's own menu (Esc, Options) is open. It follows the "Hide in maps" switch.
- GRAVITAS reads the game's free look binding again every 3 seconds, so changing it between Toggle and Hold in the game works without a restart.
- The Wing bonus tip says it counts only if your squadron has the perk.

## 0.8.4
- Every control in the app and in the GRAVITAS menu now has a short hover tip that says what it does.

## 0.8.3
- The Thargoid recording writes a status line only when something changed (plus one every 2 s), so a fight's file is about 40 times smaller.

## 0.8.2
- While a Thargoid recording runs, GRAVITAS looks at the status file every 15 ms, as it does with the Journal (the game itself writes it about once a second).

## 0.8.1
- Thargoid recorder: while Thargoids are about, GRAVITAS records what the game's status file shows and the Journal events that matter into a file on your computer, so shutdowns, shields and hull steps can be studied. Never sent anywhere.

## 0.8.0
- Claims now include your combat bonds, as the game's own Claims panel does (a Thargoid Hydra bond, scout bonds and so on), with the 7.5 % wing estimate. Bonds are never lost, not even when your ship is destroyed. A switch under Claims turns it off.
- Closing the menu (key, X or Esc) turns Edit HUD off, so it opens clean next time.
- The windows list is tidier: each window has its own block, where it shows is grouped (Main view, Left, Comms, Role, Right panel), the arrow buttons are gone (drag in Edit HUD instead) and Reset is now Default position.
- Free look: after the game window was away or the menu was open, free look is taken as off again, so the windows no longer end up the wrong way round.

## 0.7.9
- Fix: grabbing a window straight after dropping it no longer sends the dashed box back to where it was before. Each grab starts exactly where you dropped, and the window lands where the box is dropped.

## 0.7.8
- Fix: grabbing a window again right after dropping it, the dashed box now starts where you dropped it (the game window is repainted a moment later).
- The editor button now names the state (Locked or Unlocked) instead of the action, which read the wrong way round.

## 0.7.7
- Fix: moving a window a second time, the dashed box now starts where the window is, not where it was before the first move.

## 0.7.6
- The menu key is Ctrl+Shift+K only (G got in the game's way). A saved G becomes K. You can still set your own key under Key Bindings.
- When the menu opens, the mouse cursor is brought to the middle of it, so it is never lost.
- The editor guides never stay on screen: they show only while the menu and Edit HUD are open, and the menu closes by itself when you switch to another program.
- Dragging a window now moves only the dashed box, and the window takes its place when you let go (smooth, no cost while dragging).

## 0.7.5
- Fix: Edit HUD froze the app (GRAVITAS stopped responding). The editor layer is now built safely.
- Fix: the Perspective switch no longer breaks the window rows in the Combat tab.

## 0.7.4
- Fix: the Profiles pop-up now opens in front of everything and is solid.

## 0.7.3
- Profiles: one button next to the game status on the Modes page. Pick your ship from the list (no typing), save your window settings for it, load or delete saved ones.
- The About text on the Modes page is wider and justified, and names its maker.

## 0.7.2
- Updates no longer open any command window: the installer is started directly, silently, and the app comes back by itself.
- Windows snap to the screen's edge guides and the centre line when you drop them.
- Each window has its own dark ground level in the editor's settings.
- The menu can be folded to its title bar with the new button.
- Profiles are now also on the Modes page and in the menu's first tab.

## 0.7.1
- Edit HUD: a new button in the menu (left of Opacity). Turn it on to get the bars on the windows. Every change is saved to your profile at once.
- Windows now follow the mouse while you drag them, and the bars line up with them.
- Every window takes the perspective of the side it is on (left: comms panel, right: right panel, middle: flat). Each window has a Perspective switch.
- Fix: clicking the editor no longer hides the menu or freezes the screen. Fix: the size bar works. Fix: the tray icon brings the app back. Wing is the first card under the quick actions.

## 0.7.0
- New on-screen editor: open the GRAVITAS menu and every window gets a thin bar. Unlock a window, drag it where you want, Lock it. Colour, size, opacity and dark ground are in the same bar.
- Drag a window across the middle of the screen: in the middle band it is flat, on the left it takes the comms panel's perspective, on the right the right panel's.
- The Kill feed length can be set.
- Fix: Esc could stop working in the game after the menu was opened and closed. GRAVITAS now tells the game that Ctrl, Shift, Alt, Windows and Esc are released.

## 0.6.5
- New Key Bindings menu: every shortcut in one place, each with a default, an alternative and a Custom choice (two modifiers and a key, Windows key too).
- The GRAVITAS menu key is Ctrl+Shift+G again (Ctrl+Shift+K is one click away).
- Bounty counter in brief: only the money, for those who do not want the details.
- A window moved to the other side of the screen takes that side's perspective.
- Colours have Apply and Default buttons.
- Dark ground is with the windows, Targets by value has one card, Look and Behaviour are separate, Wing is first in Behaviour and counts by itself.
- The Target card and the test panel are gone. The windows show only over the game, never over the desktop.
- The version is shown at the top. Tab order is Map, Combat, Thargoid, On Foot everywhere. See-through is now Opacity.
- Starting the app again brings back a hidden window. Tray actions are written to gravitas.log.

## 0.6.4
- Updating no longer flashes a console window: the update runs out of sight.
- While it updates, the app says where the update comes from (gravitasmap.com, checked and signed) and that it will restart in a few seconds.
- Windows that are on now stay on screen even when nothing is happening (Targets, Kill feed, Current fight, Time to kill wait as empty frames), like the Bounty counter. You can turn this off under Look and behaviour.

## 0.6.2
- Choose your own key to open the GRAVITAS window: Combat > Keys > "Open the GRAVITAS window". It works from the game too.
- This What's new window shows once after every update. You can open it again from About.
- The menu key is Ctrl+Shift+K. The other keys are optional now and each one can be removed.
- The app looks for an update when it opens and installs small ones by itself as it opens; while it is open it only says "new version".
- Moving or snapping a window now shows that window with made-up data wherever it is tied to, so you can see where it goes. It no longer turns Preview on by itself.
- The windows stay visible while the GRAVITAS menu is open.
- "Hide the overlay while the mouse is over" is gone.
