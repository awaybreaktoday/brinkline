# Brinkline

Fourteen days of geopolitics in one evening. 197 countries on a globe, relationships you can read line by line, and a clock that slows down when a missile flies.

A Rust simulation runs in the browser for solo play and on a server for up to eight. The client is TypeScript and Three.js.

## Play it

You need Rust 1.97 with the `wasm32-unknown-unknown` target, and Node 22.

```bash
cd client && npm ci && npm run dev
```

That is the whole solo game: tutorial, flashpoint, crises and sandbox, with no server.

With friends, one process serves the page and the matches on http://localhost:7350:

```bash
(cd client && npm ci && npm run build) && cargo run --release -p brinkline-server
```

Or as the image that ships:

```bash
docker build -f deploy/Dockerfile -t brinkline . && docker run --rm -p 7350:7350 brinkline
```

### A model for the hotline (optional)

Leaders speak from written templates. A model can reword them; it cannot change a decision. Each player is told and has to turn it on.

```bash
ant auth login   # or set ANTHROPIC_API_KEY, ant CLI: https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart
```

```bash
BRINKLINE_VOICE=hosted BRINKLINE_VOICE_MODEL=<model id> cargo run --release -p brinkline-server
```

Your own model works too: see [docs/voice.md](docs/voice.md).

## Work on it

| Command | What it does |
|---|---|
| `cargo test --workspace` | Rules, scenarios, server over real sockets. Run `node client/tools/core.mjs` once first |
| `cd client && npm run build && npm test` | Plays the built game in Chromium through its own buttons (needs Playwright) |
| `node client/tools/replay.mjs` | The same match, to the last bit, in the native and WebAssembly builds |
| `cargo run --release -p brinkline-cli -- pack validate worldpack/2026-12` | Refuses a bad world pack |
| `cargo run --release -p brinkline-cli -- sims worldpack/2026-12 -n 40 --gate` | Plays 40 matches with no players and checks the balance targets. Half a minute on four cores. Use `-n 300` to decide anything |
| `cargo run --release -p brinkline-cli -- trace worldpack/2026-12 "weak"` | Every AI decision whose goal or reasons contain the text |

## Where things are

| Path | |
|---|---|
| `crates/core` | The game. Fixed-point, deterministic, no I/O |
| `crates/wasm`, `crates/cli`, `crates/server` | Three ways to run it |
| `client` | The globe and everything drawn on it |
| `worldpack/2026-12` | Countries, relationships, treaties, bases, balance and scenarios, as YAML |
| `deploy` | Image, Agones fleet, single-pod version, Flux examples |

- [docs/status.md](docs/status.md): what is built, what is not, what has never been tested. **Read this first.**
- [docs/architecture.md](docs/architecture.md): how it fits together and why
- [docs/worldpack.md](docs/worldpack.md): changing the world
- [docs/operations.md](docs/operations.md): running it on Kubernetes
- [docs/voice.md](docs/voice.md): the hotline and models
