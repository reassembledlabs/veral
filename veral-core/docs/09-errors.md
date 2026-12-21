# 9. The error messages you will meet

Every message quoted below is real output. Each case is a file in [`errors/`](errors/) with its expected output next to it, and a
test (`veral-core/tests/docs.rs`) runs the command on every case and compares the output with the `.out` file, byte for byte. If the
program's wording changes, the test fails until the guide is updated.

This chapter covers the messages that a person writing requirements will meet, each with what it means and how to fix it. It is
not every message the program can print: the last section says what is left out.

## How to read an error

An error has the same parts every time:

1. `error: <code>`, the kind of problem.
2. `<file>:<line>:<column>`, where it is.
3. One plain sentence that says what is wrong.
4. The line itself, with `^` marks under the part that is wrong.
5. Notes: what was expected, what exists, and sometimes `Did you mean ...?`.

After the last error comes the count, for example `19 problems in 1 file.` The messages are calm and name no one.

Three things help in every case.
- **Every problem is listed**, in file order, so fix from the top and run again. One fix often removes several errors.
- **`Did you mean ...?`** appears only when exactly one name is close to the one you typed. No note means no single close
  candidate, not that the word is right.
- **A faulty schema is reported alone.** If the schema has problems, `veral` prints only those and checks no data.

The exit code says what kind of failure it was: `0` pass, `1` problems in the files, `2` the command cannot run.

The cases are checked together with a small file, [`errors/base.veral`](errors/base.veral), that holds a Person, an Outcome, a Term
and a draft Requirement and no fault. A case can then name things that exist.

## `unknown-field`

A line names a field that the class does not have.

```output docs/errors/data-faults.out
error: unknown-field
  data-faults.veral:6:5
  The class Term has no field called `wrd`.

  6 |     wrd        one
    |     ^^^

  Fields of Term: id, word, kind, meaning, broader, see_also
```

**Fix:** use one of the listed fields. An `id` line is also refused, because the id is written on the first line of the block,
not as a field. Here there was no `Did you mean`, because two names (`word` and `id`) are within two letters of `wrd`.

A rule or a schema can also name a field that does not exist; see the [schema errors](#faults-in-the-schema) below.

## `unknown-value`

The value is not one the enum allows. An enum is a closed list.

```output docs/errors/data-faults.out
error: unknown-value
  data-faults.veral:13:16
  `thng` is not a value of TermKind.

  13 |     kind       thng
     |                ^^^^

  Expected one of: thing, state, event, action, relation
  Did you mean `thing`?
```

**Fix:** write one of the listed values. Values are case sensitive.

## `unknown-term`

A reference names an id that no block has. The message says which class was expected.

```output docs/errors/data-faults.out
error: unknown-term
  data-faults.veral:51:16
  No Term is called `servce`.

  51 |     system     servce
     |                ^^^^^^

  Defined Term ids: service, t-1, t-2, t-3, t-4
  Did you mean `service`?
```

```output docs/errors/data-faults.out
error: unknown-term
  data-faults.veral:56:16
  No Outcome is called `O-9`.

  56 |     serves     O-9
     |                ^^^

  Defined Outcome ids: O-2, O-3, O-4, O-5, O-6
```

**Fix:** correct the spelling, add the missing block, or pass the file that holds it. References are resolved across every
file you pass, so a file left out of the command line is a common cause. When no id of that class exists at all, the note says
so instead of listing ids.

## `missing-field`

A field that must appear is absent. A field with no mark must appear once, and a `+` field at least once.

```output docs/errors/data-faults.out
error: missing-field
  data-faults.veral:17:1
  Term t-3 has no `meaning` line.

  17 | Term t-3
     | ^^^^^^^^

  The schema needs one `meaning` line (schema line 14).
```

**Fix:** add the line. The same code reports the **orphan scenario**: a Scenario with no `verifies` line (the field is marked
`+`), so every scenario has to say what it is evidence for.

```output docs/errors/data-faults.out
error: missing-field
  data-faults.veral:149:1
  Scenario S-1 has no `verifies` line.

  149 | Scenario S-1
      | ^^^^^^^^^^^^

  The schema needs at least one `verifies` line (schema line 40).
```

In a schema, `missing-field` also means a class with no `id` field, or a slot table with no line for one enum value.

## `repeated-field`

A field that takes one value was given twice.

```output docs/errors/data-faults.out
error: repeated-field
  data-faults.veral:24:5
  `word` is given more than once, but it takes one value.

  24 |     word       four again
     |     ^^^^

  Expected: one line. Mark the field `*` or `+` in the schema to allow several.
```

**Fix:** remove the extra line, or, if several values are right, mark the field `*` or `+` in the schema. The error is on the
second line, not the first.

## `bad-id`

Two different problems use this code. The first: an id that does not match the pattern of its class.

```output docs/errors/data-faults.out
error: bad-id
  data-faults.veral:29:13
  `RX-5` is not a valid id for a Requirement.

  29 | Requirement RX-5
     |             ^^^^

  Expected: an id that matches /R-[0-9]+/ (schema line 19)
  Ids look like `R-1` or `R-6`.
```

The pattern must match the whole id. A class whose `id` has no pattern takes letters, digits, `-` and `_`.

The second: an id used twice in one class, across all the files you passed. The second one is reported, and the note says where the
first one is.

```output docs/errors/data-faults.out
error: bad-id
  data-faults.veral:39:6
  `service` is already the id of a Term (line 13 of base.veral).

  39 | Term service
     |      ^^^^^^^

  Expected: each id is used once in its class.
```

**Fix:** change the id, or delete the duplicate block. An invalid id is reported once; the duplicate shows after you correct it.

## `unknown-class`

A block starts with a word that is not a class.

```output docs/errors/data-faults.out
error: unknown-class
  data-faults.veral:45:1
  No class is called `Widget`.

  45 | Widget w-1
     | ^^^^^^

  Classes: Term, Requirement, Scenario, Person, Outcome
```

**Fix:** use a class from the list. The lines under a block of an unknown class are not checked. In a schema, the same code is
used for a field whose type does not exist (see below).

## `rule-failed`

A rule of the schema does not hold. This one code covers the most messages; each is shown with the rule it comes from. The
message names the rule, the schema line it is on, and what to change. These are the rules of the shipped requirements schema.

### The slot table

A pattern needs its slots and forbids the others. Four messages:

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:60:5
  Requirement R-7 has pattern event, which needs a `when` line.

  60 |     pattern    event
     |     ^^^^^^^^^^^^^^^^

  The slot line (schema line 59):
      event       when
  Add a `when` line, or set `pattern` to one of: ubiquitous, state, unwanted, optional, complex.
```

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:70:5
  Requirement R-8 has pattern ubiquitous, which uses no slot, so it must have no `when` line.

  70 |     pattern    ubiquitous
     |     ^^^^^^^^^^^^^^^^^^^^^
  73 |     when       something happens
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

  The slot line (schema line 58):
      ubiquitous  none
  Remove the `when` line, or set `pattern` to one of: event, state, unwanted, optional, complex.
```

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:81:5
  Requirement R-9 has pattern state, which uses `while` only, so it must have no `when` line.

  81 |     pattern    state
     |     ^^^^^^^^^^^^^^^^
  85 |     when       something happens
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^

  The slot line (schema line 60):
      state       while
  Remove the `when` line, or set `pattern` to one of: ubiquitous, event, unwanted, optional, complex.
```

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:93:5
  Requirement R-10 has pattern complex, which needs at least 2 of `when`, `while`, `if`, `where`; it has 1.

  93 |     pattern    complex
     |     ^^^^^^^^^^^^^^^^^^

  The slot line (schema line 63):
      complex     at least 2
  Add a `while`, `if` or `where` line, or set `pattern` to one of: ubiquitous, event, state, unwanted, optional.
```

**Fix:** either add or remove the slot line, or choose the pattern that fits the sentence. A pattern that uses a single slot says
which one; one that uses none says so.

### Approved and verified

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

**Fix:** write a scenario that verifies it, or add a `waiver` line that says why no scenario is needed.

### The gate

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

**Fix:** the choice is yours and not the checker's. Either a person adopts the outcome, or the requirement stops serving it, or
it goes back to draft. There is one error for each outcome that is not adopted.

### Who owns an outcome

Two messages, one for each form of the rule. A missing line:

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:128:5
  Outcome O-3 breaks a rule: its standing is adopted but it has no adopted_by.

  128 |     standing   adopted
      |     ^^^^^^^^^^^^^^^^^^

  The rule (schema line 69):
      if standing = adopted then adopted_by not empty
  Add a `adopted_by` line, or set `standing` to one of: unwritten, proposed, held, retired.
```

A line that must not be there (the same kind of message is used for `held` and `unwritten`):

```output docs/errors/data-faults.out
error: rule-failed
  data-faults.veral:134:5
  Outcome O-4 breaks a rule: its standing is proposed, so it must have no `adopted_by` line.

  134 |     standing   proposed
      |     ^^^^^^^^^^^^^^^^^^^
  136 |     adopted_by u-1
      |     ^^^^^^^^^^^^^^

  The rule (schema line 70):
      if standing = proposed then adopted_by empty
  Remove the `adopted_by` line, or set `standing` to one of: unwritten, held, adopted, retired.
```

**Fix:** an outcome is `adopted` only when a named Person adopts it. Do not add an `adopted_by` line to an outcome nobody has
adopted; change its `standing` to say what it is. (The checker cannot tell who typed the line; see
[chapter 3](03-outcomes-and-whys.md).)

### The placeholder rule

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

**Fix:** write the why yourself, or change the standing back to `unwritten`. The same message is used for `evidence`.

### Adopted but not served

This is not a fault. An adopted outcome that no requirement serves is a goal that nothing is working towards, and `veral check`
passes it; `veral lint` reports it as a finding that names the outcome (`<file>:<line>: O-6: the outcome is adopted, but no
requirement serves it. ...`). **Fix:** add a `serves` line for it to a requirement, or change the standing if the outcome is no
longer in play.

Any rule you write yourself fails with a plain "breaks a rule" message, which names the rule, its schema line and a fix.

### Rank blocks

A rank block uses `rule-failed`, `repeated-field`, `syntax` and `unknown-term`. [Chapter 5](05-ranking.md) explains the rules.
This file holds an adopted outcome left out of every tier, an id twice in a tier, a retired outcome in a tier, tiers out of
order, and an id that is no outcome:

```output docs/errors/rank-faults.out
error: rule-failed
  rank-faults.veral:28:1
  O-2 is adopted but sits in no tier of `rank Outcome`; add it to a tier line.

  28 | Outcome O-2
     | ^^^^^^^^^^^

error: repeated-field
  rank-faults.veral:41:5
  O-1 appears twice in `rank Outcome` (tier 1 and tier 1); keep it in one tier.

  41 |     1  O-1 O-1
     |     ^^^^^^^^^^

error: rule-failed
  rank-faults.veral:42:5
  O-3 is retired, so it may not be ranked; remove it from its tier.

  42 |     3  O-3
     |     ^^^^^^

  May be ranked: adopted, proposed, held.

error: rule-failed
  rank-faults.veral:43:5
  Tier 2 comes after tier 3; write the tiers in increasing order.

  43 |     2  O-9
     |     ^

  Tier numbers may skip (1, 3, 7 is fine); they must only increase.

error: unknown-term
  rank-faults.veral:43:8
  No Outcome is called `O-9`.

  43 |     2  O-9
     |        ^^^

  Defined Outcome ids: O-1, O-2, O-3

5 problems in 1 file.
```

Three more faults of the block itself: a tier that is not a number, a tier number written twice, and a second `rank` block for
the class.

```output docs/errors/rank-blocks.out
error: syntax
  rank-blocks.veral:41:5
  `one` is not a tier number.

  41 |     one O-1
     |     ^^^

  Expected: a whole number from 1, as in `1  O-1 O-4`.

error: repeated-field
  rank-blocks.veral:43:5
  Tier 2 is written twice in `rank Outcome`; put its ids on one line.

  43 |     2  O-3
     |     ^

error: repeated-field
  rank-blocks.veral:45:1
  There is more than one `rank Outcome` block; the first is at line 40 of rank-blocks.veral. Keep one block.

  45 | rank Outcome
     | ^^^^^^^^^^^^
```

**Fix:** put every adopted outcome in a tier; keep each outcome in one tier; rank only the standings that `allow` lists; write the
tiers in increasing order, once each, as whole numbers; keep one `rank` block for the class.

## `syntax`

The file cannot be read as the language. The parser **stops at the first problem of a file**: fix it, run again, and the next one
shows. A file with a bad indent or a tab is the one exception: the lexer reports its own first problem as well.

A header line with a second word. An id is one word.

```output docs/errors/syntax-header.out
error: syntax
  syntax-header.veral:2:10
  `extra` is a second word on a header line; an id is one word.

  2 | Term t-1 extra
    |          ^^^^^

  Expected: <Class> <id>, with the id as one word.

1 problem in 1 file.
```

A field line with no value, and, further down, a tab:

```output docs/errors/syntax-value.out
error: syntax
  syntax-value.veral:3:5
  The field `word` has no value.

  3 |     word
    |     ^^^^

  Expected: a value after the field name, on the same line or on the lines indented under it.

error: syntax
  syntax-value.veral:8:1
  A tab is not allowed; indent with spaces.

  8 | →word       two
    | ^

  Expected: a line starts with 0, 4 or 8 spaces, and no tab is used.

2 problems in 1 file.
```

A field line with no block above it, and an indent that is not 0, 4 or 8:

```output docs/errors/syntax-orphan.out
error: syntax
  syntax-orphan.veral:2:5
  A field line needs a block header above it.

  2 |     word       one
    |     ^^^^^^^^^^^^^^

  Expected: a block header such as `<Class> <id>`, then field lines under it.

error: syntax
  syntax-orphan.veral:5:1
  The indent is 6 spaces; a line starts with 0, 4 or 8 spaces.

  5 |       word       two
    | ^^^^^^

  Expected: 0 spaces for a block header or a declaration, 4 for a field line, 8 for a continuation line.

2 problems in 1 file.
```

**Fix:** a line starts with 0 spaces (a block header), 4 (a field line) or 8 (more text of the value above). Only the plain space
separates: a tab is refused as shown, and so is any other whitespace character, such as a no-break space, with a message that
names the character by its code. A line of 8 spaces with no field line above it, or in a schema, is a `syntax` error too, because
there is no value to continue.

## Faults in the schema

These are about the schema file, not the data. They are listed together, because a schema is checked whole. The data is not
checked until the schema has none.

```output docs/errors/schema-faults.out
error: syntax
  schema-faults.veral:3:6
  `Size` is already the name of an enum or class (line 2).

  3 | enum Size: huge | tiny
    |      ^^^^

  Expected: each enum and class has a name of its own.

error: missing-field
  schema-faults.veral:5:7
  The class Thing has no `id` field.

  5 | class Thing
    |       ^^^^^

  Expected: a field line `id  identifier`.

error: unknown-class
  schema-faults.veral:10:16
  No type, enum or class is called `Gadget`.

  10 |     thing      Gadget
     |                ^^^^^^

  Types: text, identifier, Size, Size, Thing, Holder, Shape

error: syntax
  schema-faults.veral:12:5
  The class Holder has the field `size` twice.

  12 |     size       Size
     |     ^^^^

  Expected: each field once in a class.
```

```output docs/errors/schema-faults.out
error: syntax
  schema-faults.veral:15:27
  This is not a pattern the language can read.

  15 |     id         identifier /S-[a-/
     |                           ^^^^^^^

  Expected: /<pattern>/, as in `/R-[0-9]+/`.
```

```output docs/errors/schema-faults.out
error: unknown-value
  schema-faults.veral:17:24
  `medium` is not a value of Size.

  17 | rule Holder: if size = medium then label not empty
     |                        ^^^^^^

  Expected one of: small, large

error: unknown-field
  schema-faults.veral:17:36
  The class Holder has no field called `label`.

  17 | rule Holder: if size = medium then label not empty
     |                                    ^^^^^

  Fields of Holder: id, thing, size, size
```

```output docs/errors/schema-faults.out
error: unknown-field
  schema-faults.veral:18:55
  The field `label` of Thing is not a reference to Holder.

  18 | rule Holder: if size = small then referenced by Thing.label or size not empty
     |                                                       ^^^^^

  Thing has no field that refers to Holder.

error: syntax
  schema-faults.veral:19:19
  The field `id` of Holder is not an enum, so a summary cannot go by it.

  19 | summary Holder by id
     |                   ^^

  Expected: a field whose type is an enum.
```

(The type list shows `Size` twice because the schema declared it twice: it is the first problem above.)

**Fixes, in order:** give each enum and class its own name; add `id  identifier` to the class; use a type that exists (`text`,
`identifier`, an enum or a class); write each field once; write the pattern between slashes as a regular expression (`[a-` is
not one); use a value of the enum in a rule; name a field that the class has; in `referenced by D.g`, make `g` a field of `D`
whose type is the rule's class; in `summary`, go by a field whose type is an enum.

### The gate and the rank in a schema

A gate must go through a reference field. A rank must go by a field with no mark, and a class has one rank declaration.

```output docs/errors/schema-rank.out
error: syntax
  schema-rank.veral:11:39
  The field `other` of Item is not a reference, so a rule cannot go through it.

  11 | rule Item: if level = high then every other has level = high
     |                                       ^^^^^

  Expected: a field whose type is a class.

error: syntax
  schema-rank.veral:12:14
  The field `tag` of Item is not a single required value, so a rank cannot go by it.

  12 | rank Item by tag: allow low, require high
     |              ^^^

  Expected: a field with no mark.

error: syntax
  schema-rank.veral:13:6
  The class Item already has a rank (line 12).

  13 | rank Item by level: allow low high
     |      ^^^^

  Expected: one rank for each class.

3 problems in 1 file.
```

The same `rank` line also requires a value (`high`) that its `allow` list does not hold; that is a further message, shown once
the first is fixed.

### The slot table

```output docs/errors/schema-slots.out
error: missing-field
  schema-slots.veral:11:1
  The slot table for Thing by kind has no line for `c`.

  11 | slots Thing by kind: x | y | z
     | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

  Expected: one line for each value of the enum.

error: syntax
  schema-slots.veral:11:30
  The slot `z` of Thing is not optional; mark it `?` in the class.

  11 | slots Thing by kind: x | y | z
     |                              ^

  Expected: a field marked `?`.

error: repeated-field
  schema-slots.veral:13:5
  The slot table for Thing by kind has two lines for `a`.

  13 |     a  y
     |     ^

  Expected: one line for each value of the enum.

error: syntax
  schema-slots.veral:14:17
  `at least 5` is out of range; the table has 3 slots, so the number is 1 to 3.

  14 |     b  at least 5
     |                 ^

  Expected: a number from 1 to the number of slots.

4 problems in 1 file.
```

**Fix:** every value of the enum gets exactly one line; every slot is a field marked `?`; `at least n` is a number from 1 to
the number of slots.

### A line the grammar cannot read

```output docs/errors/schema-syntax.out
error: syntax
  schema-syntax.veral:2:1
  `clas` does not start an enum, a class, a rule, a slots table, a summary or a rank.

  2 | clas Thing
    | ^^^^

  Expected: enum, class, rule, slots, summary or rank at the start of the line.
  Did you mean `class`?

1 problem in 1 file.
```

## Messages of `veral show`

`veral show` runs the same checks, so it prints the same errors. It has two messages of its own. It needs a schema that has the
classes and fields of a requirements schema (chapter 8); with another schema it exits with 2.

```output docs/errors/show-schema.out
veral show needs a schema with a class Requirement (fields system, obligation, response and status, each with no mark), a class Scenario (field verifies), and a class for the system that has a field word with no mark.
```

When the files pass but hold no requirement, it exits with 1.

```output docs/errors/show-nothing.out
veral: no Requirement found in the data files; a show of nothing is not a pass.
```

## The command cannot run (exit 2)

When the files cannot be read, the arguments are wrong, or the data files hold no block, the command prints a short message and
exits with 2. A check of nothing is not a pass.

```output docs/errors/no-items.out
veral: no item found in the data files; a check of nothing is not a pass.
```

With too few arguments it prints its usage:

```output docs/errors/bad-args.out
usage: veral check <schema> <data>... [--format text|json]
       veral show <schema> <data>...
       veral emit <schema> <data>... --out <path> [--spec <name>]
       veral lint <schema> <data>... [--all]

lint checks the length of the sentence, banned words, the obligation and the source line, and an adopted outcome that no requirement serves; voice, tense and one thing in each sentence stay a human review.

Run `veral --help` for all commands.
```

## What is not shown here

The language has more messages than these cases, mostly small variations of the ones above: further messages for a malformed
enum line, a class line, a rule line, a rank or summary line, or a field declaration, and for an unreadable file. They all follow
the same shape (a sentence, the marked line, an `Expected:` note), and the full list, by rule, is in [SPEC.md](../SPEC.md)
section 7. The cases above are the ones a person writing requirements will meet.
