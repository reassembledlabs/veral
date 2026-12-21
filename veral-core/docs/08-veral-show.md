# 8. Reading `veral show`

`veral check` finds mistakes. `veral show` is for reading: it prints each requirement as one sentence, so that a person can read
the list as prose and see whether it says what they meant.

```sh . examples/password-reset.show.txt
veral show examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
```

It runs the same checks first. If any fails, it prints the faults, prints no sentences and exits with 1. Otherwise there is one
line for each requirement, in file order:

```output examples/password-reset.show.txt
R-1 (approved, tier 1, verified by S-3): The reset service shall store each password as a salted hash.
R-2 (approved, tier 1, verified by S-1): When a user submits the reset form with a registered email address, the reset service shall send a reset link to that address.
R-3 (approved, tier 1, verified by S-1): When a user opens a reset link that is more than one hour old, the reset service shall reject the link and show an expired-link message.
R-4 (draft, tier 1): While an account is locked, the reset service should withhold the reset link and tell the user to contact support.
R-5 (approved, tier 1, verified by S-2): If a reset link is used a second time, then the reset service shall refuse the second use and leave the account unchanged.
R-6 (draft, tier 2, provisional): Where an account has two-factor sign-in, the reset service shall ask for the second factor before it accepts a new password.
R-7 (approved, tier 1): While a reset link is open, when a user submits a common password, the reset service shall refuse it and ask for another password.
```

## The parts of a line

```text
R-2 (approved, tier 1, verified by S-1): When ..., the reset service shall send a reset link to that address.
```

- **`R-2`** is the id.
- **In the brackets**, in order:
  - the **status** of the requirement: `approved`, `draft` or `retired`;
  - the **priority**, worked out from the rank block ([chapter 5](05-ranking.md)): `tier 1`, `tier 5, provisional` or `unranked`.
    It is never stored in the file. A schema with no rank block prints none;
  - **`verified by S-1 S-2`**, the scenarios that name this requirement in `verifies`, in file order. A requirement with none
    has no such part, as R-4 and R-7 above.
- **The sentence** is built from the slots. The clauses come in this order whatever the order of the lines in the file: `Where`,
  `While`, `When`, then `If` (which is followed by `then`). A complex requirement has them in that order.
- The first word is capitalised. The text of each slot and the `response` are used **exactly as written**, so a typo in a slot is
  a typo in the sentence. The obligation is used as written.
- The system is shown by its Term's `word`, not its id: the id `reset-service` prints as `the reset service`.

## What `show` needs of a schema

It reads the shipped requirements schema by field name. With a schema that lacks what it needs, it prints what is missing and
exits with 2:

```output docs/errors/show-schema.out
veral show needs a schema with a class Requirement (fields system, obligation, response and status, each with no mark), a class Scenario (field verifies), and a class for the system that has a field word with no mark.
```

If the data holds no requirement, it exits with 1, because a show of nothing is not a pass:

```output docs/errors/show-nothing.out
veral: no Requirement found in the data files; a show of nothing is not a pass.
```

Each example folder has a pinned output (`expected.show.txt`, or `password-reset.show.txt`), and a test checks that `veral show`
prints exactly that.
