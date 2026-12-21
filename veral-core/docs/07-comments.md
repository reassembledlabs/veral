# 7. Comments

A line that starts with `#` is a comment. `veral` ignores it. Comments are for the people who read the file.

A comment may be at the start of a line, or indented four spaces among the fields of a block:

```veral examples/password-reset.veral
# ---- the glossary ----
```

```veral examples/password-reset.veral
    meaning    A link, sent by email, that lets one person choose a new password once.
    # broader: the more general term; a reset link is a kind of link
    broader    link
```

The rules are short:

- A comment is a whole line. The `#` is the first character after the spaces, and the spaces number **0 or 4**.
- A `#` anywhere else is text. In `note  a # b` the value is `a # b`.
- A line of **8 spaces** that starts with `#` is not a comment: it is a continuation line, so it is text of the value above.
- A comment in the middle of a block does not end the block, and a comment between a field line and its continuation lines does
  not split the value.
- A `#` line indented any other way (2 or 6 spaces) is an indent error ([chapter 9](09-errors.md#syntax)).
- Schemas take comments the same way. The schema of chapter 6 has one above its rule.

The line numbers in error messages count the comment lines, so a message always points at the right place in the file.

A comment is not kept anywhere: it is not part of what the program reads, and `veral show` does not print it. If something is
important enough to be checked, make it a field or a rule instead. A comment holds the rest, such as who a block is for or why a
line is the way it is.
