# 1. Getting started

`veral` checks requirements that you write in plain text files. You write the requirements; `veral` finds the mistakes that a
person reviewing a long list would miss: a reference to something that does not exist, a requirement that needs a scenario and
has none, a goal that nobody has named as adopted. It does not judge whether a requirement is good. [Chapter 10](10-what-a-pass-promises.md)
says exactly what a pass does and does not mean.

Three words you will see at once: a **requirement** says what the system shall do; a **scenario** is a concrete case that illustrates the
expected behaviour; an **outcome** is a goal that requirements serve, and it is **adopted** when a named person has claimed it.
A requirement that is `approved` must have a scenario, or a **waiver**, a line that states why it has none. The
[README](../README.md#what-you-write) shows a real requirement and scenario, and chapters 2 to 4 explain them.

**Why bother?** A reviewer's attention drifts on a long list, and `veral` does not. Once it has read every line, your review can
go to the question only a person can answer: are these the right requirements? This chapter gets you from nothing to a first
pass in a few minutes. You do not need to understand everything first; try the commands, then read how to read the output.

## Build it

You need a copy of this repository (the language crate and guide live in `veral-core/`) and Rust, which you can install with
[rustup](https://rustup.rs). The repository asks for Rust 1.99 or newer (`rust-version` in `Cargo.toml`). Clone it with git and go
into the clone. To check Rust first, run `rustc --version`; it should print 1.99 or newer.

From the root of the repository (the folder that holds `Cargo.toml` and `veral-core/`), install the program, then go to the
`veral-core` folder:

```shell
cargo install --locked --path .
cd veral-core
```

In this guide, `veral` means that program, and every command is run from the `veral-core` folder of the repository (the one that holds
`docs/` and `examples/`), so that the file names in them are right. If you would rather not install it, build it with
`cargo build --release -p veral` from the root and run it by its path, `../target/release/veral`, from the `veral-core` folder.

## Two kinds of file

`veral` always reads one **schema** and one or more **data files**.

- The **schema** says what may be written: which kinds of thing exist, which fields each has, and which rules must hold.
- The **data files** hold the things themselves, the requirements.

A small schema for this chapter is [`first/schema.veral`](first/schema.veral), here in full. It describes boxes that hold parts:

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

- `enum` makes a closed list of values.
- `class` makes a kind of thing. Each line under it is one field, with its name and its type. Every class has an `id`; the text
  between slashes says which ids are valid.
- A mark after a field name says how many lines it takes: `?` is optional, `*` is any number. Chapter 6 lists them all.
- `parts*` is a multi-value field: the `parts` line may be written any number of times (none, one or several), once for each
  `Part` the box holds.
- `class Part` has `id identifier` with no pattern between slashes, so any id of letters, digits, `-` and `_` is valid (`lid`
  below). `Box` gives a pattern, so its ids must look like `B-1`.
- A field whose type is a class (`parts`, of type `Part`) is a reference to a block of that class.
- A line that starts with `#` is a comment.
- `rule` says something that must hold: here, a large box has a `note` line.

## Your first file

A data file is a list of **blocks**. A block starts with a class name and an id, on one line with no indent. Its fields come under
it, indented by four spaces.

```veral docs/first/first.veral
Part lid
    word       lid

Box B-1
    label      A small box
    size       small
    parts      lid
```

The file is [`first/first.veral`](first/first.veral). The value of a field is the rest of the line: no quotes. The value of `parts`
is the id of a `Part`, a reference, and `veral` checks that the part exists.

## Run `veral check`

```sh . docs/first/first.out
veral check docs/first/schema.veral docs/first/first.veral
```

(The words after the three backticks are labels for the tests: they name the folder to run in and the file the output is checked
against. You can ignore them.)

The schema comes first, then the data files. A pass prints three lines and exits with 0:

```output docs/first/first.out
structure ok: 2 items in 1 file (1 Part, 1 Box)
checked:      well-formed; references resolve; ids match their patterns; 1 if-then rule
not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern
```

How to read them:

- **`structure ok`** says what was read: how many items, in how many files, and how many of each class.
- **`checked:`** lists the kinds of check the schema asked for, with how many rules of each kind it declares. It does not count
  how many fired.
- **`not checked:`** is the same on every pass. It is the list of things `veral` does not do, so that a pass is not mistaken for
  more than it is.

A schema with an outcome layer adds a line between the first and the second, such as `Outcome by standing: 1 proposed, 1
adopted`. Here is the pass of the password reset example, which is the example you will use for the rest of the guide. (Its
command lists the schema and then three data files, because this example keeps its people, outcomes and requirements apart.)

The longer `checked:` line of that pass uses words you have not met yet:

- A **referenced-by rule** says that one thing must be named by another: an approved requirement must be named by a scenario (or
  carry a waiver). (That an adopted outcome is served by a requirement is not a rule of the schema; `veral lint` reports one that
  is not.)
- The **gate rule** says an approved requirement may serve only adopted outcomes ([chapter 3](03-outcomes-and-whys.md)).
- A **rank table** puts outcomes in tiers, and a requirement's priority comes from its outcome ([chapter 5](05-ranking.md)).
- A **slot table** says which optional parts each pattern of requirement may use ([chapter 2](02-requirements.md)).
- The **glossary** is the list of `Term` entries that requirements name in their `system` and `uses` lines. On the `not checked:`
  line, **slot text** is the free words in those parts (`if`, `response` and so on): `veral` does not check them against the
  glossary.

The example is a long file, so the guide quotes excerpts of `examples/password-reset.veral`; each is marked as one.

```sh . examples/password-reset.check.txt
veral check examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
```

```output examples/password-reset.check.txt
structure ok: 17 items in 3 files (4 Term, 7 Requirement, 3 Scenario, 1 Person, 2 Outcome)
Outcome by standing: 1 proposed, 1 adopted
checked:      well-formed; references resolve; ids match their patterns; 6 if-then rules; 1 slot table; 1 referenced-by rule; 1 gate rule; 1 rank table
not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern
```

## When it catches a mistake

This is the useful part. Each problem is printed on the standard error stream, with its place, a sentence and the marked line.
The last line is the count. The exit code is 1. Here is one real message, from the error cases of [chapter 9](09-errors.md): a
requirement names its system `servce`, and no such term exists.

```output docs/errors/data-faults.out
error: unknown-term
  data-faults.veral:51:16
  No Term is called `servce`.

  51 |     system     servce
     |                ^^^^^^

  Defined Term ids: service, t-1, t-2, t-3, t-4
  Did you mean `service`?
```

Read it from the top: the kind of problem, the file, line and column, a plain sentence, the line with `^` under the slip, and a
guess at what you meant. Fix the line and run again. [Chapter 9](09-errors.md) shows the messages you will meet and how to fix them.

| Exit | Meaning |
|---|---|
| 0 | Every check passed. |
| 1 | One or more problems in the files. |
| 2 | The command cannot run: wrong arguments, a file that cannot be read, or no block in the data files. |

## Where to go next

- To write requirements: [chapter 2](02-requirements.md).
- To see a finished, realistic set: [`examples/`](../examples/), with a [bookmarks API](../examples/bookmarks/README.md) and a
  [command-line tool](../examples/cli-tool/README.md) next to the password reset.
- To print the requirements as sentences: [chapter 8](08-veral-show.md).
- To lint the requirements, give the faults as JSON, or write the compiled form for other tools:
  [chapter 11](11-veral-emit.md). Its exit codes are listed there.
