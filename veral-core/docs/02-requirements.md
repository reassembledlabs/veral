# 2. Writing requirements with the EARS slots

A requirement in `veral` is not one sentence. It is a set of **slots**, and the sentence is built from them. The slots follow
**EARS**, the Easy Approach to Requirements Syntax: six patterns, each for one kind of situation. Writing the parts separately is
what lets `veral` check them, and `veral show` prints the sentence for you ([chapter 8](08-veral-show.md)).

## Terms: the glossary

A requirement names its system, and the things it mentions, by **Term**. A Term is a glossary entry:

```veral examples/password-reset.veral
Term reset-link
    word       reset link
    kind       thing
    meaning    A link, sent by email, that lets one person choose a new password once.
    # broader: the more general term; a reset link is a kind of link
    broader    link
```

- `word` is how the term reads in a sentence. `veral show` prints the system by its word.
- `kind` is one of `thing`, `state`, `event`, `action` or `relation`.
- `meaning` says what the term means.
- `broader` (optional) is the more general term: a reset link is a kind of link. `see_also` (any number) points to related terms.

## The parts of a requirement

Every requirement has these fields, whatever its pattern:

| Field | What it holds |
|---|---|
| `id` | `R-` and a number, for example `R-2` |
| `pattern` | one of the six patterns below |
| `system` | the thing that does it: a Term from the glossary |
| `obligation` | `shall`, `should` or `may` |
| `response` | what the system does, written to follow the obligation |
| `status` | `draft`, `approved` or `retired` |
| `uses` | the glossary terms the requirement mentions, one line each (at least one) |
| `serves` | the outcomes it exists for, one line each (at least one; [chapter 3](03-outcomes-and-whys.md)) |

And these are optional: `title`, `owner`, `approved_by`, `approved_at`, `waiver` and `source`. No rule reads them (except that a
`waiver` can stand in for a scenario, [chapter 4](04-scenarios.md)); they are for people.

The **obligation** words are `shall`, `should` and `may`. `veral` gives them no meaning of its own: it keeps the word you wrote and
prints it as it is in the sentence. Use them the way your team does.

Four more fields are the **slots**, written only when the pattern uses them: `when`, `while`, `if` and `where`.

## The six patterns

Each example below is a block of the [password reset example](../examples/password-reset.veral), with the sentence that
`veral show` prints for it.

**Ubiquitous.** Always true. It uses no slot. (The examples leave out their `uses` and `serves` lines, which every requirement
also has.)

```veral examples/password-reset.veral
Requirement R-1
    title      Passwords are stored safely
    pattern    ubiquitous
    system     reset-service
    obligation shall
    response   store each password as a salted hash.
    status     approved
```

```output examples/password-reset.show.txt
The reset service shall store each password as a salted hash.
```

**Event.** Happens when something occurs. It uses `when`.

```veral examples/password-reset.veral
Requirement R-2
    pattern    event
    system     reset-service
    obligation shall
    when       a user submits the reset form with a registered email address
    response   send a reset link to that address.
    status     approved
```

```output examples/password-reset.show.txt
When a user submits the reset form with a registered email address, the reset service shall send a reset link to that address.
```

**State.** True for as long as a situation lasts. It uses `while`.

```veral examples/password-reset.veral
Requirement R-4
    pattern    state
    system     reset-service
    obligation should
    while      an account is locked
    response   withhold the reset link and tell the user to contact support.
    status     draft
```

```output examples/password-reset.show.txt
While an account is locked, the reset service should withhold the reset link and tell the user to contact support.
```

**Unwanted behaviour.** What to do when something goes wrong. It uses `if`.

```veral examples/password-reset.veral
Requirement R-5
    pattern    unwanted
    system     reset-service
    obligation shall
    if         a reset link is used a second time
    response   refuse the second use and leave the account unchanged.
    status     approved
```

```output examples/password-reset.show.txt
If a reset link is used a second time, then the reset service shall refuse the second use and leave the account unchanged.
```

**Optional feature.** Applies only where a feature is present. It uses `where`.

```veral examples/password-reset.veral
Requirement R-6
    pattern    optional
    system     reset-service
    obligation shall
    where      an account has two-factor sign-in
    response   ask for the second factor before it accepts a new password.
    status     draft
```

```output examples/password-reset.show.txt
Where an account has two-factor sign-in, the reset service shall ask for the second factor before it accepts a new password.
```

**Complex.** A combination: at least two of the four slots.

```veral examples/password-reset.veral
Requirement R-7
    pattern    complex
    system     reset-service
    obligation shall
    while      a reset link is open
    when       a user submits a common password
    response   refuse it and ask for another password.
    status     approved
```

```output examples/password-reset.show.txt
While a reset link is open, when a user submits a common password, the reset service shall refuse it and ask for another password.
```

## The slot table, and why a pattern uses only its slots

The schema holds one table that says which slots each pattern uses:

```veral examples/schema.veral
slots Requirement by pattern: when | while | if | where
    ubiquitous  none
    event       when
    state       while
    unwanted    if
    optional    where
    complex     at least 2
```

| Pattern | Slots it uses |
|---|---|
| `ubiquitous` | none |
| `event` | `when` |
| `state` | `while` |
| `unwanted` | `if` |
| `optional` | `where` |
| `complex` | at least two of the four |

A pattern **needs** its slots and **forbids** the others. This is on purpose. The pattern is a promise about the shape of the
sentence: an event requirement is "when something happens". If it also carried a `while` line, it would no longer be an event
requirement, and a reader could not tell which of the two the author meant. A forbidden slot is usually a sign that the wrong
pattern was picked, or that the requirement is really two. Making that a fault turns a vague requirement into a question that
the author answers once, at the time of writing: is this an event, or a complex requirement that has an event and a state?

Complex requirements are the exception, and the table says so with `at least 2`: no slot is forbidden, but one slot alone is a
different pattern.

The faults are `rule-failed` messages that quote the slot line: see [chapter 9](09-errors.md#the-slot-table).

## Long values and the response

A value is the rest of its line. A line of eight spaces under a field continues its value, joined with one space:

```veral examples/cli-tool/requirements.veral
    response   ring the alarm when the time runs out
        and stop it when the user presses any key.
```

`response` is the words after the obligation. Write it so that the obligation and the response read as one sentence: `shall`
followed by `refuse it and ask for another password.`
