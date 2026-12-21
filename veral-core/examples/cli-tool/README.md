# Example: a small command-line tool

A complete file set for a timer called `countdown`. It uses the shared schema, [`../schema.veral`](../schema.veral), and has no
copy of it. Run the commands from this folder.

```sh examples/cli-tool expected.check.txt
veral check ../schema.veral people.veral outcomes.veral requirements.veral
```

```sh examples/cli-tool expected.show.txt
veral show ../schema.veral people.veral outcomes.veral requirements.veral
```

The expected output is pinned in [`expected.check.txt`](expected.check.txt) and [`expected.show.txt`](expected.show.txt), and a test
checks that the program prints exactly that.

| File | What it shows |
|---|---|
| `people.veral` | One Person, with a placeholder role. |
| `outcomes.veral` | Three outcomes in a **strict order**: one outcome in each tier, and a tier that is moved by moving an id. Two adopted, one proposed. |
| `requirements.veral` | A glossary with the term kinds `thing`, `action`, `event` and `relation`, and a value on **continuation lines**; **six** requirements, including a **complex** one with a `while` and a `when`, a **retired** requirement, the obligations `shall`, `should` and `may`, and a response on **continuation lines**; scenarios with and without `given`. |

In `veral show`, R-4 serves only the proposed outcome O-3, so its priority is `tier 3, provisional`. The retired requirement R-6 still
has a tier, because it serves an adopted outcome.

Every `why` and `evidence` is `SAMPLE: ...` or `TODO(someone): ...`.
