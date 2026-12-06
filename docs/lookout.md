# LOOKOUT: what it does, what it does not do

Every line below can be checked in the source (`app/src-tauri/src/lookout.rs`, `app/src-tauri/data/ipcc.bin`).

## One sentence

LOOKOUT reads three kinds of text files that Elite Dangerous itself writes to disk, and shows the result in a small HUD window. It is a reader of the game's own logs, nothing else.

## What it reads (read only)

| File | Written by | What we take from it |
|---|---|---|
| `netLog.*.log` | the game | who joined or left your instance or wing (machine number, join time, round-trip time lines), and a country (see below) |
| `Journal.*.log` | the game | commander names (`WingAdd`, `WingJoin`), your own name (`Commander`), menu / mode events |
| `bookmark.*.txt` (made when YOU press Ctrl+L in the game) | the game | ping (ms) per player, as the game itself measured it |

Files are opened for reading only. We never write to, edit, rename, move, lock or delete any file of the game (Journal, Status.json, netLog, bookmarks, AppConfigLocal.xml).

## What it does NOT do

- It does not read the game's memory. No process handles, no debugger, no injection.
- It does not capture or inspect network traffic. No packet capture, no sniffer, no proxy, no driver.
- It does not send keys, mouse input or any command to the game. It does not change anything in the game.
- It does not send anything over the network. LOOKOUT contains no network code.
- It gives no advantage in the game. It only lists what the game already tells the player in its own files.

## The country, and the address question

The game writes the address of other players into its netLog (`wan=` lines). We do NOT keep it.

1. The address is read from the line in memory.
2. It is turned into a two letter country code at once, using a table that is built into the program (`ipcc.bin`, from the public RIR lists of ARIN, RIPE, APNIC, LACNIC and AFRINIC).
3. Only the country code is kept (`Ev::Wan(machine id, country)`). The address itself is dropped on that line.
4. The address is never stored, shown, logged, copied or exported. No lookup service is asked. Nothing leaves the PC.

Limits: it is the REGISTERED country of an address block, not a place. It is wrong for VPN users and some company networks. There is no city.

A full readable copy of the table is in `docs/lookout-country-table.csv` (151,603 ranges, 239 countries).

## What it writes

- Two on/off settings (Lookout, Always show) in GRAVITAS's own settings file.
- One line in GRAVITAS's own log (`gravitas.log`) when a name could not be bound. Numbers only, no names, no addresses.

Names, machine numbers, pings and countries live only in memory and are gone when the app closes.

## Names are never guessed

A commander name is shown only when the logs make the match certain. Otherwise the row stays `Player N`. A wrong name is treated as worse than no name.

## How anyone can check this

1. Source: `lookout.rs` has no `TcpStream`, `UdpSocket`, `ReadProcessMemory`, `OpenProcess` or similar call (searchable).
2. Network: run the app with a firewall or Resource Monitor open. LOOKOUT adds no connection.
3. Files: Process Monitor (Sysinternals) filtered on `GRAVITAS` shows only reads in the game's log folder.
4. Replay: the ignored test `replay_operation` runs the logic on a log file and prints the rows. Same input, same output.

## Not covered by this note

- Whether Frontier Developments accepts reading these files in every case. We read files the game puts on the player's own disk, but this note is not a legal opinion and not an approval from Frontier.
- Privacy law wording. `PRIVACY.md` states the same in its Lookout paragraph.
