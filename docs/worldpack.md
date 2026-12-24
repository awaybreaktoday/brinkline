# World packs

A pack is a folder of YAML. A release is a signed, dated tag, and every match pins the pack it started with.

| File | Holds |
|---|---|
| `nations.yaml` | 197 countries: tier, forces, region, capital |
| `pairs.yaml` | Relationships set by hand, each with a source and a review date |
| `treaties.yaml`, `basing.yaml`, `bases.yaml` | Treaties, leases, bases |
| `config.yaml` | Every balance number |
| `scenarios/*.yaml` | Crises, as data: start, steps, conditions. No scripts |

Pairs not listed by hand get a score generated from treaties, region and rivalry.

## Changing a relationship

```yaml
- {between: [PAK, TUR], score: 78, source: "https://...", reviewed: 2026-12-24}
```

`pack validate` refuses any pair outside Neutral with no source. `source: editorial` is accepted with a warning, and means nobody has found a citation yet.

## What stops a bad pack

1. CI validates on every push.
2. Nightly, 300 matches on new seeds must land inside the targets. Fewer is a smoke test: at 40 matches the small-country share is only good to about 0.13 either way.
3. The release workflow refuses a tag that is not annotated and signed, repeats both checks, and only then builds and signs an image.
4. Flux verifies the tag again before it applies anything.

To roll back, revert the commit that moved the tag. Matches already running finish on their own pack.

```bash
git tag -s pack/2026-12 -m "World pack 2026-12"
```

```bash
git push origin pack/2026-12
```

## The targets

| Gate | Target | Allowed |
|---|---|---|
| Median flips among the top 25 | 6 | 3 to 9 |
| Matches with at least one flip | 90% | 85 to 100% |
| Top-25 pairs that changed band, of 300 | 55 | 35 to 85 |
| Matches with a nuclear weapon used | 20% | 10 to 30% |
| Tier 4 and 5 wins against fair share | 1.0 | 0.8 to 1.2 |
| Matches ending at Midnight 100 | rare | up to 3% |

The first three and the small-country share come from the design document, which gives a target but only one of the ranges (within 20% for small countries). The other ranges, and the nuclear target, are mine.
