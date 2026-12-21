---
paths:
  - "crates/sv2-ast/**"
---

# sv2-ast — typed accessors over the CST

This crate is a view. It owns no data, and every rule below follows from that.

## Owns no data

An accessor type wraps exactly one `SyntaxNode` and nothing else. It returns nodes and
tokens; the caller asks those for text. No `String`, `Box<str>`, `Vec<String>` field, and
no public function returning `String`. `scripts/check_ast_leaks.py` fails on each.

ADR-0004 justifies the lossless tree partly because this crate makes it affordable.
Copying text out is how that stops being true.

## The marker, and the six states

Every accessor carries `// node: Kind`, **in `src/`**. `scripts/ast_coverage.py` counts
markers under `src/` only — a marker in a test file counts for nothing, because it would
read as implemented with no accessor shipped, and `check_ast_leaks.py` inspects `src/`
alone. The counted scope and the inspected scope are the same one on purpose.

Counted against `.claude/state/node-kinds.json`:

- **implemented** — a marker claims a kind. Counted.
- **unimplemented** — a kind no marker claims. Tracked, never a failure.
- **absent** — a marker claims a kind that does not exist. A defect: the kind is added to
  the parser's `NODES` and regenerated, or the marker is wrong.
- **unproved** — an implemented kind with no non-empty malformed case. A defect.
- **unswept** — an implemented kind whose `assert_<kind>_accessor` the sweep does not both
  define and call, so no tree ever reaches it. A defect.
- **stray** — a malformed case naming no kind. A defect.

A large unimplemented count is the honest state of this crate, not a problem to fix. The
four defect states are the ones that mean something is wrong.

## A malformed case per accessor, in the same change

Three things, because absence is not the only way to be wrong:

1. the parse still yields a tree — it always does, and the accessor sees a partial one;
2. the accessor reports **absence** rather than guessing — and that something *reported*
   it: read `Parse::errors()`, because absence nothing reported is absence guessed;
3. the neighbouring accessors still answer. This is dischargeable now that the crate has
   more than one accessor, so discharge it: ask a different accessor about the same
   damaged tree and assert it answers correctly. `Import`'s case asks `RootNamespace`
   whether the broken import is still its one member. Where a fixture gives the
   neighbour nothing to answer — the root-namespace case writes no import — say that in
   the test and assert the only thing left, which is that the neighbour does not invent
   one. A `kind()` check on the accessor under test never stands in for this.

Where the grammar admits one child and the tree carries two, the case pins **which** is
chosen. `.claude/rules/tests.md` governs where expectations may come from; read it.

A recovery outcome is not a spec rule, and it is usually not an ADR either. The
specification says a package body closes with `}`; it says nothing about what this parser
does when one does not. For a recovery outcome the source is **the parser** — name the
function and the file. ADR-0004 supports only the shape (an error node is just another
node, so a partial tree survives), never a particular outcome.

Do not reach for ADR-0022. It is about deviation diagnostics and strict conformance and
says nothing about recovery; `crates/sv2-syntax/src/parser/recovery.rs` mentions both in
one sentence, which is where that mistake comes from. It has been made twice here.

### The case is a directory named for its kind

`crates/sv2-ast/tests/malformed/<kind-in-kebab>/<condition>.sysml` (or `.kerml`).
`RootNamespace` is proved by `root-namespace/unclosed-body.sysml`.

The kind is the directory, not a filename prefix, because a filename cannot carry both
unambiguously: `-` separates the words inside a kebab kind *and* would separate kind from
condition, and 91 kinds have a kebab form that prefixes another's. `package-body-missing`
reads equally as `Package` + "body missing" and as `PackageBody` + "missing", and no rule
can tell them apart. A directory keeps the two in separate namespaces.

`scripts/ast_coverage.py` fails on an implemented kind with no non-empty case (`unproved`)
and on a case that names no kind (`stray`) — a misspelled directory, or a file left at the
top level, which would otherwise stop counting in silence.

The gate checks the case *exists* and is not empty. It cannot check that it asserts the
right things, so review does.

## An accessor answers for its own production, and delegates for the rest

When a child has a node kind of its own, the accessor returns the **typed view** of it,
not a raw `SyntaxNode`, and does not reach past it:

```rust
pub fn prefix(&self) -> Option<MemberPrefix> { ... }   // not Option<SyntaxNode>
// the caller then asks the prefix its own question:
member.prefix().and_then(|prefix| prefix.visibility())
```

`PackageMember` and `AliasMember` both carry a `MemberPrefix`, and the visibility lives
inside it. An accessor on either that returned the visibility directly would be answering
for a node it is not a view of — which is the same move as `declaration()` returning a
grandchild, a defect caught by mutation on the `Import` round. Reaching across a
production boundary is how two accessors start disagreeing about one fact.

The consequence is an ordering one: **a shared child is worth taking out of worklist
order.** `MemberPrefix` went ahead of its position because three productions were about
to reach into it. Say why in the commit when you reorder; the worklist is advisory
(ADR-0025) and this is a good reason to leave it.

When the child production has *no* node of its own — `DefinitionElement` and
`UsageElement` are alternations that build nothing — there is nothing to delegate to, and
the accessor returns the concrete element it finds. Say so, because the next reader will
wonder why this one is untyped.

There is a third case, and it is not the second one: the child has a node kind of its
own, but **which** kind is not fixed. `ImportDeclaration` is `MembershipImport |
NamespaceImport`, and this parser builds a node for whichever matched — at a checkpoint,
in `imported`, which is why reading the production alone suggests no node and the tree
says otherwise. Both alternatives are counted kinds, so the rule above asks for a typed
view, and `AstNode` cannot give one: it declares one `KIND` per view, so no signature
admits both. The accessor returns a raw `SyntaxNode` and the returned `kind()` is the
discriminator. An enum over the alternatives would be a new abstraction invented before
any of them has an accessor, which is the same wall the expression layer hit
(`ElementFilterMember::filter`, decision `ast-expression-child`).

Both of `ImportDeclaration`'s alternatives have views now, and the question was asked and
deferred **once, for the crate** (decision `ast-alternative-views`): do not add a one-off
enum at any single accessor. When it is taken, it is taken in the trait, by replacing
`const KIND` with `fn can_cast(kind) -> bool` so that an enum over views is itself an
`AstNode`, as an amendment to ADR-0025. Until then, raw with `kind()` as the
discriminator is the rule, in all three cases.

So: **measure the tree before deciding which case you are in.** The production text does
not tell you whether a node is built, and all three cases return something different.

### The delegation ripple is part of the change

A new view obliges every shipped accessor that returned that kind raw to be upgraded in
the same commit. This is not optional tidying: two accessors answering the same question
in different types is how callers start depending on the weaker one. Measured so far —
`QualifiedName` cost 3 call sites, `VisibilityIndicator` 7 (two parents, 821 instances),
`ImportDeclaration` 4.

Two consequences worth knowing before you start. `tests/sweep.rs`'s per-kind assertion
functions end up mixing typed and raw children, so each says in one line which are which;
and they outgrow clippy's 60-line limit, which is why several are split into a
`assert_<kind>_accessor` entry plus a helper. Both are expected, not signs of a wrong
turn.

A tautology appears too: once an accessor is typed, `assert_eq!(child.kind(), K)` is
guaranteed by `cast` and proves nothing. Replace it with what the view cannot guarantee —
that the child it wraps is there, or which alternative it is — rather than deleting it.

### A family built by one parser method shares its tests, not its views

Where one parser method builds several productions that differ only in data — the eight
`simple_definition` builds from `SIMPLE_DEFINITIONS` — each still gets its own view, one
file in `src/` with its own `// node:` marker, because a view is of one node kind. What
their tests assert is the same, so it is written once:

- `tests/simple_definitions/mod.rs` holds a `Production` per kind: the node kind, the
  prefix kind, the keyword, the usage the keyword opens without `def`, and a `read` that
  calls the typed accessors. Adding a sibling adds one `Production` and one reader.
- `tests/sweep.rs` keeps a one-line `assert_<kind>_accessor` per kind, delegating to
  `assert_simple_definition`. The per-kind name stays because `ast_coverage.py` counts
  `unswept` by it.
- `tests/malformed.rs` keeps a `#[test]` and a fixture directory per kind, each calling
  `def_written_twice` or `def_missing`. A condition that belongs to one kind alone — the
  `individual` before an `attribute` — stays written out for that kind.

A production another method builds may join when its tree and its recovery are the
family's, measured rather than assumed: `<prefix> '<keyword>' 'def'`, then whatever the
production's `tail` names, one `<keyword> def` deciding where it begins. `PortDefinition`
(`port_definition`) has a `Definition` and a `ConjugatedPortDefinitionMember` holding no
token; `RequirementDefinition`, `ConcernDefinition`, `ViewDefinition`,
`ViewpointDefinition`, `ConstraintDefinition`, `CalculationDefinition`,
`ActionDefinition`, `AnalysisCaseDefinition`, `VerificationCaseDefinition`,
`StateDefinition` and `InterfaceDefinition` have a
`DefinitionDeclaration` and a body of their own kind, and no `Definition` node. The
sweep's shape asserts exactly the tail, and the reader reports what the view answers for
it. A production whose recovery differs does not join.

Nor does one whose kind is more than one keyword. `UseCaseDefinition` (`'use' 'case'
'def'`) shares the family's tree and recovery, but `Production` names one kind keyword, so
it writes its own tests rather than widening `Production` for one kind: its own sweep
shape and slot facts (`assert_use_case_definition_accessor`), its own malformed tests,
and a third malformed case only it has, `use def A;`, which begins no node at all.
`EnumerationDefinition` is outside the family for a different reason: it has no prefix
node, its `DefinitionExtensionKeyword*` being its own children, so its sweep shape has a
variable-length head and its tests are its own too. `MetadataDefinition` is outside for
the same reason and one more: its prefix is `'abstract'?` alone (no `variation`, which
recovers as an `Error` outside the node), held as its own token beside its own extension
keywords. Its tail is a `Definition`, whose body may hold definitions with keywords of
their own, so its keyword accessors reading descendants are *not* equivalent the way
`EnumerationDefinition`'s are, and a hand-written nested case in `tests/positive.rs` says
so.

`ExtendedDefinition` (`BasicDefinitionPrefix? DefinitionExtensionKeyword+ 'def'
Definition`) is outside for the same reasons as `MetadataDefinition`, and has no kind
keyword at all: its `#` keywords stand in for one, so the sweep asserts at least one.
Its basic prefix is a node, as `IndividualDefinition`'s is, and the same nested case
applies to both slots.

The positive case stays per kind: it reads a corpus file chosen for that kind, and the
choice is the point. Mutation still runs per accessor, since the views are separate code;
a shared assertion proven against one kind proves nothing about another kind's reader.

### A kind whose tree depends on the language

ADR-0015 lets the two grammars build different trees from the same text. `Dependency` is
the first such view: `SysML` wraps the declaration's parts in a `DependencyDeclaration`,
and `KerML` writes them inline. The view still answers for its own children only, so its
inline-part accessors answer in `KerML` and are empty in `SysML`, where the parts are the
declaration's (the user's choice, 2026-11-01). The sweep tells the languages apart by what
the node holds, never by asking the file, and the malformed cases come in pairs, one per
language, over the same text.

## The expression layer

An expression's operands are members (`ArgumentMember`, `ArgumentExpressionMember`, ...)
holding an expression of whichever kind matched, so they come back raw and the caller reads
`kind()` (decisions `ast-expression-child`, `ast-alternative-views`). Two things make every
expression accessor a descendants trap, and `ConditionalExpression` met both. Operands nest:
a branch may be another conditional, so a search below the node answers an inner one's `?`
or `else`. And every operator expression owns an `EmptyResultMember`, so a search for the
result finds an operand's first. Read children, and where the corpus nests only on one side
(it nests conditionals only in else branches), pin that and write the other side by hand.

The tokens of an operator expression are `expect`ed, so a missing `?` or `else` is a
missing token, but its members are built whatever follows, so a missing operand is a
zero-width member, never an absent one. Say which in each accessor's doc.

## A corpus count in a doc comment is pinned, or it is not written

A count measured with a throwaway probe is true on the day and goes stale silently when
the corpus is re-pinned or the parser changes what it builds (decision
`ast-corpus-count-provenance`). So:

- **A count that only describes the corpus is not written.** "121 in the corpus, all
  under `PackageMember`" argues nothing; the shape claims beside it are what the sweep
  proves, and they are enough.
- **A count a sentence draws a conclusion from is pinned** in `tests/corpus_counts.rs`,
  with that sentence quoted beside the row, and the doc comment says "pinned by
  `tests/corpus_counts.rs`". "`Feature` 130 times, `Flow` once, which is why the positive
  case reads the `Flow`" is one; so is a zero that explains why a mutation survived.
- **Name the scope the figure was measured over**, and measure over that scope: "in the
  corpus" is the pinned corpus alone, "the repository's trees" adds `tests/rejection`.
  The first run of the counting test found two sentences that said the first and meant
  the second.

When a pinned figure moves, re-read the sentence it supports before changing the number:
the conclusion may no longer follow.

## The sweep is where an accessor is actually exercised

`tests/sweep.rs` walks every tree in the repository — 311 corpus files and 299 rejection
files. An accessor that is not called from there is not swept at all, and the suite stays
green because it has nothing to check, which is the failure ADR-0025 exists to prevent.

`ast_coverage.py` now catches that as **unswept**: a kind counts as swept only when
`tests/sweep.rs` both defines `assert_<kind_in_snake>_accessor` and calls it. Defining it
and forgetting the call fails the gate, which is the whole point — that was the shape of
the hole. Line comments are stripped before the scan, so a doc comment mentioning the call
does not satisfy it.

What the check cannot do is judge the assertions. It proves a tree reaches your accessor;
it says nothing about whether anything would fail if the accessor were wrong. That is
still on you, and the mutation step below is how you discharge it.

Each kind gets an `assert_<kind>_accessor` asserting:

- the cast contract — `cast` succeeds exactly when `kind()` matches, and `syntax()` hands
  back the node it was cast from;
- the differential — re-derive the same fact by walking the tree directly, then assert
  **equality**, not containment.

Equality, because a subset check reads like a differential and is not one. Measured on the
first accessor against six plausible `members()` defects, `children.contains(member)`
caught one and equality caught all six: containment passes an accessor that returns
nothing, one that reverses the order, and one that silently filters a kind out.

An accessor that legitimately filters — most will, being a view of one child — filters in
the re-derivation too, with a comment saying why. That is the point: the equality forces
the decision to be written down instead of made by accident. What is never acceptable is
relaxing equality to containment to make a filtering accessor pass.

Then mutate the accessor and watch the sweep go red before you trust it. An assertion
nobody has seen fail is a guess.

A surviving mutation that is equivalent **only because the grammar forbids a shape** is
not equivalent yet. Add the one grammar fact it rests on to the sweep, with its clause
and the mutation it covers named beside it, and scan only the slot it concerns. Then the
equivalence is proved over every tree rather than assumed (decision
`ast-equivalence-by-assertion`; the add-accessor skill has the three rules). It is a
procedural step, like the property-test leg: the gate cannot tell a needed assertion from
a missing one, so review does.

## What this crate does not do

It raises `ID-MALFORMED` and `ID-ORPHAN`, because attaching an `@id` note to its
declaration needs nothing beyond the current file. It does **not** allocate an identifier,
detect a duplicate, resolve a name, or construct a metaclass. Those need more than one
file, or need the metamodel, and writing one here is how the layering quietly dies.

## Test and development code

Unit tests at the bottom of the file they test, in `#[cfg(test)] mod tests` — the only
place a test reaches a private item, and compiled out of the shipped crate. Everything
else lives outside `src/`: shared support in `tests/trees/`, data in `tests/malformed/`,
tooling in `examples/`. `utils`, `helpers`, `common`, `misc`, `manager` and `handler` are
banned names anywhere under `crates/`, test files included.
