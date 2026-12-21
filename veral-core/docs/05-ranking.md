# 5. Ranking in tiers

Outcomes are not equally important, and the order is a decision that people make and change. `veral` keeps the order in one
place, a **rank block**, and works out each requirement's priority from it. Nothing about priority is stored on a requirement.

## A rank block

```veral examples/bookmarks/outcomes.veral
rank Outcome
    1  O-1
    3  O-2 O-3
    5  O-7
```

This is from the [bookmarks example](../examples/bookmarks/outcomes.veral). Each line is a **tier**: a number, then the ids in it.
Tier 1 is first. Read it as an ordered list in which some places are shared:

- **A total preorder.** Every two ranked outcomes can be compared: one comes before the other, or they are *equal*.
- **Equal outcomes share a tier.** O-2 and O-3 are equal in the example. If every tier holds one id, the list is a strict order.
- **Gaps are fine.** The numbers here are 1, 3 and 5. A tier can be inserted later (a 2) without renumbering anything else.
- **Reprioritising is moving an id** from one line to another.
- The numbers are positive whole numbers, written in increasing order, and each is used once.
- There is one rank block for the class, in one file.

## `allow` and `require`

The schema's declaration says which outcomes may and must be ranked:

```veral examples/schema.veral
rank Outcome by standing: allow adopted proposed held, require adopted
```

- **`allow`** lists the standings that may appear in a tier. A retired outcome is not in the list, so it may not be ranked.
- **`require`** lists the standings that must appear in a tier. Every adopted outcome has to be ranked.
- An outcome that is allowed but not required may be left out. It is then unranked, which is not a fault. In the bookmarks example
  the held outcome O-4 is left out on purpose.

The faults are in `rank-faults.veral`:

```output docs/errors/rank-faults.out
error: rule-failed
  rank-faults.veral:28:1
  O-2 is adopted but sits in no tier of `rank Outcome`; add it to a tier line.

  28 | Outcome O-2
     | ^^^^^^^^^^^
```

```output docs/errors/rank-faults.out
error: repeated-field
  rank-faults.veral:41:5
  O-1 appears twice in `rank Outcome` (tier 1 and tier 1); keep it in one tier.

  41 |     1  O-1 O-1
     |     ^^^^^^^^^^
```

```output docs/errors/rank-faults.out
error: rule-failed
  rank-faults.veral:42:5
  O-3 is retired, so it may not be ranked; remove it from its tier.

  42 |     3  O-3
     |     ^^^^^^

  May be ranked: adopted, proposed, held.
```

```output docs/errors/rank-faults.out
error: rule-failed
  rank-faults.veral:43:5
  Tier 2 comes after tier 3; write the tiers in increasing order.

  43 |     2  O-9
     |     ^

  Tier numbers may skip (1, 3, 7 is fine); they must only increase.
```

Chapter 9 also shows a tier that is not a number, a tier number used twice, and a second rank block.

## Derived priority

`veral show` ([chapter 8](08-veral-show.md)) prints a priority for each requirement. It is never written in the file. The rule:

1. A requirement that serves **adopted** ranked outcomes gets the **lowest tier number among them**: `tier 3`.
2. If none of the outcomes it serves is adopted but some are ranked, it gets the lowest of their tiers, marked **provisional**:
   `tier 5, provisional`. The priority is a guess until an outcome is adopted.
3. Otherwise it is **unranked**.

"Adopted" here means the standings of `require`. All three appear in the bookmarks example:

```output examples/bookmarks/expected.show.txt
R-2 (approved, tier 1, verified by S-2): When a client sends a new web address to a collection, the bookmark service shall store the bookmark and answer with its id.
```

```output examples/bookmarks/expected.show.txt
R-8 (draft, tier 5, provisional): When a client asks for all the bookmarks of a collection, the bookmark service may send them in pages of a size the client chooses.
```

```output examples/bookmarks/expected.show.txt
R-9 (draft, unranked): The bookmark service should keep a bookmark for as long as its client does not delete it.
```

R-2 serves O-1, which is adopted and in tier 1. R-8 serves only O-7, which is proposed and in tier 5. R-9 serves only O-4, which is
held and in no tier.

An approved requirement serves only adopted outcomes (the gate of [chapter 3](03-outcomes-and-whys.md)), so an approved one is
never provisional.

## Where the rank is declared

The rank of a class is declared once in the schema, as in the line above, and the data holds one `rank` block for it. The
schema may also hold `summary Outcome by standing`, which counts the outcomes on every pass; the two are independent, and rank
works without a summary. A class has at most one rank declaration.
