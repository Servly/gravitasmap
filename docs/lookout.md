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
| `bookmark.*.txt` (made when YOU press Ctrl+L in the game) | the game | per player, as the game itself measured it: the round trip (ms), how much it still moves (rttvar) and the packet loss |

Files are opened for reading only. We never write to, edit, rename, move, lock or delete any file of the game.

## What it does NOT do

- It does not read the game's memory. No process handles, no debugger, no injection.
- It does not capture or inspect network traffic. No packet capture, no sniffer, no proxy, no driver.
- It does not send keys, mouse input or any command to the game.
- It does not send anything over the network. It contains no network code.
- It shows no country and reads no address. The netLog lines that hold other players' addresses are skipped unread. There is no country table in the app.

## What it writes

- Two on/off settings (Local Instance, Always show) in GRAVITAS's own settings file.
- A line in GRAVITAS's own log (`gravitas.log`) when the Logs folder or the netLog it reads changes, or when a name could not be matched: a folder and a file name, or numbers. No names, no addresses.

Names, machine numbers and pings live only in memory and are gone when the app closes.

## Ping colours

After a Ctrl+L the ms of each player is coloured. The colours are kind on purpose: a doubt counts for the better, they are not meant to keep anyone from playing together.

| Colour | When |
|---|---|
| grey | the link has just started and is not settled (rttvar 50 or more): press Ctrl+L again a little later |
| red | round trip 500 ms or more, or packet loss above 2 % |
| yellow | round trip 250 ms or more, or packet loss above 1 % |
| green | everything else |

Loss above 1 % is written next to the ms. Red uses Frontier's own limits from its support page *Network Options & Configuration* (ping above 500 ms is somewhat high, packet loss above 2 % is too high for online play). The other limits come from about 110 real Ctrl+L readings: a player's round trip stays within a few ms for tens of minutes, while in the first minute after a join it is still moving and too high, hence grey.

## How names are matched

A commander name is first matched only when the logs make it certain: the name in the Journal and the machine in the netLog must be each other's nearest in time, with a clear lead. When several people join at the same moment (an Operations lobby, or a wing that was already there when you joined) the logs cannot tell them apart. Then, and only when there are as many waiting names as machines, the names are given in the order they arrived. Checked on 476 of the game's own netLogs: it was right 23 times in 30 where the true name became known later (7 in 11 inside an operation, 16 in 19 outside), so two names can swap. A certain match always replaces it, and it is forgotten when you leave the wing. A row with no name stays `Player N`.

## How anyone can check this

1. Source: `lookout.rs` has no `TcpStream`, `UdpSocket`, `ReadProcessMemory`, `OpenProcess` or similar call (searchable).
2. Network: run the app with a firewall or Resource Monitor open. Local Instance adds no connection.
3. Files: Process Monitor (Sysinternals) filtered on `GRAVITAS` shows only reads in the game's log folder.
4. Replay: the ignored test `replay_operation` runs the logic on a log file and prints the rows. Same input, same output.
