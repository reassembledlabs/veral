# 6. Schemas

The schema is where a team says what its requirements look like: the kinds of thing, their fields, and the rules. It is written
in the same plain-text syntax as the data, and it is checked before any data is. Most people only need to read one; the shipped
[`examples/schema.veral`](../examples/schema.veral) is a good one to start from. This chapter covers each kind of declaration a
schema can hold: enums, classes, rules, slot tables, `summary` and `rank`. The full grammar is in [SPEC.md](../SPEC.md).

## Enums

An enum is a closed list of values. A value is letters, digits, `_` or `-`.

```veral examples/schema.veral
enum Status: draft | approved | retired
```

A field of this type takes one of the three values and nothing else.

## Classes and fields

A class is a kind of thing, and each line under it is a field: a name, an optional mark, and a type.

```veral docs/first/schema.veral
class Box
    id         identifier /B-[0-9]+/
    label      text
    size       Size
    note?      text
    parts*     Part
```

The **type** of a field is one of:

- `text`: any text, to the end of the line.
- `identifier`: only for `id`. An optional `/pattern/` says what an id looks like; it must match the whole id.
- the name of an **enum**: one of its values.
- the name of a **class**: a *reference*, the id of a block of that class (`parts` above refers to `Part` blocks, and `veral`
  checks that each exists).

Every class has an `id` field, with no mark.

## Marks: `?` `*` `+`

The mark is written right after the field name, with no space.

| Mark | Meaning | Lines in a block |
|---|---|---|
| none | exactly one | 1 |
| `?` | optional | 0 or 1 |
| `*` | many, possibly none | 0 or more |
| `+` | one or more | 1 or more |

A field with `*` or `+` repeats its line, once for each value. Too few lines is `missing-field`; too many is `repeated-field`.

## The word `unhashed`

A field line may end with the word `unhashed` after its type, as in `title?  text unhashed`. The field is checked, shown and linted like
any other, and `veral emit` writes it in `fields`; the only difference is that the item hash leaves it out, so a change to it moves no
hash and not the digest (chapter 11). Write it once, at the end of the line; the field `id` takes none. The shipped
`examples/schema.veral` marks `title`, `owner`, `status`, `approved_by` and `approved_at` on `Requirement`. Marking or unmarking a
field changes the schema text, so it moves the schema hash. Three mistakes are `syntax` faults (`veral-core/src/schema_parser.rs`): `unhashed`
on `id` ("The field `id` is always in the hash and takes no `unhashed`."), a second `unhashed` ("`unhashed` is written once at most.")
and any word after it ("Nothing may follow `unhashed`."). The word is an open choice (SPEC.md O29).

## Patterns

A pattern after `identifier` says which ids are valid. It is a regular expression between slashes, and it must match the whole id
(`/R-[0-9]+/` accepts `R-12` and refuses `R-12x`). Use `[0-9]` for digits: the shortcuts `\d` and `\w` and flags like `(?i)` are
not available. Without a pattern an id may be letters, digits, `-` and `_`.

## Rules

A rule is one line that begins `rule <Class>: if <field> = <value> then ...`, and the end tells which form it is. The words are
read by place, so a field may even be called `if` or `then`.

**Not empty**: when the condition holds, the field must have a line.

```veral docs/first/schema.veral
rule Box: if size = large then note not empty
```

**Empty**: when the condition holds, the field must have no line.

```veral examples/schema.veral
rule Outcome: if standing = proposed then adopted_by empty
```

**Referenced by**: when the condition holds, some block of another class must refer to this one, or this one must have a line of
a field. The `or` part is optional.

```veral examples/schema.veral
rule Requirement: if status = approved then referenced by Scenario.verifies or waiver not empty
```

**Every ... has**: when the condition holds, each outcome in a reference field must have a given value. This is the gate of
[chapter 3](03-outcomes-and-whys.md).

```veral examples/schema.veral
rule Requirement: if status = approved then every serves has standing = adopted
```

**Not placeholder**: when the condition holds, the field must not hold the text `TODO(`.

```veral examples/schema.veral
rule Outcome: if standing = adopted then why not placeholder
```

## Slots

A slot table says, for each value of an enum, which optional fields a block uses. It is how the six EARS patterns are written
([chapter 2](02-requirements.md)).

```veral examples/schema.veral
slots Requirement by pattern: when | while | if | where
    ubiquitous  none
    event       when
    state       while
    unwanted    if
    optional    where
    complex     at least 2
```

The first line names the class, the enum field (`by pattern`) and the group of slots. Each line gives one value of the enum and
one of: `none` (no slot has a line), a list of slots (those have a line and the others of the group have none), or `at least n`
(at least `n` slots have a line, none is forbidden). Every value of the enum has exactly one line, or the schema is faulty. Each
slot is a field marked `?`.

## `summary` and `rank`

`summary` adds a count line to every pass:

```veral examples/schema.veral
summary Outcome by standing
```

`rank` puts the instances of a class in tiers, as [chapter 5](05-ranking.md) explains:

```veral examples/schema.veral
rank Outcome by standing: allow adopted proposed held, require adopted
```

Both go by an enum field. A class has at most one `rank` declaration, and its field has no mark, so every instance has a value.

## A complete small schema

The schema of the first chapter holds an enum, two classes, marks, a pattern and a rule:

```veral docs/first/schema.veral
enum Size: small | medium | large

class Part
    id         identifier
    word       text

class Box
    id         identifier /B-[0-9]+/
    label      text
    size       Size
    note?      text
    parts*     Part

# a large box must say why it is large
rule Box: if size = large then note not empty
```

## Mistakes in a schema

A schema with a fault is reported alone, and no data is checked until it is fixed. A class with no `id`, an unknown type, a field
named twice, a pattern that is not a regular expression, a rule that names a value or a field that does not exist, a slot table
with a missing line, a rank that goes by a field with a mark: each is shown, with its message, in
[chapter 9](09-errors.md#faults-in-the-schema).
