# 10. What a pass promises, and what it does not

A pass is a small promise. Read it as such.

```output examples/password-reset.check.txt
structure ok: 17 items in 3 files (4 Term, 7 Requirement, 3 Scenario, 1 Person, 2 Outcome)
```

**`structure ok`** means every check the schema declares held on these files, and it says how much was read: 17 items, so that a
nearly empty set cannot pass for a full one. (A check of nothing is exit 2.) Concretely, every line reads, every field and
value is one the schema has, counts and ids are right, every reference names something that exists, and each rule holds.

```output examples/password-reset.check.txt
checked:      well-formed; references resolve; ids match their patterns; 6 if-then rules; 1 slot table; 1 referenced-by rule; 1 gate rule; 1 rank table
```

**`checked:`** names the kinds of check the schema **declares**. The count says how many such rules the schema has, not how many
fired on your data.

```output examples/password-reset.check.txt
not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern
```

**`not checked:`** is the same on every pass. It names what `veral` does not do, so that the pass is not read as more than it is.
That list in plain words, with the other limits:

| Limit | In plain words |
|---|---|
| L-1 | Closed in v0.2. A complex requirement having at least two slots is now the `at least 2` line of the slot table. |
| L-2 | The text of a slot, a response or a scenario is **not checked against the glossary**. A word in it that is not a Term is not noticed. Only `system` and `uses` are references. |
| L-3 | A scenario is linked to the requirements it verifies, but **nothing checks that it fits them**, or that a test exists. A scenario is a record, and no check reads a test or a result. |
| L-4 | There is **no formal meaning per pattern**. The six patterns are a closed set of names and the slots each needs, not a logic of "when ... the system shall ...". |
| L-5 | **Rules are not checked against each other.** Two rules that make a value impossible do not give a warning. The shipped schema has none of these. |
| L-6 | **Authorship cannot be proven.** The checker confirms only that `adopted_by` names a Person who exists. Anyone who can edit the outcomes file can write it; protecting the Person file alone does not prevent that. Nothing records "human approval": `approved_by` and `approved_at` are not checked by any rule. |
| L-7 | Later steps of the outcome layer are **not built**: measures of an outcome, refinement of one into smaller ones, and the obstacles to it. |
| Placeholder | A placeholder is only the literal text `TODO(`; any other text passes, and a missing `evidence` passes. |

What this means in practice:

- **A pass does not mean the requirements are right.** It means they are in a shape that can be reviewed: every approved
  requirement has a scenario or a stated waiver, serves only outcomes that name a Person on an `adopted_by` line, and refers only
  to things that exist.
- **A pass does not mean two requirements agree.** Two requirements can contradict each other and both pass.
- **A pass does not mean a scenario really tests its requirement.** It means the scenario names it.
- **A pass does not know who wrote anything.** The process of [chapter 3](03-outcomes-and-whys.md) is what the guide relies on to
  keep an agent from adopting an outcome in its own words; the tool cannot see it.

The source of truth for all of this is [SPEC.md](../SPEC.md), section 10.
