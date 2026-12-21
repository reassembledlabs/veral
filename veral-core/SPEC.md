# Veral v0: the language specification

Status: draft. Written from what v0's code does. Where the code does something the spec treats as a choice, the choice is
listed in section 8 (decided choices, and open ones).

The rule form `then g empty` (sections 3.1, 4, 6, 7) and the requirements schema the crate ships (section 10, with its known
limits).

Whole-line comments (2.2), the slot table and the referenced-by rule (3.1, 5 W6 and W7, 6.1 and 6.2), the pass message, the
`show` command (11), and the requirements schema of section 10 without `coverage` and without the 23 rules. L-1 is closed.

Contents: 1 Notation. 2 Lexical grammar. 3 Syntactic grammar. 4 Abstract syntax. 5 Static semantics. 6 Rule semantics as
logic. 7 Error catalogue. 8 Choices. 9 Conformance (what the tests pin). 10 The requirements schema and its known limits.
11 The `show` command. 12 The `emit` command and the compiled form. 13 The `lint` command. 14 `check --format json`.

`veral emit` (12), `veral lint` (13) and `veral check --format json` (14). The choices made there where this spec was silent are
O20 to O28 in section 8, all open. The hash scheme `h2`: the `unhashed` mark (3.1, O29) and the hash rule of 12.2.

## 1 Notation

Productions are written in **W3C EBNF**, the notation of the XML specification: `Name ::= expression`; `'text'` is a literal;
`#xN` is a character by code point; `[a-z]` a class; `[^x]` any character but x; `A - B` a string that matches A and does not
match B; `A?` zero or one, `A*` zero or more, `A+` one or more; `A | B` alternatives; `( )` grouping; `(* ... *)` a comment on
the grammar. A production name is used again, unchanged, by the parser functions (step 2) and by the conformance fixtures
(step 3). The terminal `NEWLINE` ends a line (section 2.1).

The grammar is **line-based and scannerless**: section 2.2 turns the file into its lines (dropping the empty ones), and the
productions of sections 2.3 and 3 describe each line in characters, from its first space. There is no indentation stack and no
INDENT or DEDENT token: a line's layout is one of three literal kinds (J1). The language the productions
define is the language of the lines that the pre-pass of section 2.2 leaves, not of raw files: the empty lines, the trailing
spaces and the leading byte order mark are gone before the productions see the text.

**Parsing class.** The grammar is not LL(1) on characters, and it does not claim to be. The kind of a line (0, 4 or 8 leading
spaces, section 2.2) is decided first, from the line's leading spaces, by the pre-pass; after that, the choice points are:
`Declaration` (the first letter, `e`, `c` or `r`) is LL(1); `FieldLine` needs the word `FieldName` read first (the two
alternatives are told apart after it by `S+` or `NEWLINE`: left-factored, one token); `Continuation?` at the end of a
`FieldLine` against the next `Indent FieldLine` is decided by the kind of the next line (8 spaces or 4); `FieldDecl`, `IdField`
against `OtherField`, needs the whole first word read, because `id` is a prefix of `idx` (one token if a word is a token);
`Pattern` needs one character past a `/` to know whether it closes (a `/` followed by the end of the line) or continues.

## 2 Lexical grammar

### 2.1 Characters
A file is UTF-8 text. A *character* is a Unicode scalar value. Columns and lengths in messages count characters, not bytes.
The only comment is the whole-line comment of section 2.2 (v0.2, P3); no character inside a line starts text that is ignored. A byte order mark (U+FEFF) at the very start of a
file is skipped silently (O12); anywhere else it is an ordinary character.

```
Char        ::= [#x0-#x10FFFF] - OtherWs       (* any character of a line *)
S           ::= #x20                           (* the only whitespace: the only separator *)
OtherWs     ::= [#x9-#xD#x85#xA0#x1680#x2000-#x200A#x2028#x2029#x202F#x205F#x3000]
                                               (* every other Unicode White_Space character: the tab, the line ends, ... *)
NEWLINE     ::= #xA | #xD #xA | EOF            (* the end of a line: LF, CRLF, or the end of a file that has no final newline *)
Letter      ::= [A-Za-z]
Digit       ::= [0-9]
Name        ::= Letter ( Letter | Digit | '_' )*
ValueChar   ::= Letter | Digit | '_' | '-'     (* the characters of an enum value *)
Word        ::= ( Char - S )+                  (* a run with no space *)
```
The productions of this section are lexical: they are read by helper functions (`is_name`, `split_word` and the like) and have
no parser function of their own; the conformance fixtures and the mapping test cover sections 2.3, 3.1 and 3.2 only.
`Name` is ASCII only (section 8, O9). A word of the data (a class name, a field name) is `Word`; the grammar does not require it
to be a `Name`: a data word that is not a field or class of the schema is a fault of the checks (section 5), not of the grammar.

### 2.2 Lines and their three kinds
The file is split into *physical lines* at LF or CRLF (a CR that is not followed by LF is not a line end: it is a character of
`OtherWs`, so rule L1 applies to it). For each physical line, in order:

0. A leading byte order mark of the file is dropped (when the file is read, before its lines are made).
1. If the line contains a character of `OtherWs` anywhere (a tab, a no-break space, a form feed, ...), it is the `syntax` error
   "whitespace" and **lexing stops** (section 7, rule L1). Only the space separates (O10).
2. Trailing spaces are removed. If nothing is left, the line is a **BlankLine** and is dropped. Blank lines are allowed
   anywhere, any number of them.
3. Otherwise count the leading spaces, `n`. The line is one of three kinds, and only these (J1 and O7):
   `n = 0` a **head line** (a block header, or a schema declaration); `n = 4` a **field line** (a data field line, or a field
   declaration of a class); `n = 8` a **continuation line** (more text of the value of the field line, or continuation line, above
   it). Any other `n` is the `syntax` error "indent" and lexing stops (L2); its message names the three depths. After the
   leading spaces the line's text starts with a non-space.

4. **Comments** (v0.2, P3). A line of kind head or field (0 or 4 spaces) whose first character after the spaces is `#` is a
   **comment** and is dropped, like a blank line, before the parsers see the lines. The rest of its text is not read: anything
   without a whitespace other than the space (rule L1) may follow the `#`. A `#` anywhere else is text: inside a value
   (`note  a # b`), or as the first character of a line of 8 spaces (a continuation line, so `# x` there is the text `# x`). A
   comment in the middle of a block does not end it, and a comment between a field line and its continuation lines does not
   split the value. The lines after a comment keep their own numbers in messages. A `#` line of any other depth (2, 6, ...)
   is the `syntax` error "indent" of rule L2. Comments are not part of the model of section 4: the printer of the round-trip
   test prints none from the model, and the parser drops the ones its generator adds, so the round trip shows that they are
   ignored. (Chosen over keeping them: a comment has no place in the model, and no tool yet needs to write a file back.)

A continuation line with no field line or continuation line above it, or in a schema (which has no values to continue), is a
`syntax` error that says so.

**When the lexer stops.** The lexer stops at its first error; the lines before it are still read by the parser. The lexer's
error is **always reported**, after the parser's own first error if it has one (the parser's is earlier in the file). The
parser reads only the lines before the one where the lexer stopped, so a parser fault that arises only from that line is not
reported: a field line at the end of the lines read, with no value of its own and no continuation line, is not reported as
having no value when the lexer stopped at the next line, unless that line starts in column 1 with text (it then opens a new
block, and could not have continued the field). The block the parser was reading when the lexer stopped is *unfinished*
(rule D0) unless the faulty line starts in column 1 with a character that is not whitespace: then it opens a block of its own,
and the block before it is finished and fully checked.

### 2.3 Lexical productions of a line
```
Indent      ::= S S S S                        (* exactly four spaces; a field line has one, a continuation line two *)
Comment     ::= Indent? '#' Char*              (* a whole line, at depth 0 or 4; ignored (section 2.2, step 4) *)
Text        ::= ( Char - S ) Char*             (* the rest of the line, from a non-space; no trailing space *)
```
`Text` has no trailing space only because section 2.2 step 2 removed it before the productions see the line.

A *value* is the text of a field line of the data (section 3.2). A *continued value* is the texts of the line and of its
continuation lines, empty texts left out, joined with **one space**. A value has no quotes and no escape. A value cannot end in
whitespace and cannot be empty.

## 3 Syntactic grammar

### 3.1 The schema
```
Schema       ::= Declaration*
Declaration  ::= EnumDecl | ClassDecl | RuleDecl | ReferencedRuleDecl | GateRuleDecl | SlotsDecl | SummaryDecl | RankDecl
EnumDecl     ::= 'enum' S+ Name S* ':' S* EnumValue ( S* '|' S* EnumValue )* NEWLINE
EnumValue    ::= ValueChar+
ClassDecl    ::= 'class' S+ Name NEWLINE ( Indent FieldDecl )*
FieldDecl    ::= IdField | OtherField
IdField      ::= 'id' S+ 'identifier' ( S+ Pattern )? NEWLINE
OtherField   ::= ( Name - 'id' ) Mark? S+ TypeName ( S+ Unhashed )? NEWLINE
Mark         ::= '?' | '*' | '+'               (* none means exactly one *)
Unhashed     ::= 'unhashed'                    (* the field is left out of the item hash only (O29); once, on a field line, never on `id` *)
TypeName     ::= Name - 'identifier'           (* 'text', an enum name or a class name; which one is section 5 *)
RuleDecl     ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ Name S+ ( 'not' S+ ( 'empty' | 'placeholder' ) | 'empty' ) NEWLINE
ReferencedRuleDecl ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ 'referenced' S+ 'by' S+ Name '.' Name ( S+ 'or' S+ Name S+ 'not' S+ 'empty' )? NEWLINE
GateRuleDecl ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ 'every' S+ Name S+ 'has' S+ Name S+ '=' S+ Word NEWLINE
SummaryDecl  ::= 'summary' S+ Name S+ 'by' S+ Name NEWLINE
RankDecl     ::= 'rank' S+ Name S+ 'by' S+ Name S* ':' S* 'allow' ( S+ EnumValue )+ ( S* ',' S* 'require' ( S+ EnumValue )+ )? NEWLINE
SlotsDecl    ::= 'slots' S+ Name S+ 'by' S+ Name S* ':' S* ( Name - ( 'none' | 'at' ) ) ( S* '|' S* ( Name - ( 'none' | 'at' ) ) )* NEWLINE ( Indent SlotLine )*
SlotLine     ::= EnumValue S+ ( 'none' | 'at' S+ 'least' S+ Digit+ | ( Name - ( 'none' | 'at' ) ) ( S+ ( Name - ( 'none' | 'at' ) ) )* ) NEWLINE
Pattern      ::= '/' Char+ '/'                  (* the last element of IdField: the rest of the line, from its first '/' to its last (J2) *)
```

**The slot table (v0.2, P2)** `slots C by b: s1 | s2 | ...` names the class `C`, an enum field `b` of it (`by`) and the group
`G` of slots, which are optional fields of `C`. Under it, one line for each value of the enum says which slots an instance with
that value uses: `none` (no slot has a line), a list of slots (those have a line, the other slots of the group have none),
or `at least k` (at least `k` slots of the group have a line, no slot is forbidden). The words `none` and `at` start a line,
so they cannot be slots of a group (a `syntax` error at the group). It reads as the EARS table, one line for each pattern.
`SlotsDecl` and `SlotLine` are the table. It uses the 0/4 layout of `class` (a declaration at depth 0, its lines at depth 4), so
it adds one declaration and no new line ending. `Digit+` is a whole number; `at least` with anything else after it is a `syntax`
error.

**The referenced-by rule (v0.2, P4)** `rule C: if f = v then referenced by D.g or h not empty` takes any class `D`, a reference
field `g` of `D` whose type is `C`, and any field `h` of `C`. It says: an instance of `C` with `f = v` is named by some
instance of `D` in `g`, or has a line of `h`. The rule grammar stays positional: the sixth word `referenced` and the seventh
word `by` select this form (the other form's seventh word is `empty` or `not`), so a field may still be called `referenced`,
`by` or `or`. The word `referenced` is neutral on purpose: the same form states "every Scenario is verified by..." from the
Requirement side as `referenced by Scenario.verifies`. (The shipped schema once stated "every adopted Outcome is served by some
Requirement" as `referenced by Requirement.serves`; now that is a `veral lint` finding, section 13, not a rule.)

`Pattern` is a syntactic production, the last element of `IdField`: it is the rest of its line, it starts with `/`, and the last
character of the line is its closing `/` (a `/` may also occur inside it; the closing one is the one followed by the end of the
line, so there is one parse). This holds while `Pattern` is the last thing on its line, and it relies on the removal of
trailing spaces of section 2.2 step 2: `id identifier /a/   ` has the pattern `a` because the spaces were removed first.

`RuleDecl` has two forms: `then g not empty` (the field has a line) and `then g empty` (the field has no line). Both are one
line. The rule grammar is **positional**: the words of a rule are, in order, `if`, a field name, `=`, a value, `then`, a field
name, and then `not empty` or `empty`. Which word is which is told by its place, never by what it spells, so a field may be named
`if`, `then`, `not`, `empty`, `when`, `while` or `where`: `rule Requirement: if pattern = unwanted then if not empty` has the field
`if` as its sixth word, and the keyword `if` as its first. The one choice, the form of the end, is told by the seventh word:
`empty` ends the rule in the `empty` form (`then not empty` is the field `not` that must be empty), and `not` starts `not empty`
(`then not not empty` is the field `not` that must not be empty). The same holds in a field declaration (`if? text`: a field name
is any `Name`) and in the data (`FieldName` is any `Word`): no word of the language is reserved inside a line (note (d)).

**The `unhashed` mark (h2, O29)** `title?  text unhashed` is the word after the type. A marked field is checked, shown, linted and
emitted like any field and stays in `fields` of `veral emit`; only the item hash (12.2) leaves it out. The word is written once, at
the end of a field line; a second `unhashed` is a `syntax` error (`` `unhashed` is written once at most. ``), a word after it is one
(`` Nothing may follow `unhashed`. ``), and the field `id` takes none (`` The field `id` is always in the hash and takes no `unhashed`. ``).
The word is not reserved: a type may be named `unhashed` (`size  unhashed` is a field of that type), and a value in data may be
`unhashed`.

Notes. (a) The mark is written directly after the field name, with no space. (b) `id` is the one field of type `identifier`,
it takes no mark, and only it may have a `Pattern`; those restrictions are in the grammar (O1, O2). (c) That a `Pattern` is a
regular expression is rule P1 of section 5: the checker applies it, not the parser (a schema that only parses may hold a
pattern that is no regular expression). (d) `enum`, `class` and `rule` are reserved
only at the start of a line. (e) One schema declaration is one line; there is no continuation line in a schema, and a schema
line of 8 spaces, or a field line that is not under a class, is a `syntax` error. (f) An enum has at least one value.

### 3.2 The data
```
Data          ::= Block*
Block         ::= Header NEWLINE ( Indent FieldLine )*
Header        ::= ClassName S+ Id
ClassName     ::= Word                         (* a word, up to the first space *)
Id            ::= Word                         (* one word (O14); a second word is a syntax error *)
FieldLine     ::= FieldName S+ Text NEWLINE Continuation?
                | FieldName NEWLINE Continuation
FieldName     ::= Word
Continuation  ::= ( Indent Indent ContinuationLine )+
ContinuationLine ::= Text NEWLINE
```
Notes. (a) A block starts at column 1, its field lines start with exactly 4 spaces, its continuation lines with exactly 8. (b) The id of a
block is in its header; a field line named `id` is a fault of the checks (rule D4). (c) A field with a value on its own line may
also have continuation lines; a field with no text on its own line must have at least one. (d) A `Data` file with no block is
a valid `Data` (it has zero items; the *command* refuses a check of nothing, section 7). (e) The parser **stops at the first
syntax error of a file**; the blocks before it are kept, and the block it stopped inside is *unfinished* (section 5, D0). The
lexer's own error, if it stopped, is reported as well (section 2.2).

## 4 Abstract syntax (the model)

What the parser builds, and what the printer of the round-trip test prints back. Spans (line, column) are not part of it.
```
SchemaModel ::= enums: [ (name, [value]) ]  classes: [ (name, [FieldModel]) ]  rules: [ RuleModel ]
                referenced-rules: [ ReferencedRuleModel ]  slot-tables: [ SlotTableModel ]
ReferencedRuleModel ::= (class, when-field, value, other-class, other-field, escape-field?)   (* no `or` part: no escape-field *)
GateRuleModel ::= (class, when-field, value, ref-field, target-field, target-value)
SummaryModel ::= (class, by-field)       RankModel ::= (class, by-field, allow: [value], require: [value])
(* RuleModel's presence also has `not-placeholder` *)
SlotTableModel ::= (class, by-field, group: [slot], lines: [ (value, spec) ])   spec in { none, only [slot], at-least n }
(* comments are not in the model: the parser drops them (section 2.2, step 4) *)
FieldModel  ::= (name, mark in { one, optional, many, one-or-more }, type-name, pattern-source?)
RuleModel   ::= (class, when-field, value, then-field, presence in { not-empty, empty })
DataModel   ::= [ BlockModel ]       BlockModel ::= (class, id, [ (field-name, value) ])
```
Order is significant (declaration order, line order). A continued value is stored joined (section 2.3). The library exposes the
model as `veral_core::model` (`parse_schema(name, text)`, `parse_data(name, text)`; `name` is the file's name, which the error
carries): **syntax only**, none of the rules of section 5 (not W1 to W5, not P1,
not D0 to D7), so a parsed schema may hold a pattern that is no regular expression, a duplicate name or a type that names
nothing. Their error is the syntax faults of section 7, with their places.

## 5 Static semantics

A schema `S` and data files `D1..Dn` (in the order given) are *well-formed* when the rules below hold. Each rule names the error
code that reports its breach (section 7). A **schema fault stops the data from being checked**: the data is only checked
against a well-formed schema.

**Types.** The type names are `text`, `identifier`, the enums of `S` and the classes of `S`. `text` holds any value. An enum
holds exactly its values, a **closed set**. A class `C` type is a *reference*: its values are the ids of the instances of `C`.

**Schema rules**
- **W1** The names of the enums and classes are distinct from each other and from `text` and `identifier`. (`syntax`)
- **W2** The fields of a class have distinct names. (`syntax`)
- **W3** Every class has a field `id`. (`missing-field`)
- **W4** The type of every field is a type name of `S`. (`unknown-class`)
- **W5** A rule's class is a class of `S` (`unknown-class`); its two fields are fields of that class (`unknown-field`); if the
  condition field has an enum type, the rule's value is a value of that enum (`unknown-value`).
- **W6 (slot table)** For `slots C by b: G`: `C` is a class (`unknown-class`); `b` is a field of `C` (`unknown-field`) whose
  type is an enum (`syntax`) and that has no mark, so it is present once (`syntax`); each slot of `G` is a field of `C` (`unknown-field`), is marked `?` (`syntax`) and is listed once
  (`syntax`); each line's value is a value of the enum (`unknown-value`), has one line only (`repeated-field`), and every value
  of the enum has a line (`missing-field`, at the table's header); a slot listed on a line is in `G` (`unknown-field`) and
  is listed once (`syntax`); and
  `at least k` has `1 <= k <= |G|` (`syntax`).
- **W7 (referenced-by rule)** For `rule C: if f = v then referenced by D.g or h not empty`: `C` and `D` are classes
  (`unknown-class`); `f`, `h` are fields of `C` and `g` is a field of `D` (`unknown-field`); the type of `g` is `C` (`unknown-field`:
  "is not a reference to `C`"); if `f` has an enum type, `v` is a value of it (`unknown-value`).
- **W8 (gate)** For `rule C: if f = v then every g has f2 = v2`: `C` is a class (`unknown-class`); `f` and `g` are fields of `C`
  (`unknown-field`); if `f` has an enum type, `v` is a value of it (`unknown-value`); the type of `g` is a class `D` (`syntax`: "is not a
  reference"); `f2` is a field of `D` (`unknown-field`) whose type is an enum (`syntax`) and `v2` is a value of it (`unknown-value`).
- **W9 (summary)** For `summary C by f`: `C` is a class (`unknown-class`); `f` is a field of `C` (`unknown-field`) whose type is an enum
  (`syntax`).
- **W10 (rank)** For `rank C by f: allow A, require R`: `C` and `f` as in W9, and `f` has no mark (`syntax`), so every instance has a
  value and none escapes `require`; every value of `A` and `R` is a value of the enum (`unknown-value`); `R` is a subset of `A`
  (`syntax`); a class has one rank declaration (`syntax`).
- **P1** A `Pattern` is a regular expression of the Rust `regex` crate (default syntax, without Unicode classes) on its own, and
  stays one when written inside `^(?: ... )$`. The checker applies it, as it applies W1 to W5; the parser does not. (reported as
  `syntax`)
- **P2 (anchoring)** An id matches its class's pattern only if **the whole id** matches: the pattern is anchored at both ends.
  A class whose `id` field has no pattern accepts the ids of one or more of `[A-Za-z0-9_-]`.

**Data rules.** An *instance* of `C` is a block whose header names the class `C`. `Ids(C)` is the set of ids of the instances of
`C` in **all** the data files given, whether or not an id is valid.
- **D0** A block the parser stopped inside is *unfinished*: rules D5 (absent fields) and D7 are not applied to it. Every other
  rule is applied to each field line the parser read. A block is also unfinished when the lexer stopped inside it, that is,
  at a line that does not start in column 1 with a character that is not whitespace (section 2.2); when the lexer stopped at
  such a line, the block before it is finished. A block with a line of 8 spaces right after its header is unfinished.
- **D1** The class of a block is a class of `S`. (`unknown-class`) The field lines of a block of an unknown class are not checked.
- **D2** The id of an instance of `C` matches the pattern of `C` (P2). (`bad-id`)
- **D3** No two instances of `C`, in all the files, have the same id. The second and later are reported. (`bad-id`) An id that
  is not valid (D2) is reported by D2 only: two blocks with the same invalid id are two D2 faults and no D3 fault. There is one
  root error, not a chain: the duplicate shows once the id is fixed.
- **D4** The name of a field line is a field of the class; `id` is not a field line. (`unknown-field`)
- **D5 (cardinality)** Let `n` be the number of lines of field `f` in a finished block. With no mark `n = 1`; with `?` `n <= 1`;
  with `*` any `n`; with `+` `n >= 1`. Breach by `n = 0` is `missing-field`; breach by `n > 1` is `repeated-field`, reported on each
  line after the first.
- **D6 (types)** The value of a line of field `f`: for type `text`, any; for an enum, a value of the enum (`unknown-value`); for a
  class `C`, a member of `Ids(C)` (`unknown-term`). A reference is by id, to an instance in any file given.
- **D7** Every rule of the class holds (section 6). (`rule-failed`)

**Listing.** Every breach is listed (no limit), each file's in order of line then column, the files in the order given. The
parser's one syntax error of a file, and the lexer's if it stopped (section 2.2), are listed in the same order. A schema's
breaches are listed alone.

## 6 Rule semantics as logic

Three kinds of rule are read here: the two plain forms (this paragraph and the next two), the slot table (6.1) and the
referenced-by rule (6.2), and each has its propositional lowering. `rule C: if f = v then g not empty` and `rule C: if f = v then g empty`, for a class `C`, fields `f` and `g` of `C`, and a value
`v`. Let `I(C)` be the *finished* instances of `C`. For an instance `x`, let `vals_f(x)` be the set of values of the lines of `f`
in `x`, and `n_g(x)` the number of lines of `g` in `x`.

First-order, `not empty`: `forall x in I(C): ( v in vals_f(x) ) -> ( n_g(x) >= 1 )`.
First-order, `empty`: `forall x in I(C): ( v in vals_f(x) ) -> ( n_g(x) = 0 )`.

Propositional, per instance `x`: with the booleans `a(x) := (v in vals_f(x))`, `b(x) := (n_g(x) >= 1)` and `c(x) := (n_g(x) = 0)`,
which is `not b(x)`, the `not empty` rule is the clause `(not a(x)) or b(x)`, and the `empty` rule is the clause
`(not a(x)) or (n_g(x) = 0)`, that is `(not a(x)) or (not b(x))`. A rule lowers **one to one** to one clause per instance of its
class, over two atoms read from the model (`a(x)` is "some line of `f` in `x` has the value `v`", `b(x)` is "some line of `g` is
in `x`"); a field with `*` or `+` has the "some line" reading, never "every line". The cardinality rule D5 lowers the same way
(`n_f(x) = 1`, `<= 1`, `>= 1`). That is the shape a later SAT or SMT step takes; v0 evaluates the clauses directly and builds no
solver step.

### 6.1 The slot table as cardinality constraints

For `slots C by b: G` with the line `v  L`, let `a_v(x) := (v in vals_b(x))` (exactly one value holds, `b` being a required enum
with one line), `n_s(x)` the number of lines of slot `s` in `x`, and `p_s(x) := (n_s(x) >= 1)`. For each instance `x` in `I(C)`:

- A line listing slots `L` (a subset of `G`), `none` being `L = {}`: first-order
  `a_v(x) -> ( AND over s in L of n_s(x) >= 1 ) AND ( AND over s in G \ L of n_s(x) = 0 )`. Propositional: the clauses
  `(not a_v(x)) or p_s(x)` for each `s` in `L`, and `(not a_v(x)) or (not p_s(x))` for each `s` in `G \ L`: one clause for each
  slot of the group. A slot with a mark `?` has `n_s(x) <= 1` by D5, so `p_s` is its whole story.
- `at least k`: first-order `a_v(x) -> ( SUM over s in G of [n_s(x) >= 1] ) >= k`, no slot forbidden. Propositional: the
  clause `(not a_v(x)) or AtLeast_k(p_s(x) for s in G)`, where `AtLeast_k` is a cardinality constraint. It lowers to a standard
  encoding (the sequential counter of Sinz, 2005, or a totalizer), which adds auxiliary variables; for `k = 1` it is the one clause
  `(not a_v(x)) or OR over s of p_s(x)`. v0.2 counts directly and builds no encoding.

The static rule W6 makes the table total: the enum `b` has exactly one line for each of its values, so no instance is left
without a constraint, and a value is never constrained twice.

### 6.2 The referenced-by rule

For `rule C: if f = v then referenced by D.g or h not empty`, let `vals_g(y)` be the ids on the lines of `g` of an instance `y`
of `D`, `n_h(x)` the number of lines of `h` in `x`, and `ids(x)` the id of `x`. For every `x` in `I(C)`, over every instance `y`
of `D` that was read (an unfinished one too, since its lines can only add evidence):

- First-order: `( v in vals_f(x) ) -> ( ( exists y in I(D): ids(x) in vals_g(y) ) or n_h(x) >= 1 )`.
- Propositional, one clause for each instance `x` of `C`: `(not a(x)) or (OR over y in I(D) of r(y, x)) or b(x)`, with
  `a(x) := (v in vals_f(x))`, `r(y, x) := (ids(x) in vals_g(y))` and `b(x) := (n_h(x) >= 1)`. The `r` atoms are read from the data
  files and are constants, so the clause is as wide as `|I(D)| + 2` at most. For the shipped schema, this is
  `(not approved(x)) or (OR over scenarios s with x in verifies(s)) or (n_waiver(x) >= 1)`.

The `or` part of the referenced-by rule is optional (v0.3). Without it the clause has no `b(x)`: `(not a(x)) or (OR over y of r(y, x))`.

### 6.3 The gate and the placeholder lint

**Gate.** For `rule C: if f = v then every g has f2 = v2`, let `vals_g(x)` be the ids on the lines of `g` of `x`, and `f2(y)` the value
of the line of `f2` of an instance `y` of `D`. For each `x` in `I(C)`: first-order `( v in vals_f(x) ) -> forall y in vals_g(x): f2(y) = v2`.
Propositional, **one clause for each pair `(x, y)`** with `y` in `vals_g(x)`: `(not a(x)) or (not serves(x, y)) or adopted(y)`, where
`serves(x, y)` is `y in vals_g(x)` (a constant read from the data) and `adopted(y)` is `f2(y) = v2`. A `y` that is no instance has no
clause: it is the unknown-term fault (D6). A `y` with no line of `f2` fails the clause. The error marks the `f` line and the `g` line:
"Requirement R-2 is approved, so every outcome it serves must be adopted; O-3 is proposed."

**Placeholder lint.** `rule C: if f = v then g not placeholder` holds for `x` when no line of `g` contains the literal `TODO(`.
The marker is the literal `TODO(` for now; a configurable marker is a later option. An absent optional `g` passes. The clause is
`(not a(x)) or (not ph(x))`, with `ph(x)` "some line of `g` contains the marker". The error: "Outcome O-1 is adopted, so its `why`
must be in someone's own words; it still holds a placeholder."

### 6.4 Rank as a total preorder

A block `rank C` (class `rank`, id the class name) holds lines `<tier> <id> <id> ...`. Read it as a relation `x <= y` on the
ranked instances: `tier(x) <= tier(y)`. This is a **total preorder**: every pair of ranked outcomes is comparable, the relation is
reflexive and transitive, and outcomes in one tier are *equal*, so the tiers are the equivalence classes, ordered by tier number.
It is a strict order (a ranked list) exactly when every tier holds one id. Tier numbers are unique, positive whole numbers written
in increasing order; **gaps are allowed** (1, 3, 7), so a tier can be inserted. Checks (all `rule-failed` unless noted): at most one
`rank C` block in all the files; `C` has a rank declaration (`unknown-class`); each id is an instance of `C` (`unknown-term`); an id
is in one tier once (`repeated-field`); the instance's value of `f` is in `allow`; every instance whose value is in `require` is in
a tier. Not-a-number tiers are `syntax`; a repeated tier number is `repeated-field`.

**Derived priority** (`veral show`, never stored): of a requirement that `serves` ranked outcomes, the lowest tier among the
adopted ones; if none is adopted but a ranked one is, that lowest tier marked `provisional`; otherwise `unranked`. An instance counts
as *adopted* here when its value is one of the declaration's `require` values; with no `require`, no instance counts, and a
requirement is `provisional` or `unranked`. An instance whose value is in `allow` and not in `require` may be left out of every tier
(it is then unranked, never a fault); a value in neither list may not be ranked.

## 7 Error catalogue

The code is the name used by the messages and the tests. The command prints `error: <code>`, then `  <file>:<line>:<col>`, a
sentence, the quoted line with `^` marks under the span, then the notes, then (once, after all faults) `N problem(s) in M
file(s).` Messages are calm, blame no one, use no first person. A note `Did you mean `x`?` is added only when exactly one
candidate is within edit distance 2 of the word. Exit codes: 0 all rules hold; 1 a breach; 2 the command cannot run (bad
arguments, an unreadable file, no item in the data files).

| Code | Rule | Place (the marked span) | Sentence and notes |
|---|---|---|---|
| `unknown-field` | D4, W5 | the field name (a rule's word) | `The class C has no field called `f`.`; note `Fields of C: ...`; did-you-mean. A line named `id`: `An id is written on the first line of a block, not as a field.` |
| `unknown-term` | D6 | the value (every line of a continued value, each with its own marks) | `No C is called `v`.`; note `Defined C ids: a, b` or `No C is defined in the files given.`; did-you-mean |
| `bad-id` | D2, P2, D3 | the id | `` `x` is not a valid id for a C. ``; `Expected: an id that matches /p/ (schema line N)` or `Expected: an id of letters, digits, `-` and `_`.`; `Ids look like `a` or `b`.` (up to two valid ids in use). D3: `` `x` is already the id of a C (line N of F). `` and `Expected: each id is used once in its class.` |
| `rule-failed` | D7 | the first line of `f` with the value (whole line); for the `empty` form also the first line of `g`, as a second quoted and marked line (O13) | `not empty`: `C id breaks a rule: its f is v but it has no g.`; `empty`: ``C id breaks a rule: its f is v, so it must have no `g` line.``. Then `The rule (schema line N):`, the rule text; `Add a `g` line, or set `f` to ...` (`empty`: `Remove the `g` line, or set `f` to ...`). **Slot table** (v0.2): the `by` line of the instance (and the offending slot line, as a second quoted line) with `C id has b v, which uses `s` only, so it must have no `t` line.` (`uses no slot` for `none`), `..., which needs a `s` line.`, or `..., which needs at least k of `a`, `b`, `c`; it has n.`; notes `The slot line (schema line N):` and the line. **Referenced-by rule**: `C id is v, so some D must refer to it in `g`, or it needs a `h` line.` |
| `unknown-value` | D6, W5 | the value (every line of a continued value, each with its own marks) | `` `x` is not a value of E. ``; `Expected one of: ...`; did-you-mean |
| `missing-field` | D5, W3 | the header line (the class name in a schema) | `C id has no `f` line.`; `The schema needs one|at least one `f` line (schema line N).`. W3: `The class C has no `id` field.` |
| `repeated-field` | D5 | the name of the repeated line | `` `f` is given more than once, but it takes one value. ``; `Expected: one line. Mark the field `*` or `+` in the schema to allow several.` |
| `unknown-class` | D1, W4, W5 | the class word (header, rule) or the type word (field) | `No class is called `x`.` + `Classes: ...`; for a type: `No type, enum or class is called `x`.` + `Types: ...`; did-you-mean |
| `syntax` | L1, L2, the productions, P1, W1, W2 | the offending token, or the place after the line | one sentence, then `Expected: ...` |

Messages of v0.3: the gate and the placeholder lint are `rule-failed` (sentences in
6.3 and in `README`); the rank faults are in 6.4; the pass message adds `Class by field: 1 a, 2 b` for each `summary`.

The `syntax` rules, by production (the sentence is the parser's; each has an `Expected:` note):
- **L1** Tab: `A tab is not allowed; indent with spaces.`; any other whitespace character: `The character U+00A0 is not allowed; only the space separates.` (the code point of the character) **L2** Indent: `The indent is N spaces; a line starts with 0, 4 or 8 spaces.`
- **Schema**: an unknown keyword (with did-you-mean), `A field line belongs under a class line.`, `A line of 8 spaces continues a value, and a schema has no values to continue.`
- **EnumDecl / EnumValue**: `An enum line needs a name, a colon and its values.`, `` `n` is not a name for an enum. ``, `A value of the enum is missing here.`, `` `v` is not a value an enum can hold. ``
- **ClassDecl**: `A class line is `class` and a name.` **IdField / OtherField / Unhashed**: `` `unhashed` is written once at most. ``, `` Nothing may follow `unhashed`. ``, `` The field `id` is always in the hash and takes no `unhashed`. ``, `` `w` is not a field name. ``, `The field `x` needs a type.`, `The field `id` has the type `identifier`.`, `The field `id` is exactly one and takes no mark.`, `The type `identifier` is only for the field `id`.`
- **Pattern** and the end of a field line: `Only the type `identifier` takes a pattern.`, `Nothing may follow the type of a field.`, `A field has one mark at most.` (at the second mark), `A pattern is written between slashes.` The checker's rule **P1**: `This is not a pattern the language can read.`
- **RuleDecl**: `A rule needs a class name and a colon.`, `` `c` is not a class name. ``, `The rule ends too soon.`, `` `w` is not what a rule has here. ``, `Nothing may follow `not empty`.` (or `Nothing may follow `empty`.` after the `empty` form)
- **Block / Header**: `A block starts with a class name and an id.`, `A field line needs a block header above it.`, and for a second word on the header line (the span is that word): `` `x` is a second word on a header line; an id is one word. ``
- **FieldLine / Continuation**: `The field `x` has no value.`, `This line continues a field, but no field line is above it.`
- **W1** `` `x` is the name of a built-in type. ``, `` `x` is already the name of an enum or class (line N). ``  **W2** `The class C has the field `f` twice.`

## 8 Choices

What v0's code does, that this spec lists as a choice. O1 to O19 and J1, J2 are decided; O30 to O33 (the adopted-outcome lint)
are decided; O20 to O29 (`veral emit` and the hash scheme `h2`) are open.

- **O1** `id` must be `id  identifier` with no mark; `identifier` is only for `id`.
- **O2** A `Pattern` only after `identifier`.
- **O3** A class with no `id` field is a fault (W3).
- **O4** Duplicate enum, class and field names, and the names `text` and `identifier`, are faults (W1, W2).
- **O5** Enum values are `ValueChar+` only (letters, digits, `_`, `-`).
- **O6** A faulty schema is reported alone and no data is checked (section 5).
- **O7** A continuation line starts with exactly 8 spaces, so it cannot line up under the value (fixed depths 0/4/8, as J1).
- **J1** Fixed depths. The layout is three literal line kinds (0, 4 and 8 spaces); there is no INDENT or
  DEDENT token and no level stack. Any other count of leading spaces is a `syntax` error (L2).
- **J2** A `Pattern` is the rest of its line, and it starts and ends with `/`.
- **O8** A rule's field names are `Name`s and its value is one `Word`.
- **O9** Names are ASCII only; values and ids may be any text, patterns may match any characters.
- **O10** One whitespace rule: only U+0020 separates; any other whitespace character is a `syntax`
  error reported the way a tab is (L1).
- **O11** A line of only a tab is a `syntax` error, not a blank line (and so is a line of only any
  other whitespace character, by O10).
- **O12** A byte order mark at the very start of a file is skipped silently.
- **O13** An error about a continued value marks its whole span: every line of the value, each quoted
  with its own `^` marks. The place line is the first line of the value.
- **O14** An id is one word; a second word on a header line is a `syntax` error naming that word.
- **O15** Matching is case sensitive everywhere (keywords, names, values, ids).
- **O16** An `Id` that is invalid is still in `Ids(C)`, so a reference to it is not `unknown-term`.
- **O17** The pattern language is the Rust `regex` crate's, without Unicode classes (`\d`, `\w`, `(?i)` do not work).
- **O18** The list line of `unknown-term` reads `Defined C ids:` (no plural).
- **O19** Faults go to standard error, the pass message (three lines, `structure ok:`,
  `checked:`, `not checked:`) to standard output. `checked:` lists the checks the schema declares, not each one that fired.
- **P1 to P4, P7, P8, P10** Whole-line comments (2.2), the
  three-line pass message, the slot table (closes L-1), the referenced-by rule (the form is general: any class `D`, any field `g`
  of `D` that refers to the rule's class), `veral show` (11), and the requirement fields `title`, `owner`, `approved_by` and
  `approved_at`. `priority` and `rationale` are held out.
- **O20** Open. `veral emit` needs `--out <path>`; there is no default path, so no hidden
  `spec.json` can sit next to the files. Before it refuses anything, even a bad argument, emit removes the older file at `--out`
  (if one is there), so that every refusal and every fault, exit 1 or exit 2, leaves no older file that could be read as current.
  It removes or replaces only a veral-spec file: JSON whose `format` starts `veral-spec/`. When `--out` names an input, a directory
  or any other file (a link is followed), emit refuses with exit 2 and leaves it as it is. The new file is written to a temporary
  file in the same folder and renamed, so a reader never sees a part of it.
- **O21** Open. `--spec <name>` is required when the schema has a class `Requirement`
  and optional otherwise. Without it `spec` is `null` and the qualified ids use `_` (`_:Box:B-1`). A name is one word: not empty, no
  white space, no control character, no `:` (the colon separates the parts of a qualified id), and not `_`, which stands for no
  spec in a qualified id (exit 2). There is no config file yet: the
  config's `Spec` id, and the check that `--spec` equals it, come in slice 2.
- **O22** Open. A data file outside the working folder is refused (exit 2, nothing
  written), because `map.sources[].file` is relative to the working folder and holds no `..` and no absolute path. The schema file
  may be anywhere: its path is not in the output. A path is made relative after symbolic links are resolved, so a link inside the
  folder that points outside it is refused. The paths are written with `/`. `map.sources` lists the data files in the order given,
  not the schema.
- **O23** Open. `schema_hash` is `h2` over the schema's lines without whole-line
  comments and blank lines (trailing spaces dropped, each line ending in a newline). So a comment in the schema moves nothing, but
  a reordering or a re-spacing of the schema's own declarations does.
- **O24** Open. The hash of a rank item counts the pairs `[tier, id]` in tier order, with
  the ids of each tier sorted (`h2`). Moving an outcome to another tier moves the hash and the digest.
  The order of ids on one tier line moves nothing. A line that holds several ids gives one pair for each id.
- **O25** Open. `links` lists the reference fields of the items; the rank block's pairs
  are not links. `derived` is `{}` for every class but `Requirement`, and for a requirement it holds `sentence` and `words` only
  when the schema has the shape `veral show` reads, `priority` only when the schema ranks the class that `serves` names (omitted
  otherwise), and `verified_by` (the ids of the scenarios in numeric-aware order) only when the schema has `Scenario.verifies`.
- **O26** Open. `veral lint`: only approved requirements unless `--all`. The findings
  point at the line of the block's header. A lint that has no requirement to look at exits 1 and says so (a lint of nothing is not a
  pass). When the schema's `Requirement` has no `source` field, the `source` finding is not made (the line cannot be written). The
  banned list is `should`, `may`, `etc.`, `properly`, `as needed`; matching ignores case and the width of spaces, and needs whole words.
- **O27** Open. `veral check --format json` writes the object to standard output on a pass
  and on faults (standard error is empty), pretty-printed with two spaces and one final newline. A fault's `message` is its plain
  sentence, then its notes, one to a line; the quoted line and the carets are in the text form only. A command that cannot run (exit
  2) still writes its message to standard error as text.
- **O28** Open. Spacing inside a value counts in the item hash: `a  b` and `a b` hash
  differently, because the hash reads the value text as written.
- **O29** Open. The mark is the word
  `unhashed` after a field's type (`title?  text unhashed`). The word names its effect and nothing else, and it cannot be taken for a
  field called `note`. A marked field is left out of the item hash only: it is checked, shown, linted and emitted like any other
  and stays in `fields`. The default set of marked fields, in `examples/schema.veral` on `Requirement`, is `title`, `owner`,
  `status`, `approved_by` and `approved_at`: a change to one of them moves no item hash and not the digest. Marking or unmarking a
  field changes the schema text, so it moves `schema_hash` and so the digest. Other choices made with `h2`: references and rank
  ids are sorted by their bytes (so `p-10` comes before `p-2`; the numeric-aware order of `items` is not used); the schema's
  declared field order is the hash order, so swapping two field declarations moves hashes, on purpose; an id of a rank line
  written between two spaces gives no empty id.
- **O30** An adopted outcome that nothing serves is a lint finding. The outcome finding runs on every `veral lint`, with or without `--all` (the flag still means only "lint drafts
  too" for requirements). It looks at outcomes with `standing` `adopted`, and "served" means named in `serves` by a requirement of
  any status (the removed rule counted every requirement). It runs only when the schema has `Outcome.standing` and
  `Requirement.serves`; otherwise lint is as before.
- **O31** The count line is unchanged (`<N> findings in <M> requirements.`) when
  the schema has no outcome shape; when it has, it reads `<N> findings in <M> requirements and <K> adopted outcomes.`, with `N`
  counting both kinds and `K` the adopted outcomes looked at.
- **O32** "No requirement to look at" (exit 1, message unchanged) now means no
  requirement to lint and no adopted outcome. With only outcomes to look at, lint prints its lines and the count and exits 1 for a
  finding, 0 for none.
- **O33** The finding reads `the outcome is adopted, but no requirement serves it.
  Add a `serves` line for it to a requirement, or change its standing.`, one line for each outcome. The outcome findings follow all
  the requirement findings (files in the order given). `veral check` no longer says anything about an unserved outcome.

## 9 Conformance (what the tests pin)

Each production of sections 2.3, 3.1 and 3.2 has at least one valid and one invalid fixture named after it
(`veral-core/tests/fixtures/grammar/<Production>.valid.veral`, `<Production>.invalid.veral`), run by `veral-core/tests/grammar.rs`. A
production without both fixtures fails a test, **except** the seven that cannot be invalid on their own, which have a valid
fixture only: `Schema` and `Data` (a sequence: it fails only when one of its parts fails), `Comment` (a `#` and anything), and `Text`, `ClassName`,
`FieldName` and `ContinuationLine` (a non-empty run of characters: it can only fail by being empty, and that is the failure of
the production around it: `Header`, `FieldLine`). The 31 productions (the table `PRODUCTIONS` in `veral-core/tests/grammar.rs`) have 31 valid fixtures, and 24
of them have invalid ones. A production may have several invalid fixtures, named `<Production>.invalid.veral` and
`<Production>.invalid-<what>.veral`: `Indent` has depths 2, 6 and 12; `Continuation` has 8 spaces under a header and 8
spaces at the start of a file; `Id.invalid` is a header with a second word; `Pattern` has no closing slash, text after the
closing slash, and `//`; `Mark.invalid` is two marks; `Unhashed.invalid` is the word twice. `grammar/` fixtures
are parsed by the parser only (the schema productions as schema files, the data productions as data files); none of the rules
of section 5 is applied to them (so a pattern that is no regular expression, rule P1, is a case of `check.rs`, not a fixture
of `Pattern`). Each parser function quotes its production in its doc comment, and a test compares the quote with the
production of this file. A generator walks sections 3.1 and 3.2 from a seed, a printer prints the model of
section 4, and the test parse, print, parse must give the same model for a fixed list of seeds. The messages of section 7 are
pinned by `veral-core/tests/check.rs`. The requirements schema of section 10 is pinned by `veral-core/tests/ears.rs`.

## 10 The requirements schema and its known limits

`veral-core/tests/fixtures/schema.veral` is the example the crate ships and tests against: a glossary (`Term`), requirements written in
the six EARS patterns (`Requirement`) and their scenarios (`Scenario`). The words are placeholders; the structure is the point.

A `Requirement` has an `id` (`/R-[0-9]+/`), a `pattern` (ubiquitous, event, state, unwanted, optional or complex), a `system` (a
`Term`), an `obligation` (shall, should or may), four optional slots `when`, `while`, `if` and `where`, a `response`, a `status`
(draft, approved or retired), the `Term`s it `uses` (one or more), an optional `waiver` and an optional `source`, and the optional
`title`, `owner`, `approved_by` and `approved_at` (text, no rule reads them: P8, v0.2). The readable sentence is never stored;
`veral show` (section 11) prints it from the slots. A `Scenario` has an `id` (`/S-[0-9]+/`), one or more `verifies` lines (each a
`Requirement`), `given` lines, a `when` and one or more `then` lines. The link runs one way, from the `Scenario` to the
`Requirement` it `verifies`; a requirement's scenarios are found by reading the scenarios that name it. There is no `coverage` field (v0.2):
a `waiver` line is what says a requirement is waived. A scenario with no `verifies` line is `missing-field` (the `+` mark), which is
the orphan check.

Its structure is two declarations (v0.2; the 23 rules of v0.1 are gone):
- **The slot table** (6 lines, section 6.1) `slots Requirement by pattern: when | while | if | where`: ubiquitous uses none,
  event `when`, state `while`, unwanted `if`, optional `where`, and complex has at least 2 of the four. A pattern needs its slots,
  forbids the others, and a complex requirement with fewer than two slots is a fault. A forgotten pattern is a schema error (W6).
- **The referenced-by rule** (section 6.2) `rule Requirement: if status = approved then referenced by Scenario.verifies or waiver
  not empty`: an approved requirement is verified by a scenario, or has a `waiver` line.

**Known limits.** None is built; each is a later step.
- **L-1** Closed in v0.2: "a complex requirement has at least two slots" is the `at least 2` line of the slot table (6.1).
- **L-2** The text of a slot, a `response` or a `Scenario` line is not checked against the glossary: a word in it that is not a
  `Term` is not found. Only `system` and `uses` are references.
- **L-3** A `Scenario` is linked to the requirements it `verifies`, but nothing checks that it fits them, and nothing binds it to
  a test: a scenario is a record, and no check reads a test or a test result.
- **L-4** There is no formal meaning per pattern: the six patterns are a closed set of names and the slots they need, not a
  logic of "when ... the system shall ...".
- **L-5** A rule is not checked against the other rules. A rule whose `then` field is its own condition field (`if x = a then x
  empty`) can only forbid the value `a`; two rules `if p = a then g empty` and `if p = a then g not empty` make the value `a`
  impossible; nothing says so. The shipped schema has neither (its needs and forbids are disjoint for each pattern).

**The outcome layer (v0.3)** `examples/schema.veral` adds `Outcome` (with `standing`, `written_by`, `adopted_by`,
`why`, `evidence`), `Person`, `Requirement.serves+`, the four ownership rules, the gate, the placeholder
lint (an adopted outcome that no requirement serves is not a rule: it is a `veral lint` finding, section 13), `summary Outcome by standing` (one line on every pass) and `rank Outcome by standing`. Limits it adds:
- **L-6** Authorship cannot be proven: nothing shows who typed `adopted_by` or `written_by human`. The Person list is its own file, which only
  its owner edits; agents may add `serves` links, and the gate plus human approval is the check.
- **L-7** Later steps of the intent layer, not built: measures (Option B), refinement and obstacles (Option C).

A rule `then not empty` with no field name before `not empty` is read as the field `not` that must be empty (section 3.1); when
the class has no field `not`, the unknown-field fault adds the note "Did you leave out the field name before `not empty`?".
Two slot tables for one class are both applied; nothing says that they agree (L-5).

## 11 The `show` command (a tool, not grammar)

`veral show <schema> <data>...` runs the same checks as `check` and, when they pass, prints each `Requirement` as one EARS
sentence, in file order (the files in the order given, the blocks in the order they are written). It adds no syntax: it reads the
requirements schema by field name: the class `Requirement` with `system`, `obligation`, `response`, `status` and the slots
`when`, `while`, `if`, `where` (those that exist), the class `Scenario` with `verifies`, and the class of `system` with a `word`
field. `system`, `obligation`, `response`, `status` and `word` have no mark. When the schema lacks any of them it exits 2 and says
what it needs; when the data has no `Requirement` it exits 1 and says so ("a show of nothing is not a pass").

```
R-2 (approved, verified by S-1 S-2): When <when>, the <system word> shall <response>
```
The parenthesis holds the `status` and, when some scenario `verifies` the requirement, `verified by` and the ids of those
scenarios in file order. The sentence puts the clauses in EARS order: `Where`, `While`, `When`, then `If`, which is followed by
`then`; a complex requirement has them in that order. The first word is capitalised; the texts of the slots and of the
`response` are used exactly as written, as is the obligation word. The system is shown by its Term's `word`. The exit codes are
those of `check`: on a fault `show` prints the faults to standard error, nothing to standard output, and exits 1.

## 12 The `emit` command and the compiled form (a tool, not grammar)

`veral emit <schema> <data>... --out <path> [--spec <name>]` runs every check first. On a fault it prints the faults as `check`
does, exits 1, writes nothing and removes an older veral-spec file at `--out`; any other file there is refused and kept (O20). When the checks pass it writes one JSON object, the format
`veral-spec/1`, to `--out` and prints `wrote <path>: <N> items`. It is a build artifact: the `.veral` files stay the only truth, and
the file is not meant to be committed. Exit codes: 0 written; 1 a fault; 2 the command cannot run (bad arguments, an unreadable
file, an input outside the working folder (O22), a missing or bad `--spec` (O21), `--out` naming an input (O20)).

### 12.1 The object

Keys are sorted. The text is pretty-printed with two spaces and ends with one newline, so two runs on the same input give the same
bytes. The top-level fields:

| Field | Holds |
|---|---|
| `format` | `veral-spec/1`. A reader refuses an unknown major version; within a major, fields are only added. A reader gates only on `format` (its major) and `hash_scheme`. `produced_by` is information only. |
| `hash_scheme` | `h2` (12.2). |
| `produced_by` | `{tool: "veral", version: <the crate version>}`. |
| `spec` | The `--spec` name, or `null` (O21). |
| `schema_hash`, `digest` | Hashes (12.2). |
| `items` | One object for each block, then the rank blocks: `class`, `id`, `qid` (`<spec>:<class>:<id>`, `_` for no spec), `hash`, `fields` and `derived`. |
| `links` | One `{type, from, to}` for each reference value: `type` is the field name, `from` and `to` are `[class, id]`. In item order, then in the order written. |
| `checked`, `not_checked` | The strings of the pass message, one list entry for each part. |
| `map` | `sources`: `[{file, hash}]`, the data files in the order given (`file` relative to the working folder, `hash` the `h2` of the file's bytes); `at`: `[{item, source, line, fields}]`, with the line of the header and of each field line, in the order of `fields`. |

`items` are in the schema's class order, each class by id in numeric-aware order (`R-2` before `R-10`; digit runs compare as
numbers), the rank blocks last. `fields` are `[name, value]` pairs in the order written; a continued value is joined as the model
joins it (one space). `derived` holds only what the tool computes (O25): `sentence` and `words` (the code of `show`), `priority`
(`{"state": "ranked" | "provisional" | "unranked", "tier": <number or null>}`, from the code of `show`: `ranked` is the best tier of
the adopted outcomes served, `provisional` the best tier of any ranked one, `unranked` none) and `verified_by`. A rank block is an
item of the class `rank` whose id is the ranked class; its fields are one `[tier, id]` pair for each id, in the order written.

It never holds a timestamp, an absolute path, a host or user name, a commit id, a test result, a comment, or anything a model wrote.

### 12.2 The hashes (`h2`)

`h2:` followed by the lowercase hexadecimal SHA-256 of these bytes:

- **Item hash:** the class, a 0x00 byte, the id, a 0x00 byte; then each field not marked `unhashed` (3.1, O29) as `name`, a tab,
  `value`, a newline. The fields are in the order the class declares them (a swap of two field declarations in the schema moves the
  hashes, on purpose). Repeated values of one field: a **reference** field's values are sorted by their bytes (a set); a **text**
  field's values keep the order written (a sequence, as `then` lines are). Continued values are joined. `derived`, `qid` and
  `map` are outside it. A rank item's pairs are `tier`, a tab, `id`, a newline, the tiers in tier order and the ids of each tier
  sorted by their bytes (O24). A marked field stays in `fields`. The rank items come after all the class items, and several of them
  are in numeric-aware order of their ids (as the items of a class are). A tier name is hashed as it is written: `1` and `01` are the
  same tier to the checker and two different strings to the hash. A repeated field of an enum type is not a reference field, so its
  values keep the order written, as a text field's do.
- **`schema_hash`:** the schema's lines without whole-line comments and blank lines, trailing spaces dropped, each ending in a
  newline (O23). A `#` at depth 8 is text, as in the lexer. The lines are the lexer's, so a byte order mark or a CRLF line ending
  in the schema file does not move the hash.
- **`digest`:** the `schema_hash` and a newline; then, for each item in output order, the class, a 0x00 byte, the id, a 0x00 byte,
  the item hash and a newline.
- **Pin:** the first 12 hex digits of an item hash. A reference to an item can carry its pin, so that a change of the item shows. Nothing
  prints it yet.

What moves what. Adding comments or blank lines, reordering blocks, re-wrapping a continued value, and moving a block to another
file move only `map` (the lines, the sources and their hashes): no item hash and not the digest. Reordering the field lines inside a
block moves the order of that item's `fields`, its lines in `map` and the bytes of its file, and no hash (the hash reads the fields in
schema order). Swapping two lines of a reference field (`uses`) moves no hash; swapping two lines of a text field (`then`) moves
that item's hash. Changing a field marked `unhashed` moves no hash and not the digest. Changing one value of any other field moves
that item's hash and the digest, nothing else. Moving an outcome to another tier moves the
rank item's hash and the digest.

## 13 The `lint` command (a tool, not grammar)

`veral lint <schema> <data>... [--all]` runs `check` first and, on a fault, behaves as `check` does (exit 1, the faults on standard
error). It reads the schema as `show` does (11) and exits 2 with what it needs when the schema lacks that shape. For each
`Requirement` with `status` `approved` (every requirement with `--all`) it reports a finding when:

- the derived sentence has more than 25 words;
- the sentence has a banned word or phrase as whole words, ignoring case: `should`, `may`, `etc.`, `properly`, `as needed`;
- the `obligation` is not `shall`;
- there is no `source` line (O26). This is a lint, not a schema rule: a rule would fail the shipped example, which has approved
  requirements without a `source` line.

When the schema has a class `Outcome` with a field `standing` and `Requirement` has a field `serves`, lint also looks at every
`Outcome` with `standing` `adopted` (O30) and reports one that no `Requirement` of any status names in a `serves` line:
`<file>:<line>: <id>: the outcome is adopted, but no requirement serves it. Add a `serves` line for it to a requirement, or change
its standing.` The line is the outcome's header line (O33). This was the check rule `rule Outcome: if standing = adopted then
referenced by Requirement.serves`, no longer in `examples/schema.veral`.

Output, on standard output: one line for each finding (the requirements' findings, then the outcomes', O33), `<file>:<line>:
<id>: <what is wrong, and what to change>`, then `<N> findings in <M> requirements.`, or, when the schema has the outcome shape (`Outcome.standing` and
`Requirement.serves`), `<N> findings in <M> requirements and <K> adopted outcomes.` (O31), also when `K` is 0. Exit 0 for no findings, 1 for findings (or nothing to look at:
no requirement and no adopted outcome, O26, O32), 2 as `check` uses it.
Active voice, present tense and one thing in each sentence stay a human review; the usage text says so.

## 14 `check --format json`

`veral check <schema> <data>... --format json` (`--format text` is the default and is unchanged) writes one object to standard
output and nothing to standard error: `{"format": "veral-check/1", "ok": <bool>, "faults": [{code, file, line, column, message}]}`.
`ok` is true with no faults. The exit codes are those of `check`. `code` is the kind name of the fault, listed in section 7: one of
`unknown-field`, `unknown-term`, `bad-id`, `rule-failed`, `unknown-value`, `missing-field`, `repeated-field`, `unknown-class`, `syntax`
(pinned by `veral-core/tests/toolchain.rs`). `file` is the name as given on the command line; `line` and `column` count from 1; `message` is
the plain sentence and then the notes, one to a line (O27).
