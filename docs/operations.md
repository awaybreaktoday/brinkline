# Running it

Two shapes. Pick `deploy/solo` until one pod is not enough.

| | `deploy/solo` | `deploy/base` |
|---|---|---|
| Pods | One, many matches | Two fronts, one pod per match |
| Needs | Nothing | Agones 1.63 (what it was tested with) |
| A new version | Ends running matches after a 5 minute grace | Running matches finish on the old one |

## With Flux and Agones

`deploy/flux/agones.yaml` and `deploy/flux/brinkline.yaml` are examples for your cluster repository. Three things to know:

1. **`gameservers.namespaces` must list the game's namespace.** Agones creates the sidecar's service account and a PodDisruptionBudget only there. Without the budget, `eviction.safe: Never` is only a label, and a node drain ends matches. This was tested: a running match was evicted without it and refused eviction with it.
2. **Label your Prometheus namespace** `brinkline.dev/metrics=allowed`, or the network policy keeps it out.
3. **Your gateway must allow long WebSockets.** The HTTPRoute sets no request timeout; idle timeouts belong to your implementation.

Optional pieces are kustomize components: `gateway`, `podmonitor` (with two alerts) and `voice`.

The front may create `gameserverallocations` and list `gameservers` in its own namespace. Nothing else has a token except the Agones sidecar.

## Metrics

On port 9350, apart from the game's port, so an ingress cannot publish them by accident. `BRINKLINE_METRICS_ADDR=off` turns them off.

Watch `brinkline_ticks_late_total` (the world is stuttering), `brinkline_views_dropped_total` (slow clients) and `brinkline_voice_fallbacks_total`.

## Settings

| Variable | Default | |
|---|---|---|
| `BRINKLINE_ROLE` | `solo` | `match`, `front` |
| `BRINKLINE_ADDR` | `0.0.0.0:7350` | |
| `BRINKLINE_METRICS_ADDR` | `0.0.0.0:9350` | |
| `BRINKLINE_PACK`, `BRINKLINE_WEB` | set in the image | The built pack and page |
| `BRINKLINE_REPLAYS` | none | A folder for recordings of finished matches |
| `BRINKLINE_MAX_MATCHES` | 40, or 1 for `match` | |
| `BRINKLINE_ORIGINS` | same origin | Other origins allowed to open a socket, comma separated |
| `BRINKLINE_AWAY_S` | 45 | Before staff cover for a dropped player |
| `BRINKLINE_EMPTY_S` | 180 | Before a match with nobody in it closes |
| `BRINKLINE_GRACE_S` | 20 | How long to keep serving after SIGTERM |
| `BRINKLINE_FLEET`, `BRINKLINE_NAMESPACE` | `brinkline`, the pod's own | `front` only |

Voice settings are in [voice.md](voice.md).
