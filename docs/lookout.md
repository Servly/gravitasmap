# LOCAL INSTANCE: what it does, what it does not do

Local Instance is the window that was called LOOKOUT in app 0.9.76. Since app 0.9.78 it shows no country.
Every line below can be checked in the source (`app/src-tauri/src/lookout.rs`).

## One sentence

Local Instance reads three kinds of text files that Elite Dangerous itself writes to disk, and shows who is in your instance, with the ping the game measured, in a small HUD window. It is a reader of the game's own logs, nothing else.

## What it reads (read only)

| File | Written by | What we take from it |
|---|---|---|
| `netLog.*.log` | the game | who joined or left your instance or wing (machine number and join time), the game's list of the group you join (user numbers) and whose voice session is whose |
| `Journal.*.log` | the game | commander names (`WingAdd`, `WingJoin`), your own name (`Commander`), menu and mode events |
| `bookmark.*.txt` (made when YOU press Ctrl+L in the game) | the game | per player, as the game itself measured it: the round trip (ms), how much it still moves (rttvar) and the packet loss |

Files are opened for reading only. We never write to, edit, rename, move, lock or delete any file of the game.

## What it does NOT do

- It does not read the game's memory. No process handles, no debugger, no injection.
- It does not capture or inspect network traffic. No packet capture, no sniffer, no proxy, no driver.
- It does not send keys, mouse input or any command to the game.
- It does not send anything over the network. It contains no network code.
- It shows no country and reads no address. From the netLog lines about joining and leaving only the numbers of the machine, the user and the session are taken. Other players' addresses stand further back in some of these lines: they are never taken, kept or sent. There is no country table in the app.

## What it writes

- Two on/off settings (Local Instance, Always show) in GRAVITAS's own settings file.
- A line in GRAVITAS's own log (`gravitas.log`) when the Logs folder or the netLog it reads changes, or when a name could not be matched: a folder and a file name, or numbers. No names, no addresses.

Names, machine and user numbers and pings live only in memory and are gone when the app closes.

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

1. **A group you join.** The Journal lists the names, the netLog lists the same people in the same order by user number, and each of them has a voice session whose first visitor after you is its owner. That ties every name to its machine (`lookout/link.rs`). The names stay when the operation starts. Replayed on 29 joins of a group of 2 or 3 and the operations after them: the true name of 95 rows is known from other lines of the logs, and all 95 were right (before: 60 right, 6 wrong, 29 without a name). For 99 more rows it is known only with the help of this rule itself, they agree.
2. **One who comes later.** The name in the Journal and the machine in the netLog must be each other's nearest in time, with a clear lead. This can still be wrong when two people come 2 seconds apart (2 players in the same logs).
3. **Several who come later at the same moment.** The logs cannot tell them apart. Only when there are as many waiting names as machines, the names are given in the order they arrived and shown with a question mark (`? CMDR Name`): two of those can be swapped. A certain match always replaces it, and it is forgotten when you leave the wing.

A row with no name stays `Player N`.

## How anyone can check this

1. Source: `lookout.rs` has no `TcpStream`, `UdpSocket`, `ReadProcessMemory`, `OpenProcess` or similar call (searchable).
2. Network: run the app with a firewall or Resource Monitor open. Local Instance adds no connection.
3. Files: Process Monitor (Sysinternals) filtered on `GRAVITAS` shows only reads in the game's log folder.
4. Replay: the ignored test `replay_operation` runs the logic on a log file and prints the rows. Same input, same output.
