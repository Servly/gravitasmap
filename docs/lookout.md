# LOOKOUT (paused)

App 0.9.76 had LOOKOUT, a small optional window over the game that showed who was in your instance and, in a lobby or an operation, your wing. App 0.9.77 does not have it. It is taken out for now. It may come back later.

This page says what 0.9.76 did, so the record is open.

## What 0.9.76 did

- It read three kinds of text files that Elite Dangerous itself writes on the player's own computer, for reading only: the `netLog` files in the game's `Logs` folder, the Journal, and the bookmark files the game makes when the player presses Ctrl+L.
- It showed, to that same player: machine number, commander name (from the Journal), ping (from the player's own Ctrl+L bookmark) and a country.
- The country came from the address of another player, which the game writes into its netLog. The app turned the address into a two letter country code at once, with a table built into the app (the public address lists of the five regional internet registries), and kept only the code. The address was not stored, shown, logged, copied or sent. It is the registered country of an address block, not a place, and it is wrong for VPN users.
- It wrote nothing into any game file, read no game memory, captured no network traffic, sent no key or command to the game and made no network call.
- Names, machine numbers, pings and countries were kept only in the app's own memory (never written to a file) and were gone when the app closed. A name was shown only when the logs made the match certain, otherwise the row said Player 1, Player 2 and so on.
- It wrote its two switches into the settings and, when a name could not be matched, one line with numbers only into `gravitas.log`.

## Now

0.9.77 has none of this code. The two switches and the saved place of its windows stay in your settings file, unused. The 0.9.76 source stays in this repository's history.
