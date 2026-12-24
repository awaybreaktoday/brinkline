# Architecture

```
worldpack/*.yaml --validate, build--> pack.json
                                        |
                  crates/core  (all rules, no I/O, no floats that matter)
                 /            |             \
        crates/wasm      crates/cli      crates/server
        in a Web Worker  sims, replay,   one task per match,
        (solo, offline)  trace, packs    a view per player
                 \                          /
                  client: same JSON views and orders from either
```

## The core decides everything

`Game` takes a pack and a setup, then orders and ticks. Ten ticks a second. The same pack, seed and orders give the same match on x86, in WebAssembly and on replay, because positions are fixed-point unit vectors, every roll comes from one seeded generator, and iteration order is always defined. `client/tools/replay.mjs` proves it in both directions on each push.

A recording is therefore only the setup, the pack's hash and the orders.

## The client is told, not trusted

`view(nation)` builds what one player may know. Other people's units arrive only as contacts with an uncertainty. Enemy orders leave no trace in message count or timing: views go out on a fixed beat, five a second, whatever happened. The solo client gets the same views through a Web Worker, so there is one code path and no "local" cheat sheet to leak.

Every order is checked again in the core. The server adds only what the core cannot know: seats, rate limits, and who is connected.

## Time

One clock for everyone, at the pace of the most dangerous thing happening: 600x when calm, 60x in a crisis, 15x with a missile in the air. A player can call for crisis pace from a limited reserve. In a shared match nobody can pause.

## Relationships

Each pair has a list of entries: what happened, who did it, how many points, how it fades. The score is their sum, so "why does Norway dislike me" is always a lookup. A blow to one country is felt by its friends at 30%, capped at 12 points. AI leaders score goals against what they *believe*, which a doctored picture can change, and every decision keeps its top three reasons as a trace.

## Words

By the time any text is written, the rules have decided. A player's sentence can only become one intent from a closed list and one bounded number. See [voice.md](voice.md).

## Server roles

One binary, `BRINKLINE_ROLE`:

- `solo`: serves the page and holds up to 40 matches in one process.
- `match`: holds one match, reports to the Agones sidecar, exits when it is over.
- `front`: stateless. Serves the page, allocates a match pod, finds an existing one by its code label, and relays the socket.

A dropped player has a seat token and can come back. After 45 seconds their staff answer the mail for them and start nothing new.
