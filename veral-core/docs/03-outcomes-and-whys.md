# 3. Outcomes and whys

A requirement says what the system does. An **outcome** says what the requirement is *for*. Each outcome has a **why**, in a
person's own words, and a **standing** that says whose words they are and whether anyone has claimed them.

The tool never writes the why. Every why in the examples and in this guide is marked in one of two ways:

- `TODO(someone): the why in your words` is a **placeholder**: the words are not written yet, and a person has to write them.
- `SAMPLE: ...` is a **sample**: text that shows the shape of a why and is not a reason of anyone's. Read it as "text goes here".

The test of the examples fails if a why, an evidence or a waiver is neither.

## An outcome

```veral examples/outcomes.veral
Outcome O-1
    why        SAMPLE: a stated outcome A
    standing   adopted
    written_by human
    adopted_by u-1
    evidence   SAMPLE: evidence A
```

`why` is the reason. `evidence` (optional) is what supports it. `written_by` says whether a `human` or an `agent` wrote the words.
`adopted_by` names the Person who claimed it.

## Standing: five values, one line each

| Standing | What it means |
|---|---|
| `unwritten` | A placeholder. No words yet. |
| `proposed` | Words were offered, by an agent or a person, and nobody has claimed them. |
| `held` | A person wrote the words but has not adopted the outcome. |
| `adopted` | A named Person claimed it. This is the only standing that an approved requirement may serve. |
| `retired` | No longer pursued. |

The [bookmarks example](../examples/bookmarks/outcomes.veral) has one of each:

```veral examples/bookmarks/outcomes.veral
Outcome O-7
    why        SAMPLE: a stated outcome F
    standing   proposed
    written_by agent
```

```veral examples/bookmarks/outcomes.veral
Outcome O-4
    why        SAMPLE: a stated outcome D
    standing   held
    written_by human
```

```veral examples/bookmarks/outcomes.veral
Outcome O-5
    why        TODO(someone): the why in your words
    standing   unwritten
    written_by agent
```

```veral examples/bookmarks/outcomes.veral
Outcome O-6
    why        SAMPLE: a stated outcome E
    standing   retired
    written_by human
    adopted_by u-1
```

These are meanings, not checks. The checker enforces which standings may have an `adopted_by` line, and the placeholder rule
below. It cannot tell a `held` outcome from a `proposed` one, or who wrote the words.

## Adoption, and who may adopt

To adopt an outcome, a Person reads the why, agrees that it is theirs, and writes their id on an `adopted_by` line. The schema
has four rules about that line:

```veral examples/schema.veral
rule Outcome: if standing = adopted then adopted_by not empty
rule Outcome: if standing = proposed then adopted_by empty
rule Outcome: if standing = held then adopted_by empty
rule Outcome: if standing = unwritten then adopted_by empty
```

An adopted outcome names a Person. A proposed, held or unwritten one names none. A retired one may keep the name of the person
who adopted it, as history. The messages are in [chapter 9](09-errors.md#who-owns-an-outcome).

An adopted outcome's `why` and `evidence` must hold no placeholder:

```veral examples/schema.veral
rule Outcome: if standing = adopted then why not placeholder
rule Outcome: if standing = adopted then evidence not placeholder
```

**What the checker sees, and what it does not.** The checker confirms only that `adopted_by` names a Person who exists. Anyone
who can edit the outcomes file can write that line; protecting the Person file alone does not prevent it. The checker does not
know who typed it. Nothing in the language records "human approval" either: `approved_by` and `approved_at` are plain text that
no rule reads, so a requirement with `status approved` proves only that someone wrote the word.

**The placeholder rule is narrow.** A placeholder is only the literal text `TODO(`. Any other text passes, so a why of
"fill this in" is accepted; and a missing `evidence` line passes too. The rule catches the marker, not an empty reason.

When a rule fails, the way out is the choice of a person, not of the tool: write the why, or change the standing.

## The Person file

A `Person` is the only kind of name that may be written on an `adopted_by` line:

```veral examples/people.veral
Person u-1
    role       TODO(someone): the role of this person
```

**Process: the Person file is its own file, and the project owner edits it.** The examples keep it apart in `people.veral`. The
checker cannot prove who typed `adopted_by`, or `written_by human`: it sees a line, not an author. The control is the process
around the files, and the guide asks for this:

- Only the owner of the project adds or edits a Person.
- An agent may add `serves` links, and may propose an outcome (`standing proposed`, `written_by agent`).
- An agent never writes `adopted_by`, and nobody but its owner edits the outcomes file where it is written.

Whether that is followed is outside what `veral` can see ([chapter 10](10-what-a-pass-promises.md), L-6).

## `serves`, and the gate

A requirement says which outcomes it exists for, one `serves` line each, and at least one:

```veral examples/bookmarks/requirements.veral
    serves     O-2
    serves     O-3
```

An **approved** requirement may serve only **adopted** outcomes. This is the gate:

```veral examples/schema.veral
rule Requirement: if status = approved then every serves has standing = adopted
```

The gate is what stops a requirement from being approved for an outcome that no Person has named as adopted. A draft may serve
anything; the check applies when the status is `approved`. If a requirement serves several outcomes, there is one error for each
that is not adopted.

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:118:5
  Requirement R-3 is approved, so every outcome it serves must be adopted; O-2 is proposed.

  118 |     status     approved
      |     ^^^^^^^^^^^^^^^^^^^
  120 |     serves     O-2
      |     ^^^^^^^^^^^^^^

  The rule (schema line 66):
      if status = approved then every serves has standing = adopted
  Set `standing` of O-2 to `adopted`, remove the `serves` line for O-2, or set `status` to one of: draft, retired.
```

More about this message is in [chapter 9](09-errors.md#the-gate).

## The placeholder rule

An adopted outcome whose `why` or `evidence` still holds `TODO(` is refused.

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:141:5
  Outcome O-5 is adopted, so its `why` must be in someone's own words; it still holds a placeholder.

  141 |     standing   adopted
      |     ^^^^^^^^^^^^^^^^^^
  140 |     why        TODO(someone): the why in your words
      |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

  The rule (schema line 74):
      if standing = adopted then why not placeholder
  Replace the placeholder in `why`, or set `standing` to one of: unwritten, proposed, held, retired.
```

Only an adopted outcome is checked. A proposed one may hold any text, because it has not been claimed.

## Counting outcomes

The schema ends with `summary Outcome by standing`, which adds one line to every pass: how many outcomes have each standing.
For the bookmarks example it reads:

```output examples/bookmarks/expected.check.txt
Outcome by standing: 1 unwritten, 1 proposed, 1 held, 3 adopted, 1 retired
```

Values with no outcome are left out, and the order is the order of the enum.
