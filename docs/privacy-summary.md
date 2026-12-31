# Privacy in plain language

This page is a summary. **[PRIVACY.md](../PRIVACY.md) is the exact text**, with the file and function for every step and instructions to check it yourself. If the two ever differ, PRIVACY.md wins and we will fix this page.

## The short version

- GRAVITAS reads the files Elite Dangerous writes on your PC (the Journal and Status.json), read-only.
- **They are not uploaded.** On the website your browser reads them. In the app the app reads them. Only if you set up Second Screen do they go to one more device: your own, in your home network.
- What goes out to the internet because of them is the **name of a star system**, so the map can show it.
- No accounts, no ads, no analytics, no cookies.

## What leaves your computer

| When | What |
|---|---|
| You open or follow a system | The system's name, to gravitasmap.com (which asks Spansh) |
| In the app you type a system or body name for a Waypoints place | The letters you typed (or the system name), to gravitasmap.com, to offer names. Its own switch, on by default. Never your places or position |
| In the app you type a system on the Mining page, or press one of its search buttons (the system's page and at most six searches for one press) | The letters you typed, or the system's name or number with the material, the distance, the filters and names of powers, to Spansh. Nothing about you |
| The app checks for updates | A plain request for a signed `version.json`. No name, no ID. The user agent says only `GRAVITAS-app/<version>` |
| You pair a phone or tablet | The short "where am I" summary and, in a fight, the combat screen, to your own devices. The server keeps the summary up to 12 hours |
| You set up Second Screen in the app (off by default) | What the pages of your second device ask for, which can be everything GRAVITAS shows (the in-game panels and Journal lines with chat included), and for its map the current Journal (with commander name, Frontier ID, credits and chat lines), Status.json and the plotted route, straight to that one Windows device of yours in the same home network, encrypted. That device may also change GRAVITAS's own data and settings from a fixed list, unless you turn that off on the gaming PC. Not through a server. That device keeps a copy of the current Journal until the next one starts or you press Remove Device on it |
| You add your fight to a team board | CMDR name, ship, kills, credits, top kill, to people with the link. Not kept |
| You send a problem report | What you wrote, your screenshots and the details shown |

## What stays on your computer

Settings, combat, Thargoid and PVP records, and recordings are files on your PC (see [the app page](app.md)). Debrief keeps no record at all. Debrief and PVP are off until you switch them on, and PVP files hold no key or mouse data.

## What we cannot see or control

Cloudflare hosts the site and keeps short technical logs of requests, which include system names. Browser extensions and security software can add code to any page.

## Check it yourself

Open the site, press F12, open **Network**, turn on Sync and play. You will find system names and the site's own files, and no Journal line. Steps are in PRIVACY.md.
