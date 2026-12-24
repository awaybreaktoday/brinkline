# Status

Built from the game design document of December 2026. This page says what exists, what differs from the document, and what nobody has checked.

## Playable now

| From the document | State |
|---|---|
| Flashpoint, 14 days, 1 to 8 players, 197 countries | Done, solo and online |
| Crisis mode: Iceland tutorial and two crises, plus a weekly one in rotation | Done. Two weekly crises are written, so the rotation repeats after two weeks |
| Sandbox | Done: scores, wars, peace, pivots, false alarms, budget, reveal, AI traces |
| Campaign: leaders remember you | Done, for solo matches, in the browser's storage |
| The ledger, pivots, rumours, bystanders, double leases, doctored pictures | Done |
| Hotline with a closed list of intents | Done, with templates. Optional model for the wording |
| Missiles, interception, submarines, sonar, ships, fighters, bombers | Done |
| Launch warning, false alarms, first use, Midnight counter, Midnight threat | Done |
| Tactical moments | Done |
| The 90-second reveal, saved as a clip | Done. Clips are recorded by the browser, so format and support vary with it |
| Colour-blind shapes, text to 150%, no flashing, one hand, touch, controller | Built. The controller has never been tried with a real one |
| Match server with redacted views, reconnecting, staff for absent players | Done |
| World pack pipeline, nightly gate, signed releases, AI traces | Done. CI runs on GitHub on every push. The nightly and release workflows have not run there yet: the nightly starts at 02:17 UTC from the default branch, and a release needs a signed pack tag |

## Not built

- **The Long War.** The document defers it.
- **Leaderboards.** The weekly crisis keeps your fastest and calmest result in your own browser. A shared board needs accounts or at least server-side replay checks. Replays already make a claimed result verifiable.
- **Free text between players.** People use offers, demands and prompts. The document's hotline is with AI leaders; between people, text would need moderation.
- **Saving a solo match.** Closing the tab ends it. Online, your seat is kept.
- **AI fighters scrambling against a player's bombers.** Air defence at bases does the intercepting.

## Needs you before launch

- **138 relationships cite only `editorial`.** They are judgements waiting for a source. `pack validate` counts them. The other hand-set pairs carry the document's own links, which the document says to check before quoting.
- **Borders and disputed areas.** One neutral map with disputed areas hatched, from Natural Earth. Nobody qualified has reviewed it.
- **Open decisions in the document**: the name, price, who settles a disputed relationship, and hotline voice at launch. I assumed live wars start under a ceasefire (players can switch it off) and that voice is templates unless a server turns a model on.
- **Fun.** The document's playtest targets need people. Nobody has played this yet: every run so far was a script.

## What was tested, and how

| | |
|---|---|
| Rules, scenarios and server | 35 automated tests, including real sockets |
| Determinism | A match recorded natively replays identically in WebAssembly, and the reverse |
| The game in a browser | Tutorial to a win, a full Flashpoint to the reveal, a war with a launch warning, a phone layout, and two players online with a reload |
| Balance | See the table in [worldpack.md](worldpack.md#the-targets) |
| Image | Runs read-only, as a non-root user, with no capabilities |
| Agones | Agones 1.63 on Kubernetes 1.34 in kind: allocation, joining by code, a fleet rollout under a running match, eviction refused, finished pods replaced |

## What was not tested

- **WebGPU.** The test browser here has no GPU, so everything ran on the WebGL 2 fallback, in software. Frame rate on real hardware is unmeasured.
- **A real model on the hotline.** Requests, refusals, bad output and budgets were tested against a stand-in.
- **NetworkPolicy enforcement.** The policies parse as intended, but the test kernel could not enforce any.
- **Load.** The most players tried at once was two. Pod sizes in `deploy` are estimates.
- **Firefox and Safari.**
