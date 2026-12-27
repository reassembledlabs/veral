# 4. Scenarios and `verifies`

A requirement says what the system shall do. A **scenario** is a concrete case that shows it: a starting situation, an action and
what should be seen. A reviewer decides whether the scenario covers the requirement.

## A scenario

```veral examples/password-reset.veral
Scenario S-2
    verifies   R-5
    given      A reset link has been used once.
    when       The same link is opened again.
    then       The link is refused.
    then       The password of the account is unchanged.
```

| Field | Meaning |
|---|---|
| `id` | `S-` and a number |
| `verifies` | the requirement(s) this scenario is evidence for; one line each, **at least one** |
| `given` | the starting situation; zero or more lines |
| `when` | the action; exactly one |
| `then` | what should be seen; one or more lines |

A scenario may verify several requirements (several `verifies` lines), and a requirement may have several scenarios. The link
runs one way, from the scenario to the requirement. The pairs `veral show` prints, such as `verified by S-1 S-2`, are read from
the scenarios that name the requirement.

The text of a scenario is free text. `veral` does not check that the scenario fits the requirement it verifies, nor that a test
exists for it ([chapter 10](10-what-a-pass-promises.md), L-3).

## The orphan check

A scenario with no `verifies` line is refused, because `verifies` is marked `+` (one or more). A scenario that is evidence for
nothing is noise, and in practice it is a sign that a requirement was renamed or removed and the scenario was left behind.

```output docs/errors/data-faults.out
error: missing-field
  data-faults.veral:149:1
  Scenario S-1 has no `verifies` line.

  149 | Scenario S-1
      | ^^^^^^^^^^^^

  The schema needs at least one `verifies` line (schema line 40).
```

A `verifies` line that names a requirement that does not exist is `unknown-term`.

## Approval

A requirement with `status approved` must be verified, or waived. This is one rule of the schema:

```veral examples/schema.veral
rule Requirement: if status = approved then referenced by Scenario.verifies or waiver not empty
```

Read it as: *an approved requirement is named by some scenario's `verifies`, or it has a `waiver` line.* A draft or retired
requirement is not asked.

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:108:5
  Requirement R-11 is approved, so some Scenario must refer to it in `verifies`, or it needs a `waiver` line.

  108 |     status     approved
      |     ^^^^^^^^^^^^^^^^^^^

  The rule (schema line 65):
      if status = approved then referenced by Scenario.verifies or waiver not empty
  Add a `waiver` line, or a Scenario with a `verifies` line for R-11, or set `status` to one of: draft, retired.
```

## Waivers

A **waiver** is the way to say, in the file, that a requirement is approved without a scenario, and why:

```veral examples/password-reset.veral
    waiver     SAMPLE: a waiver text A
```

A waiver is text. The checker only needs a line to be present; the reason is for the people who read the file. (In the examples
the reason is a `SAMPLE:` text, like every other piece of reasoning in them.) Use a waiver when a scenario would not be the
right evidence, such as a requirement checked by a review or an audit. A waiver is visible in review and can be searched for; an
approved requirement with neither a scenario nor a waiver cannot be written down at all.
