# Example: a bookmarks web service (REST API)

A complete file set for a small, generic product. It uses the shared schema, [`../schema.veral`](../schema.veral), and has no copy
of it.

```sh examples/bookmarks expected.check.txt
veral check ../schema.veral people.veral outcomes.veral requirements.veral
```

```sh examples/bookmarks expected.show.txt
veral show ../schema.veral people.veral outcomes.veral requirements.veral
```

The expected output is pinned in [`expected.check.txt`](expected.check.txt) and [`expected.show.txt`](expected.show.txt), and a test
checks that the program prints exactly that.

| File | What it shows |
|---|---|
| `people.veral` | Two Persons, with placeholder roles. |
| `outcomes.veral` | One outcome of **each standing** (`unwritten`, `proposed`, `held`, `adopted`, `retired`); two people adopting; a retired outcome that keeps its `adopted_by` as history; a rank block with a **gap** in the tiers and two outcomes **equal** in one tier; a held outcome left **unranked**. |
| `requirements.veral` | A glossary with `broader`, `see_also` and a value on **continuation lines**; ten requirements in **all six EARS patterns** (ubiquitous, event, state, unwanted, optional, complex), the obligations `shall`, `should` and `may`, the optional fields `title`, `owner`, `approved_by`, `approved_at` and `source`; two **waivers**; scenarios with `given` and `then` lines, and one scenario that **verifies two** requirements. |

In `veral show` ([expected.show.txt](expected.show.txt)) the priorities include a `tier`, a `provisional` tier (R-8, which serves only
a proposed outcome) and `unranked` (R-9, which serves only a held outcome).

Every `why` and `evidence` is `SAMPLE: ...` or `TODO(someone): ...`. The requirements are about a generic product and carry no
story content.
