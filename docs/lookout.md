# LOCAL INSTANCE: what it does, what it does not do

Local Instance is the window that was called LOOKOUT in app 0.9.76. Since app 0.9.78 it shows no country.
Every line below can be checked in the source (`app/src-tauri/src/lookout.rs`).

## One sentence

Local Instance reads three kinds of text files that Elite Dangerous itself writes to disk, and shows who is in your instance, with the ping the game measured, in a small HUD window. It is a reader of the game's own logs, nothing else.

## What it reads (read only)

| File | Written by | What we take from it |
|---|---|---|
| `netLog.*.log` | the game | who joined or left your instance or wing (machine number and join time) |
| `Journal.*.log` | the game | commander names (`WingAdd`, `WingJoin`), your own name (`Commander`), menu and mode events |
| `bookmark.*.txt` (made when YOU press Ctrl+L in the game) | the game | ping (ms) per player, as the game itself measured it |

Files are opened for reading only. We never write to, edit, rename, move, lock or delete any file of the game.

## What it does NOT do

- It does not read the game's memory. No process handles, no debugger, no injection.
- It does not capture or inspect network traffic. No packet capture, no sniffer, no proxy, no driver.
- It does not send keys, mouse input or any command to the game.
- It does not send anything over the network. It contains no network code.
- It shows no country and reads no address. The netLog lines that hold other players' addresses are skipped unread. There is no country table in the app.

## What it writes

- Two on/off settings (Local Instance, Always show) in GRAVITAS's own settings file.
- One line in GRAVITAS's own log (`gravitas.log`) when a name could not be matched. Numbers only, no names, no addresses.

Names, machine numbers and pings live only in memory and are gone when the app closes.

## Names are never guessed

A commander name is shown only when the logs make the match certain: the name in the Journal and the machine in the netLog must be each other's nearest in time, with a clear lead. Otherwise the row stays `Player N`. A wrong name is treated as worse than no name.

## How anyone can check this

1. Source: `lookout.rs` has no `TcpStream`, `UdpSocket`, `ReadProcessMemory`, `OpenProcess` or similar call (searchable).
2. Network: run the app with a firewall or Resource Monitor open. Local Instance adds no connection.
3. Files: Process Monitor (Sysinternals) filtered on `GRAVITAS` shows only reads in the game's log folder.
4. Replay: the ignored test `replay_operation` runs the logic on a log file and prints the rows. Same input, same output.
