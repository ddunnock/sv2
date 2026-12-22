// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! One malformed case per accessor (`.claude/rules/ast.md`).

mod simple_definitions;
mod trees;

use sv2_ast::{
    AliasMember, AstNode, AttributeDefinition, BasicDefinitionPrefix, BinaryOperatorExpression,
    BindingConnector, ClassificationExpression, Comment, ConditionalBinaryOperatorExpression,
    ConditionalExpression, ConjugatedPortDefinition, ConjugatedPortDefinitionMember, Connector,
    Definition, DefinitionDeclaration, DefinitionPrefix, Dependency, Documentation,
    ElementFilterMember, EmptyMultiplicityMember, EnumerationDefinition, ExtendedDefinition,
    ExtentExpression, Feature, FilterPackage, Identification, Import, LibraryPackage, MemberPrefix,
    MembershipImport, MetaclassificationExpression, MetadataDefinition, NamespaceFeatureMember,
    NamespaceImport, NonFeatureMember, OccurrenceDefinitionPrefix, OwnedAnnotation, Package,
    PackageBody, PackageDeclaration, PackageMember, PartDefinition, PortDefinition, QualifiedName,
    RelationshipBody, RootNamespace, Step, Succession, TextualRepresentation,
    UnaryOperatorExpression, UseCaseDefinition,
};
use sv2_syntax::{Language, SyntaxKind, SyntaxNode, SyntaxToken};

const UNCLOSED_BODY: &str = include_str!("malformed/root-namespace/unclosed-body.sysml");
const DECLARATION_NAMES_NOTHING: &str =
    include_str!("malformed/import/declaration-names-nothing.sysml");
const ORPHANED_VISIBILITY: &str =
    include_str!("malformed/package-member/orphaned-visibility.sysml");
const SHORT_NAME_UNCLOSED: &str = include_str!("malformed/alias-member/short-name-unclosed.sysml");

/// Every `Import` in `root`, in document order.
fn imports(root: &SyntaxNode) -> Vec<Import> {
    root.descendants().filter_map(Import::cast).collect()
}

/// Every `PackageMember` in `root`, in document order.
fn members(root: &SyntaxNode) -> Vec<PackageMember> {
    root.descendants().filter_map(PackageMember::cast).collect()
}

/// `root-namespace/unclosed-body.sysml`: the first package's body is never closed, so
/// the parser's recovery reads to end of file, and the second `package` becomes one of
/// the first package's OWN members rather than a sibling of it at the root.
///
/// The source for that outcome is the parser, and only the parser: `body_elements` in
/// `crates/sv2-syntax/src/parser/namespace.rs` loops `while !self.at_end() && !at(until)`,
/// so a body whose terminator never arrives consumes the rest of the file. No ADR states
/// it and no clause states it — the specification says a package body closes with `}`
/// and stops there. What ADR-0004 supports is the shape, not the outcome: an error node
/// is just another node, so recovery keeps the partial tree instead of discarding it.
///
/// Of the three things a malformed case must prove (`.claude/rules/ast.md`):
///
/// 1. the parse still yields a tree — asserted;
/// 2. the accessor reports absence rather than guessing — asserted in both halves:
///    exactly one top-level member rather than the two the source text names, *and* a
///    diagnostic saying why, because absence that nothing reported is absence guessed;
/// 3. the neighbouring accessors still answer — asserted as far as THIS fixture allows,
///    which is not far: it contains no import, so the only thing `Import` can be asked
///    is whether it invents one, and it must not. The substantive form of part 3 lives
///    in the import case below, where the damaged subject is the import and the
///    neighbour asked is `RootNamespace`, which does have something to say about it.
#[test]
fn unclosed_body_nests_the_next_package_rather_than_dropping_it() {
    let parse = trees::parsed(UNCLOSED_BODY, Language::SysMl);

    // 1. the parse still yields a tree: the root is still `RootNamespace`.
    let namespace =
        RootNamespace::cast(parse.syntax()).expect("the root node is always RootNamespace");

    // 2a. absence, not a guess: the second package was swallowed into the first's
    // unclosed body, so the ROOT has exactly one member, not the two the text names.
    let members: Vec<_> = namespace.members().collect();
    assert_eq!(
        members.len(),
        1,
        "the root must not be reported as having two members when the recovery nested \
         the second package inside the first"
    );

    // 2b. and the absence was reported: recovery that silently accepted an unclosed
    // body at end of file would leave 2a green while telling the caller nothing.
    assert!(
        !parse.errors().is_empty(),
        "an unclosed package body must produce a diagnostic, not a quietly short tree"
    );

    // The one member is a genuine node, and it is the FIRST package carrying the second
    // inside it -- `len() == 1` alone holds just as well in a world where the second
    // package was dropped from the tree entirely, which is the opposite claim.
    let only_member = &members[0];
    assert_eq!(only_member.kind(), SyntaxKind::PackageMember);
    assert!(
        only_member.text().to_string().contains("Formed"),
        "the swallowed package must be nested inside the unclosed one, not lost: \
         the surviving member's text does not mention it"
    );

    // 3. the neighbour, for what it is worth here: this fixture declares no import, so
    // `Import` must report none. An accessor that cast something else to `Import`
    // because the tree was damaged would fail this.
    assert!(
        imports(&parse.syntax()).is_empty(),
        "no import is written in this fixture, so none may be reported"
    );
}

/// `import/declaration-names-nothing.sysml`: `public import ;` names nothing, so the
/// declaration's nodes are present and **zero width**.
///
/// The source is the parser, and only the parser: `import_declaration` opens
/// `ImportDeclaration`, `imported` takes a checkpoint and calls `qualified_name`, and
/// `qualified_name` opens its own node before calling `expect_name`, which reports a
/// diagnostic rather than consuming anything (`crates/sv2-syntax/src/parser/import.rs`).
/// No clause states this and no ADR states it; the specification says only what an
/// import must contain (`SysML` 8.2.2.5.1, `KerML` 8.2.3.4.2).
///
/// This is the inverse of the root-namespace case, and the reason it was chosen. There,
/// the damage removed a member and the risk was reporting too many. Here nothing is
/// missing from the tree at all: `declaration()` returns `Some`, and a caller reading
/// that as "the import names something" is **confidently wrong**. Presence is not
/// evidence, which is precisely what an absence check cannot catch.
///
/// Parts 1, 2 and 3 of `.claude/rules/ast.md` are all discharged here — see the comments
/// at each assertion. Part 3 is no longer vacant: `RootNamespace` is a real neighbour
/// with a real answer about this tree.
#[test]
fn an_import_naming_nothing_still_reports_a_declaration_that_names_nothing() {
    let parse = trees::parsed(DECLARATION_NAMES_NOTHING, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree, and the import is in it.
    let found = imports(&root);
    assert_eq!(
        found.len(),
        1,
        "the fixture writes one import, and a missing name must not cost the import node"
    );
    let import = &found[0];

    // 2a. the half that is intact must read as intact: visibility is mandatory in this
    // production and is written here, so an accessor that reported the whole import as
    // damaged would be as wrong as one that reported it as fine.
    let visibility = import
        .visibility()
        .expect("`public` is written, so the VisibilityIndicator is there");
    assert_eq!(
        visibility.keyword().map(|token| token.kind()),
        Some(SyntaxKind::KwPublic),
        "the indicator is reached as a typed view and reports `public` by token kind"
    );
    assert!(
        !import.is_import_all(),
        "no `all` is written, so none may be reported"
    );

    // 2b. the damaged half, and the whole point of this case: the declaration node is
    // PRESENT, so `is_some()` proves nothing, and it is EMPTY, which is the only thing
    // that tells the caller the import names nobody. Both halves are asserted, because
    // either alone is satisfied by a defect: `is_some()` alone passes an accessor that
    // reports a name it invented, and emptiness alone passes one that dropped the node.
    let declaration = import
        .declaration()
        .expect("recovery opens the declaration before it looks for a name, so it is there");
    // The kind no longer needs asserting -- `cast` guarantees it -- so the typed view
    // buys a stronger statement instead: the alternative inside is present and is itself
    // empty, which is what "opened before the name was sought" means one level down.
    assert_eq!(
        declaration.imported().map(|node| node.kind()),
        Some(SyntaxKind::MembershipImport),
        "no `*` was written, so the checkpoint closed as a membership import"
    );
    assert_eq!(
        declaration.syntax().text_range().len(),
        0.into(),
        "the declaration names nothing, so it must be zero width -- a non-empty range \
         here would mean the accessor is reporting text the author never wrote"
    );

    // 2c. and the emptiness was reported: a parser that accepted `import ;` in silence
    // would leave 2b green while telling the caller nothing was wrong.
    assert!(
        !parse.errors().is_empty(),
        "an import that names nothing must produce a diagnostic, not a quietly empty node"
    );

    // 3. the neighbouring accessor still answers, and answers correctly: the root holds
    // exactly this import as its one member. This is the part the root-namespace case
    // above could not discharge, because it had no neighbour to ask.
    let namespace = RootNamespace::cast(root.clone()).expect("the root is always RootNamespace");
    let members: Vec<_> = namespace.members().collect();
    assert_eq!(
        members.len(),
        1,
        "the damaged import is still the root's one member; a comment is trivia, not a member"
    );
    assert_eq!(members[0], *import.syntax());
}

/// `package-member/orphaned-visibility.sysml`: `package P { private ; part def A; }`.
/// The author's `private` is recovered into an `Error` **sibling**, and the member that
/// follows it has an empty prefix.
///
/// The source is the parser, and only the parser: `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`) opens a `SyntaxKind::Error`, always takes
/// the first token, and stops at a `;` at the depth it began from, so both `private` and
/// `;` land in that node; `at_member_keyword` is what then ends the run, which is why
/// `part def A;` survives as a member of its own rather than being swallowed. The clause
/// (`SysML` 8.2.2.5.1) states only what a member is.
///
/// This is the third distinct failure mode of the three accessors so far, and that is why
/// this condition was chosen over re-pinning either of the others:
///
/// | case | the damage |
/// |---|---|
/// | `root-namespace/unclosed-body` | a member MOVED — reporting too many |
/// | `import/declaration-names-nothing` | a node PRESENT but empty — presence is not evidence |
/// | this one | the text is in the tree but attached to the WRONG node — attribution |
///
/// Nothing is missing here and nothing is wrongly empty: `prefix()` is present and empty,
/// which for a member written without a visibility is also the perfectly healthy shape
/// (`MemberPrefix`'s node is built either way, by deliberate choice — see
/// `member_prefix` in `crates/sv2-syntax/src/parser/namespace.rs`). The defect an
/// accessor could introduce is therefore not emptiness but *reaching*: looking at a
/// sibling, or at preceding text, to find the visibility the author clearly intended.
#[test]
fn an_orphaned_visibility_does_not_belong_to_the_member_after_it() {
    let parse = trees::parsed(ORPHANED_VISIBILITY, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree. The outer package is a member, and the inner
    // `part def A;` is another, so the file holds exactly two.
    let found = members(&root);
    assert_eq!(
        found.len(),
        2,
        "the outer package and the surviving `part def A;` are both PackageMembers"
    );
    let surviving = &found[1];
    assert_eq!(
        surviving.syntax().text().to_string(),
        "part def A;",
        "the second member is the item that survived the recovery run"
    );

    // 2a. attribution, the point of this case: the surviving member's prefix is present
    // and EMPTY. The `private` the author wrote is not its visibility.
    let prefix = surviving
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");
    assert_eq!(prefix.syntax().kind(), SyntaxKind::MemberPrefix);
    assert_eq!(
        prefix.syntax().text_range().len(),
        0.into(),
        "the member was written with no visibility of its own, so its prefix is empty"
    );
    assert!(
        prefix.visibility().is_none(),
        "an empty prefix reports no visibility -- asked of MemberPrefix itself, which is \
         the accessor that owns the question"
    );

    // 2b. and the `private` really is elsewhere in the tree, as a sibling Error — so
    // this test is not merely observing that a prefix is empty, which it would be for
    // any ordinary member. The whole trap exists because the text IS present.
    let orphan = surviving
        .syntax()
        .prev_sibling()
        .expect("the Error node recovery built stands immediately before this member");
    assert_eq!(orphan.kind(), SyntaxKind::Error);
    assert_eq!(
        orphan.text().to_string().trim(),
        "private ;",
        "recovery took the first token and stopped at the `;` at its own depth"
    );

    // 2c. and it was reported. Recovery that silently dropped the visibility would leave
    // 2a and 2b green while telling the caller nothing was wrong.
    assert!(
        !parse.errors().is_empty(),
        "an orphaned visibility must produce a diagnostic, not a quietly prefixless member"
    );

    // 3. the neighbouring accessors still answer. `RootNamespace` still reports its one
    // member, and `Import` — which also carries a visibility, required rather than
    // optional — must not claim anything here.
    let namespace = RootNamespace::cast(root.clone()).expect("the root is always RootNamespace");
    let top: Vec<_> = namespace.members().collect();
    assert_eq!(
        top.len(),
        1,
        "the root holds the outer package and nothing else"
    );
    assert_eq!(top[0], *found[0].syntax());
    assert!(
        imports(&root).is_empty(),
        "no import is written, so none may be reported from a stray visibility"
    );
}

/// `alias-member/short-name-unclosed.sysml`: `alias <c Car for Automobile;`. The `>` is
/// not written, so both names sit in the tree as adjacent `BasicName` siblings.
///
/// The source is the parser, and only the parser: `alias_member`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) reads `<`, takes a name, then calls
/// `expect(SyntaxKind::Gt, ...)`, which reports a diagnostic **without consuming**, and
/// carries on to read the optional member name. The clause (`SysML` 8.2.2.5.1) says only
/// that a short name is written `'<' NAME '>'`.
///
/// What this case pins that the first three could not: both slots hold the same TOKEN
/// KIND, so only position tells them apart, and the delimiter a positional rule would
/// key on is the one character missing. A rule phrased "the name between `<` and `>`"
/// reports no short name and hands `c` back as the member name — wrong about both slots
/// at once. The rule that survives is `<` opens the slot, `>` closes it, and the slot
/// holds at most one name, so the second falls through.
#[test]
fn an_unclosed_short_name_does_not_swallow_the_member_name() {
    let parse = trees::parsed(SHORT_NAME_UNCLOSED, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree, and the alias is in it.
    let found: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();
    assert_eq!(found.len(), 1, "the fixture writes one alias");
    let alias = &found[0];

    // 2a. both slots are filled, and filled with the right token each. This is the whole
    // case: `c` opened the short-name slot, and `Car` fell through to the member name
    // because the slot was never closed and holds at most one.
    assert_eq!(
        alias.short_name().map(|token| token.text().to_owned()),
        Some("c".to_owned()),
        "`c` stands after the `<`, so it is the short name even with no `>` to close it"
    );
    assert_eq!(
        alias.name().map(|token| token.text().to_owned()),
        Some("Car".to_owned()),
        "`Car` is the member name; a rule keyed on the missing `>` would report it as \
         the short name, or report it as nothing at all"
    );
    assert_ne!(
        alias.short_name().map(|t| t.text_range()),
        alias.name().map(|t| t.text_range()),
        "the two slots must never be the same token"
    );

    // 2b. the rest of the member is intact and must read as intact, or an accessor that
    // gave up on the whole node would pass 2a's shape by accident.
    assert_eq!(
        alias
            .target()
            .map(|target| target.syntax().text().to_string())
            .unwrap_or_default(),
        "Automobile",
        "the target after `for` is unaffected by the missing `>`"
    );
    assert_eq!(
        alias
            .body()
            .and_then(|body| body.terminator())
            .map(|token| token.text().to_owned()),
        Some(";".to_owned())
    );

    // 2c. and the missing `>` was reported. A parser that accepted it in silence would
    // leave 2a green while telling the caller the text was fine.
    assert!(
        parse
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.message().contains('>')),
        "the missing `>` must be diagnosed, not quietly tolerated: {:?}",
        parse.errors()
    );

    // 3. the neighbouring accessors still answer. The alias is the root's one member,
    // and `PackageMember` — which shares the MemberPrefix shape — must not claim it.
    let namespace = RootNamespace::cast(root.clone()).expect("the root is always RootNamespace");
    let top: Vec<_> = namespace.members().collect();
    assert_eq!(top.len(), 1, "the alias is the root's one member");
    assert_eq!(top[0], *alias.syntax());
    assert!(
        members(&root).is_empty(),
        "an alias is a Membership, not an OwningMembership, so it is not a PackageMember"
    );
}

const SHORT_NAME_EMPTY: &str = include_str!("malformed/alias-member/short-name-empty.sysml");

/// `alias-member/short-name-empty.sysml`: `alias <> Car for Automobile;`. The slot opens
/// and closes with nothing in it, so `Car` is the MEMBER name, not the short name.
///
/// The second fixture for one kind, and deliberately so: this is the branch of the
/// positional rule that the unclosed case cannot distinguish. "The first name after `<`"
/// satisfies `alias <c Car ...` and inverts both slots here. Only "`<` opens the slot,
/// `>` closes it, the slot holds at most one name" is right in both, and it takes both
/// fixtures to say so. `ast_coverage.py` allows several conditions per kind for this.
#[test]
fn an_empty_short_name_slot_leaves_the_member_name_where_it_is() {
    let parse = trees::parsed(SHORT_NAME_EMPTY, Language::SysMl);
    let root = parse.syntax();

    let found: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();
    assert_eq!(found.len(), 1, "the fixture writes one alias");
    let alias = &found[0];

    assert_eq!(
        alias.short_name().map(|token| token.text().to_owned()),
        None,
        "the slot was closed empty, so there is no short name to report"
    );
    assert_eq!(
        alias.name().map(|token| token.text().to_owned()),
        Some("Car".to_owned()),
        "`Car` stands after a CLOSED slot, so it is the member name"
    );
    assert!(
        parse
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.message().contains("short name")),
        "the empty slot must be diagnosed: {:?}",
        parse.errors()
    );

    // 3. the neighbour still answers.
    let namespace = RootNamespace::cast(root.clone()).expect("the root is always RootNamespace");
    assert_eq!(namespace.members().count(), 1);
}

const VISIBILITIES_LOST: &str =
    include_str!("malformed/member-prefix/visibilities-lost-to-recovery.sysml");

/// `member-prefix/visibilities-lost-to-recovery.sysml`:
/// `private protected part def A;`. Two visibilities, both recovered into one `Error`,
/// and the surviving prefix reports neither.
///
/// `MemberPrefix` is `( visibility = VisibilityIndicator )?`, so its own shape cannot be
/// wrong — every one in every tree holds nothing or one `VisibilityIndicator`, which
/// `tests/sweep.rs` asserts over all 610 trees. There is no violated shape to pin, so
/// this case pins the one thing that can go wrong instead: **attribution**.
///
/// The source is the parser: `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`) takes the first token always and runs to
/// a member keyword, so `private protected` lands in a single `Error` and `part def A;`
/// survives as its own member. The clause (`SysML` 8.2.2.5.1) says only that a visibility
/// in front of a member belongs to it.
///
/// Why two *disagreeing* words rather than `private private`: an accessor that went
/// looking sideways for "the visibility the author meant" finds two candidates and no
/// principled way to choose. There is nothing to invent, which states the rule more
/// sharply than a case where guessing would have happened to be right.
#[test]
fn a_prefix_does_not_claim_a_visibility_recovery_took() {
    let parse = trees::parsed(VISIBILITIES_LOST, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree, with the surviving member in it.
    let found = members(&root);
    assert_eq!(found.len(), 1, "`part def A;` survives as the one member");
    let prefix = found[0]
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");

    // 2a. attribution: the prefix reports no visibility, although two were written
    // immediately before it.
    assert!(
        prefix.visibility().is_none(),
        "neither lost visibility is this member's, so none may be reported"
    );
    assert_eq!(
        prefix.syntax().text_range().len(),
        0.into(),
        "a prefix with no visibility of its own is zero width"
    );

    // 2b. and both words really are in the tree, in one Error node — so this is a
    // statement about attribution and not merely about an empty prefix, which is the
    // ordinary shape of most members in the corpus.
    let orphan = found[0]
        .syntax()
        .prev_sibling()
        .expect("the Error recovery built stands immediately before the member");
    assert_eq!(orphan.kind(), SyntaxKind::Error);
    assert_eq!(
        orphan.text().to_string().trim(),
        "private protected",
        "recovery took both words into one node, not one each"
    );

    // 2c. one diagnostic for two lost words: the count is not a measure of how much was
    // lost, and a caller using it that way would under-count here.
    assert_eq!(
        parse.errors().len(),
        1,
        "the pair is reported once: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer. Every `MemberPrefix` in this tree is empty — the
    // outer member has none either — and no accessor invents one.
    let prefixes: Vec<MemberPrefix> = root.descendants().filter_map(MemberPrefix::cast).collect();
    assert!(
        !prefixes.is_empty(),
        "the surviving member has a prefix, so there is at least one to check"
    );
    assert!(
        prefixes.iter().all(|prefix| prefix.visibility().is_none()),
        "no prefix anywhere in this tree was written a visibility"
    );
    assert!(
        imports(&root).is_empty() && root.descendants().filter_map(AliasMember::cast).count() == 0,
        "no import and no alias is written, so neither may be reported"
    );
}

const CONDITION_MISSING: &str =
    include_str!("malformed/element-filter-member/condition-missing.sysml");

/// `element-filter-member/condition-missing.sysml`: `private filter ;`. The one slot of
/// this production that is not optional is left empty, and the slot comes back EMPTY
/// rather than holding an `Error`.
///
/// `OwnedExpression` is not optional in `ElementFilterMember` (`SysML` 8.2.2.5.1,
/// `KerML` 8.2.5.13), and no file in the corpus omits it — 25 filter members, each with
/// exactly one condition — so this is a hand-written case for a distinction the pinned
/// corpus does not contain (`.claude/rules/tests.md`).
///
/// The source for the outcome is the parser: `owned_expression` climbs to
/// `base_expression`, whose final `else` calls `error_expected("an expression")`
/// (`crates/sv2-syntax/src/parser/primary.rs`), and `error_expected` reports **without
/// consuming**. So nothing is built for the slot, the `;` survives for the member's own
/// `expect`, and the member closes normally. No clause states that and no ADR does;
/// ADR-0004 supports only the shape, that every byte still reaches the tree.
///
/// The three things a malformed case must prove (`.claude/rules/ast.md`):
///
/// 1. the parse still yields a tree, with the filter member in it;
/// 2. the accessor reports absence rather than guessing — `filter()` is `None`, *and* a
///    diagnostic says why. Both halves matter more here than usual: the slot holds no
///    `Error` node, so the diagnostic is the only record that anything was written
///    there at all;
/// 3. the neighbours still answer, and substantively: the member's own prefix still
///    reports `private`, and the import in the same body comes back whole. The damage is
///    one slot wide, and an accessor that spread it would lose facts that are still
///    there.
#[test]
fn a_filter_with_no_condition_reports_none_rather_than_an_error_node() {
    let parse = trees::parsed(CONDITION_MISSING, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree, and the member is in it.
    let filters: Vec<ElementFilterMember> = root
        .descendants()
        .filter_map(ElementFilterMember::cast)
        .collect();
    assert_eq!(filters.len(), 1, "the fixture writes one filter member");
    let filter = &filters[0];

    // 2a. absence, not a guess: the condition slot is empty.
    assert_eq!(
        filter.filter(),
        None,
        "no condition was written, so none may be reported"
    );

    // 2b. and empty means EMPTY — there is no `Error` node standing in the slot, which is
    // what a caller would otherwise look for. The member's only node child is its prefix.
    let node_children: Vec<SyntaxKind> = filter.syntax().children().map(|c| c.kind()).collect();
    assert_eq!(
        node_children,
        [SyntaxKind::MemberPrefix],
        "the prefix is the only node child; nothing stands where the condition goes"
    );

    // 2c. something reported it. Absence that nothing reported is absence guessed, and
    // here the diagnostic is the ONLY record that a condition was expected at all.
    assert!(
        parse
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.message().contains("an expression")),
        "the empty condition must be diagnosed: {:?}",
        parse.errors()
    );

    // 2d. the member still closed: the `;` was not consumed by the failed read, so the
    // damage is one slot wide and not a run of recovery.
    assert!(
        filter.syntax().text().to_string().trim_end().ends_with(';'),
        "the member closes with its own semicolon: {:?}",
        filter.syntax().text().to_string()
    );

    // 3a. the neighbour that shares this node: the prefix keeps its visibility.
    let prefix = filter
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");
    assert_eq!(
        prefix
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.text().to_string())
            .as_deref(),
        Some("private"),
        "`private` is this member's own, and the damaged condition does not cost it"
    );

    // 3b. the neighbour in the same body: the import is whole, visibility and all.
    let found = imports(&root);
    assert_eq!(found.len(), 1, "the fixture writes one import");
    assert_eq!(
        found[0]
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.text().to_string())
            .as_deref(),
        Some("public"),
        "the import above the filter is untouched"
    );
    assert!(
        found[0].declaration().is_some(),
        "and it still names what it imports"
    );
}

const GLOBAL_QUALIFIER_NAMES_NOTHING: &str =
    include_str!("malformed/qualified-name/global-qualifier-names-nothing.sysml");
const SEGMENTS_LOST: &str =
    include_str!("malformed/qualified-name/segments-lost-to-recovery.sysml");

/// Every `QualifiedName` in `root`, in document order.
fn qualified_names(root: &SyntaxNode) -> Vec<QualifiedName> {
    root.descendants().filter_map(QualifiedName::cast).collect()
}

/// `qualified-name/global-qualifier-names-nothing.sysml`: `public import $::;`. The final
/// `NAME` is not optional (`KerML` 8.2.3.4.1), and here nothing was written for it.
///
/// `expect_name` reports without consuming (`crates/sv2-syntax/src/parser/recovery.rs`),
/// so the node is built holding both punctuation tokens and no name token at all. The
/// three accessors must then disagree in exactly the right way: the `$` really is there,
/// and no segment is.
///
/// The three things a malformed case must prove (`.claude/rules/ast.md`):
///
/// 1. the parse still yields a tree, with the qualified name node in it;
/// 2. absence, reported: `segments()` is empty and `name()` is `None`, *and* a diagnostic
///    says a name was expected. `is_global()` stays true, which is the part worth
///    asserting rather than assuming — the qualifier is punctuation about where
///    resolution starts, not a name to resolve, so it does not go away with the segments;
/// 3. the neighbour still answers: `Import` reports its visibility and its declaration,
///    because the damage is inside the name and not to the import around it.
#[test]
fn a_global_qualifier_with_no_segment_names_nothing() {
    let parse = trees::parsed(GLOBAL_QUALIFIER_NAMES_NOTHING, Language::SysMl);
    let root = parse.syntax();

    // 1. the parse still yields a tree, and the node is in it.
    let names = qualified_names(&root);
    assert_eq!(names.len(), 1, "the fixture writes one qualified name");
    let name = &names[0];

    // 2a. absence: no segment was written, so none may be reported, and there is no
    // final segment to identify either.
    assert_eq!(
        name.segments().count(),
        0,
        "`$::` writes no segment name: {:?}",
        name.segments()
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        name.name().map(|token| token.text().to_owned()),
        None,
        "with no segments there is no final segment to report"
    );

    // 2b. and the qualifier does NOT go away with them: it is punctuation saying where
    // resolution starts (8.2.3.4.1 Note 3), not a segment that could be missing.
    assert!(
        name.is_global(),
        "the `$` is written, so the qualifier is there however empty the name is"
    );

    // 2c. something reported it.
    assert!(
        parse
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.message().contains("a name")),
        "the missing segment must be diagnosed: {:?}",
        parse.errors()
    );

    // 3. the neighbour still answers: the import around the damaged name is whole.
    let found = imports(&root);
    assert_eq!(found.len(), 1, "the fixture writes one import");
    assert_eq!(
        found[0]
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.text().to_string())
            .as_deref(),
        Some("public"),
        "the import's own visibility is untouched by the damage inside the name"
    );
    assert!(
        found[0].declaration().is_some(),
        "and it still has the declaration the name sits in"
    );
}

/// `qualified-name/segments-lost-to-recovery.sysml`: `alias X for A::::B;`. The name ends
/// at `A`, and `B` — the last name a reader sees — is not a segment of it.
///
/// The second fixture for this kind: the first pins absence, this one pins
/// **attribution**, which is the other way a token accessor goes wrong. The source is the
/// parser: `qualified_name` loops `while self.at(ColonColon) &&
/// self.name_follows_separator()` (`crates/sv2-syntax/src/parser/import.rs`), so a `::`
/// with no name after it is not part of the name, and the loop never runs.
///
/// 1. the parse still yields a tree, with a one-segment name in it;
/// 2. attribution, not a guess: `name()` is `A`, not `B`, although `B` is written last.
///    An accessor reading the node's text, or scanning past the node's own tokens, would
///    hand back `B`. The lost run really is in the tree, in one `Error`, so this is a
///    statement about attribution and not merely about a short name;
/// 3. the neighbour still answers: the alias still reports the target it does have.
#[test]
fn a_name_does_not_claim_a_segment_recovery_took() {
    let parse = trees::parsed(SEGMENTS_LOST, Language::SysMl);
    let root = parse.syntax();

    // 1. one qualified name, one segment, though the text writes three names.
    let names = qualified_names(&root);
    assert_eq!(names.len(), 1, "the fixture writes one qualified name");
    let name = &names[0];
    assert_eq!(
        name.segments()
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>(),
        ["A"],
        "the name ends at the separator that has no name after it"
    );

    // 2a. attribution: the final segment is `A`. `B` is the last name written, and it is
    // not this name's.
    assert_eq!(
        name.name().map(|token| token.text().to_owned()),
        Some("A".to_owned()),
        "`B` is not a segment of this name, so it may not be reported as its final one"
    );
    assert!(
        !name.is_global(),
        "no `$` is written, so the qualifier is not there"
    );

    // 2b. and `B` really is in the tree, in one Error node with the rest of the run —
    // so this says something about attribution, not merely that the name is short.
    let orphan = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recovery built an Error node for the run it could not read");
    assert_eq!(
        orphan.text().to_string().trim(),
        "::::B;",
        "recovery took the whole run into one node, the closing `;` included"
    );

    // 2c. one diagnostic for the whole run: the count is not a measure of how many
    // segments were lost.
    assert_eq!(
        parse.errors().len(),
        1,
        "the run is reported once: {:?}",
        parse.errors()
    );

    // 3. the neighbour still answers: the alias reports the target it does have, and its
    // own name slot is undamaged.
    let aliases: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();
    assert_eq!(aliases.len(), 1, "the fixture writes one alias");
    assert_eq!(
        aliases[0].name().map(|token| token.text().to_owned()),
        Some("X".to_owned()),
        "the alias's own name stands before the damage and is untouched"
    );
    assert!(
        aliases[0].target().is_some(),
        "and it still reports the target it does have"
    );
}

const FIRST_OF_TWO_LOST: &str =
    include_str!("malformed/visibility-indicator/first-of-two-lost-to-recovery.sysml");

/// `visibility-indicator/first-of-two-lost-to-recovery.sysml`:
/// `public private import A::*;`. The import's indicator is `private` — the SECOND word
/// — and `public` belongs to nobody.
///
/// Like `MemberPrefix`, this kind's own shape cannot be wrong: it is three keywords and
/// nothing else, every one of the 821 in the repository holds exactly one token, and an
/// empty one is unreachable from either caller (`body_elements` enters only on
/// `at_visibility`; a bare `import A::*;` is reported as "unexpected `import`" and never
/// reaches `import()`). So there is no violated shape to pin and no reachable absence
/// either, and this case pins **attribution** instead.
///
/// The source is the parser: `at_import` wants a visibility then `import`, which
/// `public private` is not, so `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`) takes `public` into an `Error` and
/// `private import A::*;` parses as an import of its own.
///
/// 1. the parse still yields a tree, with one import in it;
/// 2. attribution, not a guess: the indicator reports `private`. Anything that took the
///    first visibility in the statement, or looked leftwards past the node, would answer
///    `public`. The two disagree, so no wrong answer here is accidentally right;
/// 3. the neighbours still answer: the import reports its declaration, and no
///    `MemberPrefix` anywhere claims the lost word.
#[test]
fn an_indicator_reports_its_own_keyword_not_the_one_recovery_took() {
    let parse = trees::parsed(FIRST_OF_TWO_LOST, Language::SysMl);
    let root = parse.syntax();

    // 1. one import, and it has an indicator.
    let found = imports(&root);
    assert_eq!(found.len(), 1, "`private import A::*;` is the one import");
    let indicator = found[0]
        .visibility()
        .expect("the import states its visibility and this one is written");

    // 2a. attribution: the keyword is `private`, the second word. Asserted by TOKEN KIND
    // rather than by text, because the kind is what tells the three apart without a
    // string comparison (the point of returning the token).
    assert_eq!(
        indicator.keyword().map(|token| token.kind()),
        Some(SyntaxKind::KwPrivate),
        "the indicator's own keyword is `private`, not the `public` before it"
    );
    assert_ne!(
        indicator.keyword().map(|token| token.kind()),
        Some(SyntaxKind::KwPublic),
        "`public` is not this import's visibility"
    );

    // 2b. and `public` really is in the tree, in its own Error node — so the word was
    // not dropped, and this is a statement about attribution rather than about loss.
    let orphan = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recovery built an Error node for the word it could not place");
    assert_eq!(
        orphan.text().to_string().trim(),
        "public",
        "recovery took the first word alone, not the pair"
    );
    assert!(
        orphan.text_range().end() <= indicator.syntax().text_range().start(),
        "the lost word stands before the indicator, which is why it looks like its own"
    );

    // 2c. something reported it.
    assert_eq!(
        parse.errors().len(),
        1,
        "the stray visibility is reported once: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer.
    assert!(
        found[0].declaration().is_some(),
        "the import still names what it imports"
    );
    let prefixes: Vec<MemberPrefix> = root.descendants().filter_map(MemberPrefix::cast).collect();
    assert!(
        prefixes.iter().all(|prefix| prefix.visibility().is_none()),
        "no member prefix in this tree was written a visibility, so none may claim one"
    );
}

const TRAILING_SEPARATOR: &str =
    include_str!("malformed/import-declaration/trailing-separator.sysml");

/// `import-declaration/trailing-separator.sysml`: `public import A::;`. Every accessor
/// answers plausibly and the tree looks undamaged — which is the point.
///
/// An `ImportDeclaration`'s own shape cannot be wrong (one alternative, no tokens of its
/// own, asserted over all 756 in `tests/sweep.rs`), and the empty-but-present case is
/// already pinned for the `Import` kind by `import/declaration-names-nothing.sysml`. What
/// is left to get wrong is the **alternative**: `qualified_name` takes a `::` into the
/// name only when a name follows, so the name ends at `A`, `import_suffix` finds no `*`,
/// and `imported` closes the checkpoint as a `MembershipImport`
/// (`crates/sv2-syntax/src/parser/import.rs`). That is the alternative which parsed, not
/// the one a trailing `::` suggests was intended.
///
/// 1. the parse still yields a tree, with one declaration in it;
/// 2. the accessor reports what is there rather than guessing what was meant: the child
///    is a `MembershipImport`, its name is `A`, and **only** `Parse::errors()` says
///    anything is wrong. Asserted together, because each half alone reads as health;
/// 3. the neighbours still answer, down the whole delegation chain: the import reports
///    `public`, and the `QualifiedName` inside reports exactly one segment — the `::` is
///    a token of the alternative, not of the name and not of the declaration.
#[test]
fn a_trailing_separator_leaves_an_import_that_looks_undamaged() {
    let parse = trees::parsed(TRAILING_SEPARATOR, Language::SysMl);
    let root = parse.syntax();

    // 1. one import, one declaration.
    let found = imports(&root);
    assert_eq!(found.len(), 1, "the fixture writes one import");
    let declaration = found[0]
        .declaration()
        .expect("the node is opened before the name is sought, so it is always there");

    // 2a. the alternative that parsed, reported as itself. `imported()` is raw because
    // it is one of two kinds, so the kind is read from the node.
    let imported = declaration
        .imported()
        .expect("the alternative node is built at a checkpoint and is always there");
    assert_eq!(
        imported.kind(),
        SyntaxKind::MembershipImport,
        "no `*` follows the separator, so what parsed is a membership import"
    );

    // 2b. and it is not merely present: it names `A`, so nothing here reads as damage.
    // Nor does it claim a recursion: a `::` with no `**` after it sets no `isRecursive`.
    let membership = MembershipImport::cast(imported).expect("the kind was asserted just above");
    assert!(
        !membership.is_recursive(),
        "the separator is written, the `**` is not"
    );
    let name = membership
        .name()
        .expect("the alternative always carries its QualifiedName");
    assert_eq!(
        name.segments()
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>(),
        ["A"],
        "the name ends at the separator, so one segment and not two"
    );

    // 2c. the only thing that says otherwise. Without this the fixture would be a
    // well-formed import, which is exactly why a caller needs the diagnostics.
    assert_eq!(
        parse.errors().len(),
        1,
        "the stranded separator is reported once: {:?}",
        parse.errors()
    );

    // 3a. width is not evidence: the declaration is WIDER than the name it carries,
    // where `import/declaration-names-nothing.sysml` is zero width with a child. Neither
    // direction tells a caller what was named.
    assert!(
        declaration.syntax().text_range().len() > name.syntax().text_range().len(),
        "the declaration spans `A::` and the name only `A`"
    );

    // 3b. the separator belongs to the alternative, not to the declaration or the name.
    assert_eq!(
        declaration.syntax().children_with_tokens().count(),
        1,
        "the declaration holds its alternative and nothing else"
    );

    // 3c. the neighbour above still answers.
    assert_eq!(
        found[0]
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.kind()),
        Some(SyntaxKind::KwPublic),
        "the import's visibility is untouched by the damage inside the declaration"
    );
}

const NON_ANNOTATION_IN_BRACES: &str =
    include_str!("malformed/relationship-body/non-annotation-in-braces.sysml");

/// The five children of the braced body in `non-annotation-in-braces.sysml`.
///
/// Split out of the test only to stay inside clippy's function-length lint; the three
/// claims belong together, because each alone reads as health. One real annotation, four
/// one-token recovery fragments, and the count that a caller would misread as four extra
/// annotations.
fn assert_braced_body_children(body: &RelationshipBody) {
    assert_eq!(
        body.elements().map(|node| node.kind()).collect::<Vec<_>>(),
        [
            SyntaxKind::OwnedAnnotation,
            SyntaxKind::Error,
            SyntaxKind::Error,
            SyntaxKind::Error,
            SyntaxKind::Error,
        ],
        "the comment is an annotation; the four tokens of `part def X;` are not"
    );
    assert_eq!(
        body.elements()
            .filter(|node| node.kind() == SyntaxKind::OwnedAnnotation)
            .count(),
        1,
        "exactly one real annotation was written"
    );
    assert_eq!(
        body.elements().count(),
        5,
        "and five children came back, so a count is not an annotation count"
    );
    assert_eq!(
        body.elements()
            .filter(|node| node.kind() == SyntaxKind::Error)
            .map(|node| node.text().to_string())
            .collect::<Vec<_>>(),
        ["part", "def", "X", ";"],
        "recovery took one token at a time, not the statement as a whole"
    );
}

/// `relationship-body/non-annotation-in-braces.sysml`:
/// `public import A::* { /* a */ part def X; }`. The body is braced, closed and
/// non-empty — which is what a healthy annotated relationship looks like — and four of
/// its five children are recovery fragments.
///
/// `RelationshipBody` admits `OwnedAnnotation` and nothing else in `SysML` 8.2.2.2. The
/// braced run reads an annotation when one starts and otherwise recovers one token at a
/// time, reporting each — in `owned_annotations`, which `sysml_relationship_body` calls
/// once it has taken the `{` (`crates/sv2-syntax/src/parser/annotation.rs`) — so
/// `part def X;` becomes four `Error` nodes rather than one.
///
/// 1. the parse still yields a tree, with the body in it;
/// 2. the accessor reports what is there rather than what it means: `elements()` yields
///    all five children in order, the `Error`s included (ADR-0002 — elements with failed
///    constraints still enter the IR carrying their diagnostics), and `Parse::errors()`
///    is the only thing that says anything failed. A caller counting `elements()` as
///    annotations is wrong by four;
/// 3. the neighbour still answers, and the subtler claim: `terminator()` returns the `}`,
///    so **closed is not healthy**. The opposite case — never closed — is the fourteen
///    zero-width bodies already in the corpus, where `terminator()` is `None`.
#[test]
fn a_braced_body_reports_recovery_fragments_as_the_children_they_are() {
    let parse = trees::parsed(NON_ANNOTATION_IN_BRACES, Language::SysMl);
    let root = parse.syntax();

    let found = imports(&root);
    assert_eq!(found.len(), 1, "the fixture writes one import");
    let body = found[0]
        .body()
        .expect("the body node is built whichever alternative is written");

    // 2a, 2b and 2c: the children, the count that misleads, and the fragments.
    assert_braced_body_children(&body);

    assert_eq!(
        parse.errors().len(),
        4,
        "one diagnostic per recovered token: {:?}",
        parse.errors()
    );

    // 3a. closed is not healthy: the `}` is there, and the body is damaged anyway.
    assert_eq!(
        body.terminator().map(|token| token.kind()),
        Some(SyntaxKind::RBrace),
        "the body closed with its brace, which says nothing about what is inside it"
    );

    // 3b. the neighbour above still answers.
    assert_eq!(
        found[0]
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.kind()),
        Some(SyntaxKind::KwPublic),
        "the import's visibility is untouched by the damage inside the body"
    );
    assert!(
        found[0]
            .declaration()
            .and_then(|declaration| declaration.imported())
            .is_some(),
        "and it still reports what it imports"
    );
}

const UNCLOSED_BRACES: &str = include_str!("malformed/relationship-body/unclosed-braces.sysml");

/// `relationship-body/unclosed-braces.sysml`: `public import A::* {` and nothing more. The
/// body holds a token, is not zero width, and is **not terminated**.
///
/// The second fixture for this kind, and hand written because the corpus cannot settle the
/// question: no pinned tree holds a body whose last token is a `{` — 827 are `;`, 16 are
/// braced with both braces, 14 are zero width. Mutating `terminator()` to accept whatever
/// token came last survived the whole suite for that reason, which is the first case
/// `.claude/rules/ast.md` describes for a surviving mutation: nothing distinguished it, so
/// write the case.
///
/// The source for the outcome is the parser: `sysml_relationship_body`
/// (`crates/sv2-syntax/src/parser/annotation.rs`) takes the `{` and calls
/// `owned_annotations`, which ends its run with `expect(RBrace)` — and that reports
/// without consuming when the brace never arrives.
///
/// 1. the parse still yields a tree, with the body in it;
/// 2. absence, reported: `terminator()` is `None` although a token is present, *and* a
///    diagnostic says the `}` was expected. This is the one tree where the two readings of
///    "unterminated" come apart — the 14 zero-width bodies are empty *and* unterminated,
///    so an accessor answering from emptiness would be right about all of them and wrong
///    here;
/// 3. the neighbour still answers: the import above reports its visibility and what it
///    imports, both of which were read before the brace.
#[test]
fn an_unclosed_brace_is_a_token_but_not_a_terminator() {
    let parse = trees::parsed(UNCLOSED_BRACES, Language::SysMl);
    let root = parse.syntax();

    let found = imports(&root);
    assert_eq!(found.len(), 1, "the fixture writes one import");
    let body = found[0].body().expect("the body node is always built");

    // 2a. unterminated, although a token is there.
    assert_eq!(
        body.terminator(),
        None,
        "a `{{` opens the body and does not close it"
    );
    assert!(
        body.syntax().text_range().len() > 0.into(),
        "the body is not zero width -- it holds the `{{`, which is what makes this case \
         different from the fourteen unterminated-at-EOF bodies in the corpus"
    );
    assert_eq!(
        body.syntax().text().to_string().trim(),
        "{",
        "the brace is the only thing in it"
    );

    // 2b. emptiness and closure are independent: this one is empty and unterminated,
    // where the corpus's `{ }` is empty and terminated.
    assert_eq!(
        body.elements().count(),
        0,
        "nothing was written inside the brace"
    );

    // 2c. something reported it.
    assert!(
        parse
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.message().contains('}')),
        "the missing brace must be diagnosed: {:?}",
        parse.errors()
    );

    // 3. the neighbour still answers, for the part read before the brace.
    assert_eq!(
        found[0]
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.kind()),
        Some(SyntaxKind::KwPublic),
        "the visibility stands before the damage"
    );
    assert!(
        found[0]
            .declaration()
            .and_then(|declaration| declaration.imported())
            .is_some(),
        "and so does what it imports"
    );
}

const FEATURE_WITH_NOTHING_AFTER_IT: &str =
    include_str!("malformed/namespace-feature-member/feature-with-nothing-after-it.kerml");

/// `namespace-feature-member/feature-with-nothing-after-it.kerml`:
/// `private feature` and then the end of the package. The element slot still answers,
/// because it cannot do otherwise.
///
/// Both slots of `NamespaceFeatureMember` are mandatory (`KerML` 8.2.3.4.1) and all 133
/// in the repository hold exactly one of each, so the shape cannot be wrong. What makes
/// absence unreachable is the parser: `feature_element`
/// (`crates/sv2-syntax/src/parser/feature.rs`) dispatches on each alternative's reserved
/// word and ends in a **total fallback** to `self.feature()`, a `KerML` `Feature`'s keyword
/// being optional. So no input leaves the slot empty or puts an `Error` in it.
///
/// 1. the parse still yields a tree, with the member in it;
/// 2. `element()` answers, and `is_some()` is therefore not evidence that anything usable
///    was written — the `Feature` here has no name, no typing and no terminator. The same
///    trap `Import::declaration` documents, reached a different way: there the node opens
///    before the name is sought, here the dispatch cannot fail to pick an alternative;
/// 3. the neighbour still answers: the prefix beside the damaged element still reports
///    `private`, so a diagnostic anywhere in the member is not reason to distrust every
///    slot in it.
#[test]
fn a_feature_member_always_reports_an_element_however_little_was_written() {
    let parse = trees::parsed(FEATURE_WITH_NOTHING_AFTER_IT, Language::KerMl);
    let root = parse.syntax();

    // 1. one member, with both slots filled.
    let members: Vec<NamespaceFeatureMember> = root
        .descendants()
        .filter_map(NamespaceFeatureMember::cast)
        .collect();
    assert_eq!(members.len(), 1, "the fixture writes one feature member");
    let member = &members[0];

    // 2a. the element answers, and it is a Feature rather than an Error.
    let element = member
        .element()
        .expect("feature_element's dispatch ends in a total fallback, so this never fails");
    assert_eq!(
        element.kind(),
        SyntaxKind::Feature,
        "the fallback reads anything that got this far as a Feature"
    );
    assert_ne!(
        element.kind(),
        SyntaxKind::Error,
        "the element slot never holds an Error, which is why a caller cannot look for one"
    );

    // 2b. and it is a Feature with nothing in it, so presence proves nothing about
    // content. Asserted on the text, which is what the author did not write.
    assert_eq!(
        element.text().to_string().trim(),
        "feature",
        "the keyword alone: no name, no typing, no terminator"
    );

    // 2c. something reported it, and the report is about the declaration rather than the
    // membership -- nothing is wrong with the membership itself.
    assert_eq!(
        parse.errors().len(),
        1,
        "one diagnostic, about the classifier declaration: {:?}",
        parse.errors()
    );

    // 3. the neighbour in the same node still answers correctly.
    let prefix = member
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");
    assert_eq!(
        prefix
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|token| token.text().to_owned())
            .as_deref(),
        Some("private"),
        "`private` is this member's own and the damaged element does not cost it"
    );
}

const LIBRARY_PACKAGE_HEAD_CUT_SHORT: &str =
    include_str!("malformed/non-feature-member/library-package-head-cut-short.kerml");

/// `non-feature-member/library-package-head-cut-short.kerml`: `private standard` with no
/// `library` after it, then a healthy `class C;`. No member is built for the cut-short
/// head, which is the only way this kind can be absent.
///
/// Both slots of `NonFeatureMember` are mandatory (`KerML` 8.2.3.4.1), and the parser
/// cannot open the member without reading its element: `body_element` enters
/// `membership` only when `at_kerml_non_feature_element` or `at_annotating_member`
/// holds, and `kerml_non_feature_element` dispatches on the same list
/// (`crates/sv2-syntax/src/parser/annotation.rs`). So where its sibling
/// `NamespaceFeatureMember` always builds a member, this one either builds a whole one or
/// none, and `recover_statement` (`crates/sv2-syntax/src/parser/recovery.rs`) takes the
/// text into an `Error` beside the members.
///
/// 1. the parse still yields a tree, with both healthy members in it;
/// 2. absence is reported, and it is the member's: no `NonFeatureMember` covers
///    `private standard`, the `Error` that does is a sibling of the members, and one
///    diagnostic spans exactly that `Error`;
/// 3. the neighbours still answer: `RootNamespace` still has the package as its one
///    member, and `class C;` is a member owning a `Class` whose prefix does not claim the
///    orphaned `private`.
#[test]
fn a_cut_short_head_builds_no_member_rather_than_an_empty_one() {
    let parse = trees::parsed(LIBRARY_PACKAGE_HEAD_CUT_SHORT, Language::KerMl);
    let root = parse.syntax();

    // 1. two members: the package at the root and the class in its body.
    let members: Vec<NonFeatureMember> = root
        .descendants()
        .filter_map(NonFeatureMember::cast)
        .collect();
    let elements: Vec<Option<SyntaxKind>> = members
        .iter()
        .map(|member| member.element().map(|element| element.kind()))
        .collect();
    assert_eq!(
        elements,
        [Some(SyntaxKind::Package), Some(SyntaxKind::Class)],
        "the package and `class C;`, and nothing for the cut-short head"
    );

    // 2a. the cut-short head is an Error in the package body, beside the members and
    // inside none of them.
    let errors: Vec<SyntaxNode> = root
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::Error)
        .collect();
    assert_eq!(errors.len(), 1, "one recovery node, for `private standard`");
    let error = &errors[0];
    assert_eq!(
        error.text().to_string().trim(),
        "private standard",
        "recover_statement took the visibility with the word after it"
    );
    assert_eq!(
        error.parent().map(|parent| parent.kind()),
        Some(SyntaxKind::PackageBody),
        "a sibling of the members"
    );
    assert_eq!(
        error
            .ancestors()
            .filter_map(NonFeatureMember::cast)
            .map(|member| member.syntax().clone())
            .collect::<Vec<_>>(),
        [members[0].syntax().clone()],
        "the only member enclosing the damage is the package's, which owns the body"
    );

    // 2b. and something reported it: one diagnostic, over exactly that text.
    let diagnostics = parse.errors();
    assert_eq!(diagnostics.len(), 1, "one diagnostic: {diagnostics:?}");
    assert_eq!(
        diagnostics[0].range(),
        error.text_range(),
        "the diagnostic spans the Error it describes"
    );

    // 3a. the root's neighbour: the package is still its one member.
    let namespace = RootNamespace::cast(root.clone()).expect("the root is a RootNamespace");
    assert_eq!(
        namespace.members().collect::<Vec<_>>(),
        [members[0].syntax().clone()],
        "the damage inside the package does not cost the root its member"
    );

    // 3b. and the member after the damage: its prefix is present, empty, and does not
    // claim the `private` written on the line above it.
    let prefix = members[1]
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");
    assert!(
        prefix.visibility().is_none(),
        "`private` belongs to the Error, not to `class C;`"
    );
}

const PREFIX_METADATA_NAMES_NOTHING: &str =
    include_str!("malformed/package/prefix-metadata-names-nothing.sysml");

/// `package/prefix-metadata-names-nothing.sysml`: a bare `#` in front of `package Inner;`,
/// inside `package Outer`. The `#` is not the inner package's metadata.
///
/// `Package = ( ownedRelationship += PrefixMetadataMember )* PackageDeclaration
/// PackageBody` (`SysML` 8.2.2.5.1). A `#` naming nothing is not a `PrefixMetadataMember`,
/// so `at_package` (`crates/sv2-syntax/src/parser/namespace.rs`) finds no package at it and
/// `recover_statement` (`crates/sv2-syntax/src/parser/recovery.rs`) takes it alone into an
/// `Error` beside the member.
///
/// 1. the parse still yields a tree, with both packages in it;
/// 2. `prefix_metadata()` reports none for `Inner`, and something reported the `#`: one
///    diagnostic, spanning exactly the `Error`, which is a sibling of `Inner`'s member;
/// 3. the neighbours still answer: the `PackageMember` beside the `Error` still owns
///    `Inner`, and `Outer`'s declaration and body are its own.
#[test]
fn a_bare_hash_before_a_package_is_not_its_prefix_metadata() {
    let parse = trees::parsed(PREFIX_METADATA_NAMES_NOTHING, Language::SysMl);
    let root = parse.syntax();

    // 1. two packages, Outer and Inner, in source order.
    let packages: Vec<Package> = root.descendants().filter_map(Package::cast).collect();
    assert_eq!(
        packages
            .iter()
            .map(|package| package.declaration().map(|d| d.syntax().text().to_string()))
            .collect::<Vec<_>>(),
        [
            Some("package Outer".to_owned()),
            Some("package Inner".to_owned())
        ],
        "both packages survive the stray `#`"
    );
    let (outer, inner) = (&packages[0], &packages[1]);

    // 2a. Inner has no prefix metadata: the `#` is not its own.
    assert_eq!(
        inner.prefix_metadata().count(),
        0,
        "a `#` naming nothing is not a PrefixMetadataMember, and is not Inner's"
    );

    // 2b. the `#` is an Error in Outer's body, beside Inner's member, and reported.
    let member = inner
        .syntax()
        .parent()
        .and_then(PackageMember::cast)
        .expect("Inner is owned through a PackageMember");
    let error = the_reported_error_beside(&parse, &member, "#");

    // 3a. the member beside the damage still owns Inner.
    assert_eq!(
        member.element().as_ref(),
        Some(inner.syntax()),
        "PackageMember::element is still the inner package"
    );

    // 3b. and Outer's slots are its own: its body is the one holding the damage.
    assert_eq!(
        error.and_then(|error| error.parent()),
        outer.body().map(|body| body.syntax().clone()),
        "the Error is inside Outer's body, which Outer still reports"
    );
    assert_eq!(
        outer.prefix_metadata().count(),
        0,
        "Outer writes no prefix metadata either"
    );
}

/// The one `Error` in `parse`'s tree: holding `text` and nothing else, standing
/// immediately before `member` as its sibling, and spanned by the one diagnostic.
fn the_reported_error_beside(
    parse: &sv2_syntax::Parse,
    member: &PackageMember,
    text: &str,
) -> Option<SyntaxNode> {
    let errors: Vec<SyntaxNode> = parse
        .syntax()
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::Error)
        .collect();
    assert_eq!(
        errors
            .iter()
            .map(|error| error.text().to_string())
            .collect::<Vec<_>>(),
        [text],
        "one recovery node, holding {text:?} alone"
    );
    let error = errors.first().cloned();
    assert_eq!(
        error.as_ref().and_then(SyntaxNode::next_sibling).as_ref(),
        Some(member.syntax()),
        "the Error stands immediately before the member, as its sibling"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        error.iter().map(SyntaxNode::text_range).collect::<Vec<_>>(),
        "one diagnostic, spanning exactly the Error it describes: {:?}",
        parse.errors()
    );
    error
}

const PREFIX_METADATA_BEFORE_LIBRARY: &str =
    include_str!("malformed/library-package/prefix-metadata-before-library.sysml");

/// `library-package/prefix-metadata-before-library.sysml`: `#Approved` written before
/// `library` in `#Approved library package Inner;`, inside `package Outer`. The metadata is
/// not the library package's.
///
/// `LibraryPackage = ( isStandard ?= 'standard' ) 'library' ( ownedRelationship +=
/// PrefixMetadataMember )* PackageDeclaration PackageBody` (`SysML` 8.2.2.5.1, with
/// `'standard'` optional by deviation `LibraryPackage`): the metadata's place is after
/// `library`. `at_library_package` and `at_package`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) find no member at the `#`, and
/// `recover_statement` (`crates/sv2-syntax/src/parser/recovery.rs`) takes `#Approved` into
/// an `Error`, stopping at the member keyword `library`.
///
/// 1. the parse still yields a tree, with the library package in it;
/// 2. `prefix_metadata()` reports none for `Inner`, which is not standard either, and
///    something reported `#Approved`: one diagnostic, spanning exactly the `Error`, which
///    is a sibling of `Inner`'s member;
/// 3. the neighbours still answer: the `PackageMember` beside the `Error` still owns
///    `Inner`, and the `Package` `Outer` holds the damage in the body it reports.
#[test]
fn metadata_written_before_library_is_not_the_library_packages() {
    let parse = trees::parsed(PREFIX_METADATA_BEFORE_LIBRARY, Language::SysMl);
    let root = parse.syntax();

    // 1. one library package, Inner, inside the one package, Outer.
    let libraries: Vec<LibraryPackage> = root
        .descendants()
        .filter_map(LibraryPackage::cast)
        .collect();
    assert_eq!(
        libraries
            .iter()
            .map(|library| library.declaration().map(|d| d.syntax().text().to_string()))
            .collect::<Vec<_>>(),
        [Some("package Inner".to_owned())],
        "the library package survives the misplaced metadata"
    );
    let inner = &libraries[0];

    // 2a. Inner has no prefix metadata, and is not standard: neither was written in its
    // production's places.
    assert_eq!(
        inner.prefix_metadata().count(),
        0,
        "metadata before `library` is not a PrefixMetadataMember of Inner"
    );
    assert!(!inner.is_standard(), "Inner writes no `standard`");

    // 2b. `#Approved` is an Error beside Inner's member, and reported.
    let member = inner
        .syntax()
        .parent()
        .and_then(PackageMember::cast)
        .expect("Inner is owned through a PackageMember");
    let error = the_reported_error_beside(&parse, &member, "#Approved");

    // 3a. the member beside the damage still owns Inner.
    assert_eq!(
        member.element().as_ref(),
        Some(inner.syntax()),
        "PackageMember::element is still the library package"
    );

    // 3b. and Outer's body is the one holding the damage.
    let outer = root
        .descendants()
        .find_map(Package::cast)
        .expect("Outer is a Package");
    assert_eq!(
        outer
            .declaration()
            .map(|d| d.syntax().text().to_string())
            .as_deref(),
        Some("package Outer"),
        "Outer is still its own package"
    );
    assert_eq!(
        error.and_then(|error| error.parent()),
        outer.body().map(|body| body.syntax().clone()),
        "the Error is inside Outer's body, which Outer still reports"
    );
}

const RECURSIVE_NAMES_NOTHING: &str =
    include_str!("malformed/membership-import/recursive-names-nothing.sysml");

/// `membership-import/recursive-names-nothing.sysml`: `public import ::**;`, the recursive
/// suffix written and the name left out.
///
/// `MembershipImport = importedMembership = [QualifiedName] ( '::' isRecursive ?= '**' )?`
/// (`KerML` 8.2.3.4.2, `SysML` 8.2.2.5.1). `qualified_name`
/// (`crates/sv2-syntax/src/parser/import.rs`) opens its node before seeking a name, and
/// `expect_name` (`crates/sv2-syntax/src/parser/recovery.rs`) reports the `::` it finds
/// instead without consuming it, so the name closes empty and `import_suffix` takes the
/// `::**` as the suffix.
///
/// 1. the parse still yields a tree, with one membership import in it;
/// 2. `name()` is present and names nothing — no segments — and something reported it:
///    one diagnostic, at the `::` where the name should be;
/// 3. the neighbours still answer: `is_recursive()` reports the `**` that was written,
///    independently of the name, and the `Import` still holds this declaration, its
///    `public` and its `;` body.
#[test]
fn a_recursive_import_of_nothing_reports_an_empty_name_and_its_recursion() {
    let parse = trees::parsed(RECURSIVE_NAMES_NOTHING, Language::SysMl);
    let root = parse.syntax();

    // 1. one membership import.
    let memberships: Vec<MembershipImport> = root
        .descendants()
        .filter_map(MembershipImport::cast)
        .collect();
    assert_eq!(memberships.len(), 1, "the fixture writes one import");
    let membership = &memberships[0];

    // 2a. the name is there, and names nothing.
    let name = membership
        .name()
        .expect("qualified_name opens its node before it seeks a name");
    assert_eq!(
        name.segments().count(),
        0,
        "no name is written, so the QualifiedName has no segments"
    );
    assert_eq!(
        name.syntax().text_range().len(),
        0.into(),
        "and it spans nothing: the `::` is the suffix's, not the name's"
    );

    // 2b. and that was reported, at the `::`.
    let separator = membership
        .syntax()
        .children_with_tokens()
        .filter_map(sv2_syntax::SyntaxElement::into_token)
        .find(|token| token.kind() == SyntaxKind::ColonColon)
        .expect("the suffix's `::` is the import's own token");
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [separator.text_range()],
        "one diagnostic, at the `::` found where a name was expected: {:?}",
        parse.errors()
    );

    // 3a. the recursion is still the import's: the two slots answer independently.
    assert!(
        membership.is_recursive(),
        "the `**` is written, so isRecursive is set whether or not a name is"
    );

    // 3b. and the Import above still answers.
    assert_the_import_still_wraps(&root, membership);
}

/// The one `Import` of the `recursive-names-nothing` tree still wraps `membership` in its
/// declaration, and still reports its `public` and its `;` body.
fn assert_the_import_still_wraps(root: &SyntaxNode, membership: &MembershipImport) {
    let found = imports(root);
    assert_eq!(
        found
            .iter()
            .map(|import| import.syntax().text().to_string())
            .collect::<Vec<_>>(),
        ["public import ::**;"],
        "one import"
    );
    let Some(import) = found.first() else {
        return;
    };
    assert_eq!(
        import
            .declaration()
            .and_then(|declaration| declaration.imported())
            .as_ref(),
        Some(membership.syntax()),
        "the Import's declaration still wraps this membership import"
    );
    assert_eq!(
        import
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|keyword| keyword.kind()),
        Some(SyntaxKind::KwPublic),
        "the visibility is still `public`"
    );
    assert_eq!(
        import
            .body()
            .map(|body| body.syntax().text().to_string())
            .as_deref(),
        Some(";"),
        "and the body is still the `;`"
    );
}

const RECURSIVE_SUFFIX_UNFINISHED: &str =
    include_str!("malformed/namespace-import/recursive-suffix-unfinished.sysml");

/// `namespace-import/recursive-suffix-unfinished.sysml`: `public import A::*::;`, the
/// recursive suffix opened with its `::` and never given its `**`.
///
/// `NamespaceImport = importedNamespace = [QualifiedName] '::' '*' ( '::' isRecursive ?=
/// '**' )?` (`KerML` 8.2.3.4.2, `SysML` 8.2.2.5.1). `recursive_suffix`
/// (`crates/sv2-syntax/src/parser/import.rs`) takes the second `::` and `expect`s a `**`.
/// It reports the `;` it finds instead and consumes nothing, so the node keeps the
/// dangling `::` as its own token.
///
/// 1. the parse still yields a tree, holding one namespace import of the first
///    alternative;
/// 2. `is_recursive()` reports absence rather than guessing from the second `::`, and
///    something reported it: one diagnostic, at the `;` where the `**` should be;
/// 3. the neighbours still answer: `name()` is still `A`, and the `Import` still holds
///    this declaration, its `public` and its `;` body.
#[test]
fn an_unfinished_recursive_suffix_is_reported_and_does_not_make_the_import_recursive() {
    let parse = trees::parsed(RECURSIVE_SUFFIX_UNFINISHED, Language::SysMl);
    let root = parse.syntax();

    // 1. one namespace import, of the first alternative.
    let namespaces: Vec<NamespaceImport> = root
        .descendants()
        .filter_map(NamespaceImport::cast)
        .collect();
    assert_eq!(namespaces.len(), 1, "the fixture writes one import");
    let namespace = &namespaces[0];
    assert!(
        namespace.filter_package().is_none(),
        "no `[` is written, so this is not the FilterPackage alternative"
    );

    // 2a. the second `::` is there, and the import is not recursive.
    let separators = namespace
        .syntax()
        .children_with_tokens()
        .filter_map(sv2_syntax::SyntaxElement::into_token)
        .filter(|token| token.kind() == SyntaxKind::ColonColon)
        .count();
    assert_eq!(separators, 2, "`::*` and then the suffix's dangling `::`");
    assert!(
        !namespace.is_recursive(),
        "no `**` is written, so isRecursive is not set, whatever `::` precedes it"
    );

    // 2b. and that was reported, at the `;` where the `**` should be.
    let semicolon = root
        .descendants_with_tokens()
        .filter_map(sv2_syntax::SyntaxElement::into_token)
        .find(|token| token.kind() == SyntaxKind::Semicolon)
        .expect("the import's `;` body is written");
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [semicolon.text_range()],
        "one diagnostic, at the `;` found where a `**` was expected: {:?}",
        parse.errors()
    );

    // 3a. the name is untouched by the broken suffix.
    assert_eq!(
        namespace.name().map(|name| name
            .segments()
            .map(|t| t.text().to_owned())
            .collect::<Vec<_>>()),
        Some(vec!["A".to_owned()]),
        "the namespace named is still `A`"
    );

    // 3b. and the Import above still answers.
    assert_the_import_still_wraps_namespace(&root, namespace);
}

/// The one `Import` of the `recursive-suffix-unfinished` tree still wraps `namespace` in
/// its declaration, and still reports its `public` and its `;` body.
fn assert_the_import_still_wraps_namespace(root: &SyntaxNode, namespace: &NamespaceImport) {
    let found = imports(root);
    assert_eq!(
        found
            .iter()
            .map(|import| import.syntax().text().to_string())
            .collect::<Vec<_>>(),
        ["public import A::*::;"],
        "one import"
    );
    let Some(import) = found.first() else {
        return;
    };
    assert_eq!(
        import
            .declaration()
            .and_then(|declaration| declaration.imported())
            .as_ref(),
        Some(namespace.syntax()),
        "the Import's declaration still wraps this namespace import"
    );
    assert_eq!(
        import
            .visibility()
            .and_then(|visibility| visibility.keyword())
            .map(|keyword| keyword.kind()),
        Some(SyntaxKind::KwPublic),
        "the visibility is still `public`"
    );
    assert_eq!(
        import
            .body()
            .map(|body| body.syntax().text().to_string())
            .as_deref(),
        Some(";"),
        "and the body is still the `;`"
    );
}

const DOCUMENTATION_BODY_MISSING: &str =
    include_str!("malformed/owned-annotation/documentation-body-missing.sysml");

/// `owned-annotation/documentation-body-missing.sysml`: `alias A for B { doc }`, an
/// annotation begun inside a relationship body and its element cut short.
///
/// `OwnedAnnotation : Annotation = ownedRelatedElement += AnnotatingElement` (`SysML`
/// 8.2.2.4.1), and a `Documentation` ends in a `REGULAR_COMMENT` body (8.2.2.4.2).
/// `documentation` (`crates/sv2-syntax/src/parser/annotation.rs`) `expect`s the body,
/// reports the `}` it finds instead and consumes nothing, so `owned_annotation` closes
/// around a `Documentation` with no body and `owned_annotations` takes the `}`.
///
/// 1. the parse still yields a tree, holding one owned annotation;
/// 2. `element()` reports what was written, the `Documentation`, rather than hiding a
///    damaged element as absent; the damage is the element's own body, and something
///    reported it: one diagnostic, at the `}` where the body should be;
/// 3. the neighbours still answer: the body's `elements()` is this annotation and its
///    terminator the `}`, and the alias still names `A` and targets `B`.
#[test]
fn an_annotation_whose_documentation_has_no_body_still_owns_the_documentation() {
    let parse = trees::parsed(DOCUMENTATION_BODY_MISSING, Language::SysMl);
    let root = parse.syntax();

    // 1. one owned annotation.
    let annotations: Vec<OwnedAnnotation> = root
        .descendants()
        .filter_map(OwnedAnnotation::cast)
        .collect();
    assert_eq!(annotations.len(), 1, "the fixture writes one annotation");
    let annotation = &annotations[0];

    // 2a. the element is the Documentation written, with its body missing.
    let element = annotation
        .element()
        .expect("owned_annotation is reached only where an annotating element starts");
    assert_eq!(
        element.kind(),
        SyntaxKind::Documentation,
        "`doc` was written"
    );
    assert!(
        element
            .children_with_tokens()
            .all(|child| child.kind() != SyntaxKind::RegularComment),
        "and no `/* ... */` body follows it"
    );

    // 2b. and that was reported, at the `}` where the body should be.
    let close = root
        .descendants()
        .find_map(RelationshipBody::cast)
        .and_then(|body| body.terminator())
        .expect("the alias body's `}` is written");
    assert_eq!(
        close.kind(),
        SyntaxKind::RBrace,
        "the body closes with `}}`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [close.text_range()],
        "one diagnostic, at the `}}` found where a body was expected: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer.
    assert_the_alias_still_owns(&root, annotation);
}

/// The one `AliasMember` of the `documentation-body-missing` tree still names `A`,
/// targets `B`, and owns `annotation` as its body's only element.
fn assert_the_alias_still_owns(root: &SyntaxNode, annotation: &OwnedAnnotation) {
    let aliases: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();
    assert_eq!(aliases.len(), 1, "one alias");
    let Some(alias) = aliases.first() else {
        return;
    };
    assert_eq!(
        alias.name().map(|token| token.text().to_owned()).as_deref(),
        Some("A"),
        "the alias still names `A`"
    );
    assert_eq!(
        alias
            .target()
            .map(|target| target.syntax().text().to_string())
            .as_deref(),
        Some("B"),
        "and still targets `B`"
    );
    assert_eq!(
        alias
            .body()
            .map(|body| body.elements().collect::<Vec<_>>())
            .unwrap_or_default(),
        [annotation.syntax().clone()],
        "and its body's only element is this annotation"
    );
}

const INDIVIDUAL_BEFORE_BASIC_PREFIX: &str =
    include_str!("malformed/occurrence-definition-prefix/individual-before-basic-prefix.sysml");

/// `occurrence-definition-prefix/individual-before-basic-prefix.sysml`: `individual
/// abstract part def X;`, two of the prefix's slots written out of order.
///
/// `OccurrenceDefinitionPrefix = BasicDefinitionPrefix? ( isIndividual ?= 'individual'
/// ownedRelationship += EmptyMultiplicityMember )? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.9.1). No member starts at `individual abstract`, so `body_element`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) falls through to `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`), which takes `individual` into an `Error`
/// and stops at `abstract`, a keyword that begins a member.
///
/// 1. the parse still yields a tree, holding one prefix;
/// 2. the prefix reports absence of `individual`, and so of the multiplicity written with
///    it, rather than claiming a keyword outside it, and something reported it: one
///    diagnostic, on the `individual`;
/// 3. the neighbours still answer: `basic_prefix()` is still `abstract`, and the package
///    body holds the `Error` and then one member owning the `PartDefinition`.
#[test]
fn an_individual_written_before_the_basic_prefix_is_not_the_prefixs() {
    let parse = trees::parsed(INDIVIDUAL_BEFORE_BASIC_PREFIX, Language::SysMl);
    let root = parse.syntax();

    // 1. one prefix.
    let prefixes: Vec<OccurrenceDefinitionPrefix> = root
        .descendants()
        .filter_map(OccurrenceDefinitionPrefix::cast)
        .collect();
    assert_eq!(prefixes.len(), 1, "the fixture writes one definition");
    let prefix = &prefixes[0];

    // 2a. not individual, and so no empty multiplicity.
    assert!(
        !prefix.is_individual(),
        "the `individual` is written outside the prefix, so the prefix is not individual"
    );
    assert!(
        prefix.multiplicity().is_none(),
        "the EmptyMultiplicityMember comes with `individual`, and there is none here"
    );

    // 2b. and that was reported, on the `individual`.
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement wraps what it takes in an Error");
    assert_eq!(
        error.text().to_string(),
        "individual",
        "the Error holds the one word"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [error.text_range()],
        "one diagnostic, on the `individual`: {:?}",
        parse.errors()
    );

    // 3a. the basic prefix is untouched.
    assert_eq!(
        prefix
            .basic_prefix()
            .map(|basic| basic.syntax().text().to_string())
            .as_deref(),
        Some("abstract"),
        "the prefix still reads `abstract`"
    );

    // 3b. and the package body still holds the Error, then the member.
    assert_the_body_holds_the_error_then_the_member(&root, prefix);
}

/// The one `Package` of the `individual-before-basic-prefix` tree holds the `Error` and
/// then one `PackageMember`, whose element is the `PartDefinition` that owns `prefix`.
fn assert_the_body_holds_the_error_then_the_member(
    root: &SyntaxNode,
    prefix: &OccurrenceDefinitionPrefix,
) {
    let body = root
        .descendants()
        .find_map(Package::cast)
        .and_then(|package| package.body());
    assert!(body.is_some(), "package P has a body");
    let Some(body) = body else {
        return;
    };
    assert_eq!(
        body.members().map(|child| child.kind()).collect::<Vec<_>>(),
        [SyntaxKind::Error, SyntaxKind::PackageMember],
        "the Error beside the member, not inside it"
    );
    let element = body
        .members()
        .find_map(PackageMember::cast)
        .and_then(|member| member.element());
    assert_eq!(
        element.as_ref().map(SyntaxNode::kind),
        Some(SyntaxKind::PartDefinition),
        "the member still owns the PartDefinition"
    );
    assert_eq!(
        prefix.syntax().parent(),
        element,
        "and the prefix is that definition's"
    );
}

const INDIVIDUAL_HAS_NO_SLOT: &str =
    include_str!("malformed/definition-prefix/individual-has-no-slot.sysml");

/// `definition-prefix/individual-has-no-slot.sysml`: `individual attribute def A;`, a word
/// written for a slot the prefix does not have.
///
/// `DefinitionPrefix = BasicDefinitionPrefix? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.6.1) has no `individual`, which only an `OccurrenceDefinitionPrefix` takes
/// (8.2.2.9.1). No member starts at `individual attribute`, so `body_element`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) falls through to `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`), which takes `individual` into an `Error`
/// and stops at `attribute`, a keyword that begins a member.
///
/// 1. the parse still yields a tree, holding one prefix;
/// 2. the prefix reports absence in both slots, at zero width, and something reported
///    the word: one diagnostic, on the `individual`;
/// 3. the neighbours still answer: the package body holds the `Error` and then one member
///    owning the `AttributeDefinition`, whose prefix this is.
#[test]
fn an_individual_has_no_slot_in_a_definition_prefix() {
    let parse = trees::parsed(INDIVIDUAL_HAS_NO_SLOT, Language::SysMl);
    let root = parse.syntax();

    // 1. one prefix.
    let prefixes: Vec<DefinitionPrefix> = root
        .descendants()
        .filter_map(DefinitionPrefix::cast)
        .collect();
    assert_eq!(prefixes.len(), 1, "the fixture writes one definition");
    let prefix = &prefixes[0];

    // 2a. absent in both slots, and zero width.
    assert!(
        prefix.basic_prefix().is_none(),
        "no `abstract` or `variation` is written"
    );
    assert_eq!(prefix.extension_keywords().count(), 0, "no `#X` is written");
    assert!(
        prefix.syntax().text_range().is_empty(),
        "and the prefix spans nothing: the `individual` is not inside it"
    );

    // 2b. and the word was reported.
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement wraps what it takes in an Error");
    assert_eq!(
        error.text().to_string(),
        "individual",
        "the Error holds the one word"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [error.text_range()],
        "one diagnostic, on the `individual`: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer.
    assert_the_body_holds_the_error_then_the_attribute(&root, prefix);
}

/// The one `Package` of the `individual-has-no-slot` tree holds the `Error` and then one
/// `PackageMember`, whose element is the `AttributeDefinition` that owns `prefix`.
fn assert_the_body_holds_the_error_then_the_attribute(
    root: &SyntaxNode,
    prefix: &DefinitionPrefix,
) {
    let body = root
        .descendants()
        .find_map(Package::cast)
        .and_then(|package| package.body());
    assert!(body.is_some(), "package P has a body");
    let Some(body) = body else {
        return;
    };
    assert_eq!(
        body.members().map(|child| child.kind()).collect::<Vec<_>>(),
        [SyntaxKind::Error, SyntaxKind::PackageMember],
        "the Error beside the member, not inside it"
    );
    let element = body
        .members()
        .find_map(PackageMember::cast)
        .and_then(|member| member.element());
    assert_eq!(
        element.as_ref().map(SyntaxNode::kind),
        Some(SyntaxKind::AttributeDefinition),
        "the member still owns the AttributeDefinition"
    );
    assert_eq!(
        prefix.syntax().parent(),
        element,
        "and the prefix is that definition's"
    );
}

const BODY_MISSING_BEFORE_NEXT_MEMBER: &str =
    include_str!("malformed/definition/body-missing-before-next-member.sysml");

/// `definition/body-missing-before-next-member.sysml`: `part def A` with no body, and then
/// `part def B;`.
///
/// `Definition = DefinitionDeclaration DefinitionBody` and `DefinitionBody = ';' | '{'
/// DefinitionBodyItem* '}'` (`SysML` 8.2.2.6.1). `definition_body`
/// (`crates/sv2-syntax/src/parser/definition.rs`) opens its node before it looks for `;`
/// or `{`, finds neither, and reports the `part` it finds instead without consuming it.
///
/// 1. the parse still yields a tree, holding two definitions;
/// 2. A's `body()` is present and empty, and something reported it: one diagnostic, on
///    the `part` where A's body should be;
/// 3. the neighbours still answer: A's declaration still names A, and B is whole, its
///    declaration naming B and its body the `;`.
#[test]
fn a_definition_with_no_body_keeps_an_empty_one_and_the_next_member_survives() {
    let parse = trees::parsed(BODY_MISSING_BEFORE_NEXT_MEMBER, Language::SysMl);
    let root = parse.syntax();

    // 1. two definitions.
    let definitions: Vec<Definition> = root.descendants().filter_map(Definition::cast).collect();
    assert_eq!(definitions.len(), 2, "the fixture writes A and B");
    let (a, b) = (&definitions[0], &definitions[1]);

    // 2a. A's body is there, and holds nothing.
    let body = a
        .body()
        .expect("definition_body opens its node before it looks for `;` or `{`");
    assert!(
        body.text_range().is_empty(),
        "A writes no body, so its DefinitionBody spans nothing"
    );

    // 2b. and that was reported, on B's `part`. Found in preorder rather than by rowan's
    // `first_token()`, which descends into the first child, B's zero-width prefix, and so
    // finds nothing.
    let part = b
        .syntax()
        .parent()
        .and_then(|definition| {
            definition
                .descendants_with_tokens()
                .find_map(sv2_syntax::SyntaxElement::into_token)
        })
        .expect("B's PartDefinition holds a token");
    assert_eq!(part.text(), "part", "B's definition opens with `part`");
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [part.text_range()],
        "one diagnostic, on the `part` found where A's body should be: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer.
    let read = |definition: &Definition| {
        (
            definition
                .declaration()
                .map(|d| d.syntax().text().to_string()),
            definition.body().map(|b| b.text().to_string()),
        )
    };
    assert_eq!(
        (read(a), read(b)),
        (
            (Some("A".to_owned()), Some(String::new())),
            (Some("B".to_owned()), Some(";".to_owned()))
        ),
        "A still declares A; B is whole, declaring B with its `;`"
    );
}

/// The first token of the `Error` the package body holds, where the stray text begins.
fn first_error_token(root: &SyntaxNode) -> Option<SyntaxToken> {
    root.descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .and_then(|error| error.first_token())
}

/// The malformed case every production `simple_definition` builds shares:
/// `<keyword> def def A;`, then `<keyword> def B;`, in `source`.
///
/// `<prefix> '<keyword>' 'def' Definition` (`SysML` 8.2.2.7, 8.2.2.9.1, 8.2.2.11).
/// `simple_definition` (`crates/sv2-syntax/src/parser/definition.rs`) takes the first
/// `def`; `definition_body` reports the second, and `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`) puts it in an `Error` beside the member.
///
/// 1. the parse still yields a tree, holding two instances;
/// 2. the first owns one `def`, the first, its definition spans nothing, and one
///    diagnostic, on the second `def`, reported it;
/// 3. the neighbours still answer: the first's `Definition` declares nothing, and B is
///    whole.
#[expect(
    clippy::expect_used,
    reason = "test support only: the fixture is the test's, and an expectation it fails is \
              the test failing"
)]
fn def_written_twice(production: &simple_definitions::Production, source: &str) {
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();
    let keyword = production.keyword_text;

    // 1. two instances.
    let read = simple_definitions::every(production, &root);
    assert_eq!(read.len(), 2, "the fixture writes two `{keyword} def`s");
    let first = read.first().expect("two, so a first");

    // 2a. the first owns exactly one `def`, the first one written.
    let written = source
        .find(&format!("\t{keyword} def def"))
        .expect("the fixture writes `<keyword> def def`, tab-indented, below its header");
    let first_def = u32::try_from(written + 1 + keyword.len() + 1).expect("the fixture is small");
    assert_eq!(
        first
            .def_keyword
            .as_ref()
            .map(|token| u32::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `{keyword}`"
    );
    assert_eq!(
        first.syntax.text().to_string(),
        format!("{keyword} def "),
        "the first {:?} holds the keywords, and the space `definition` eats before it opens \
         an empty Definition, and nothing after them",
        production.node
    );

    // 2b. the second `def` is the Error's, `def ` (four bytes) after the first, and that
    // was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), u32::from(stray.text_range().start())),
        ("def", first_def + 4),
        "the Error opens with the second `def`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [stray.text_range()],
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbours still answer.
    assert_eq!(
        read.iter()
            .map(simple_definitions::summary)
            .collect::<Vec<_>>(),
        [
            (
                Some(keyword.to_owned()),
                Some("def".to_owned()),
                Some((String::new(), String::new()))
            ),
            simple_definitions::whole(production, "B"),
        ],
        "the first's Definition declares nothing and has no body; B is whole"
    );
}

/// The other malformed case every production `simple_definition` builds shares:
/// `<keyword> A def B;`, then `<keyword> def C;`, in `source`.
///
/// `<prefix> '<keyword>' 'def' Definition`, and the usage the same keyword opens, which
/// writes no `def` (`SysML` 8.2.2.7, 8.2.2.9.1, 8.2.2.11). `at_simple_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) begins a definition only on the keyword
/// followed by `def`, so `<keyword> A` is the usage and no definition is begun.
///
/// 1. the parse still yields a tree, holding one instance, C's;
/// 2. A is no instance at all, and one diagnostic, on the `def`, reported it;
/// 3. the neighbours still answer: the first member's element is the usage, and C is
///    whole.
#[expect(
    clippy::expect_used,
    reason = "test support only: the fixture is the test's, and an expectation it fails is \
              the test failing"
)]
fn def_missing(production: &simple_definitions::Production, source: &str) {
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();
    let keyword = production.keyword_text;

    // 1 and 2a. one instance, and it is C's.
    assert_eq!(
        simple_definitions::every(production, &root)
            .iter()
            .map(simple_definitions::summary)
            .collect::<Vec<_>>(),
        [simple_definitions::whole(production, "C")],
        "only C writes `{keyword} def`, so only C is a {:?}",
        production.node
    );

    // 2b. reported, once, on the `def` A's keyword was not followed by.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    let written = source
        .find(&format!("\t{keyword} A def"))
        .expect("the fixture writes `<keyword> A def`, tab-indented, below its header");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", written + 1 + keyword.len() + " A ".len()),
        "the Error opens with the misplaced `def`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [stray.text_range()],
        "one diagnostic, on the misplaced `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the first member holds the usage, not a half-built definition.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [SyntaxKind::Package, production.usage, production.node],
        "the package, then A as a usage, then C"
    );
}

/// `part-definition/def-written-twice.sysml`: `part def def A;`, then `part def B;`.
/// [`def_written_twice`] states what it pins and where the outcome comes from.
#[test]
fn a_part_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::PART,
        include_str!("malformed/part-definition/def-written-twice.sysml"),
    );
}

/// `part-definition/def-missing.sysml`: `part A def B;`, then `part def C;`.
/// [`def_missing`] states what it pins and where the outcome comes from.
#[test]
fn a_part_with_no_def_after_it_begins_no_part_definition() {
    def_missing(
        &simple_definitions::PART,
        include_str!("malformed/part-definition/def-missing.sysml"),
    );
}

/// `attribute-definition/def-written-twice.sysml`: `attribute def def A;`, then
/// `attribute def B;`. [`def_written_twice`] states what it pins.
#[test]
fn an_attribute_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::ATTRIBUTE,
        include_str!("malformed/attribute-definition/def-written-twice.sysml"),
    );
}

/// `attribute-definition/def-missing.sysml`: `attribute A def B;`, then `attribute def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn an_attribute_with_no_def_after_it_begins_no_attribute_definition() {
    def_missing(
        &simple_definitions::ATTRIBUTE,
        include_str!("malformed/attribute-definition/def-missing.sysml"),
    );
}

/// `occurrence-definition/def-written-twice.sysml`: `occurrence def def A;`, then
/// `occurrence def B;`. [`def_written_twice`] states what it pins.
#[test]
fn an_occurrence_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::OCCURRENCE,
        include_str!("malformed/occurrence-definition/def-written-twice.sysml"),
    );
}

/// `occurrence-definition/def-missing.sysml`: `occurrence A def B;`, then `occurrence def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn an_occurrence_with_no_def_after_it_begins_no_occurrence_definition() {
    def_missing(
        &simple_definitions::OCCURRENCE,
        include_str!("malformed/occurrence-definition/def-missing.sysml"),
    );
}

/// `item-definition/def-written-twice.sysml`: `item def def A;`, then `item def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn an_item_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::ITEM,
        include_str!("malformed/item-definition/def-written-twice.sysml"),
    );
}

/// `item-definition/def-missing.sysml`: `item A def B;`, then `item def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn an_item_with_no_def_after_it_begins_no_item_definition() {
    def_missing(
        &simple_definitions::ITEM,
        include_str!("malformed/item-definition/def-missing.sysml"),
    );
}

/// `connection-definition/def-written-twice.sysml`: `connection def def A;`, then
/// `connection def B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_connection_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::CONNECTION,
        include_str!("malformed/connection-definition/def-written-twice.sysml"),
    );
}

/// `connection-definition/def-missing.sysml`: `connection A def B;`, then `connection def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn a_connection_with_no_def_after_it_begins_no_connection_definition() {
    def_missing(
        &simple_definitions::CONNECTION,
        include_str!("malformed/connection-definition/def-missing.sysml"),
    );
}

/// `flow-definition/def-written-twice.sysml`: `flow def def A;`, then `flow def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn a_flow_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::FLOW,
        include_str!("malformed/flow-definition/def-written-twice.sysml"),
    );
}

/// `flow-definition/def-missing.sysml`: `flow A def B;`, then `flow def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_flow_with_no_def_after_it_begins_no_flow_definition() {
    def_missing(
        &simple_definitions::FLOW,
        include_str!("malformed/flow-definition/def-missing.sysml"),
    );
}

/// `allocation-definition/def-written-twice.sysml`: `allocation def def A;`, then
/// `allocation def B;`. [`def_written_twice`] states what it pins.
#[test]
fn an_allocation_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::ALLOCATION,
        include_str!("malformed/allocation-definition/def-written-twice.sysml"),
    );
}

/// `allocation-definition/def-missing.sysml`: `allocation A def B;`, then `allocation def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn an_allocation_with_no_def_after_it_begins_no_allocation_definition() {
    def_missing(
        &simple_definitions::ALLOCATION,
        include_str!("malformed/allocation-definition/def-missing.sysml"),
    );
}

/// `rendering-definition/def-written-twice.sysml`: `rendering def def A;`, then `rendering
/// def B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_rendering_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::RENDERING,
        include_str!("malformed/rendering-definition/def-written-twice.sysml"),
    );
}

/// `rendering-definition/def-missing.sysml`: `rendering A def B;`, then `rendering def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_rendering_with_no_def_after_it_begins_no_rendering_definition() {
    def_missing(
        &simple_definitions::RENDERING,
        include_str!("malformed/rendering-definition/def-missing.sysml"),
    );
}

/// `port-definition/def-written-twice.sysml`: `port def def A;`, then `port def B;`.
/// [`def_written_twice`] states what it pins; `port_definition` builds the definition, and
/// recovers as `simple_definition` does.
#[test]
fn a_port_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::PORT,
        include_str!("malformed/port-definition/def-written-twice.sysml"),
    );
}

/// `port-definition/def-missing.sysml`: `port A def B;`, then `port def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_port_with_no_def_after_it_begins_no_port_definition() {
    def_missing(
        &simple_definitions::PORT,
        include_str!("malformed/port-definition/def-missing.sysml"),
    );
}

/// `requirement-definition/def-written-twice.sysml`: `requirement def def A;`, then
/// `requirement def B;`. [`def_written_twice`] states what it pins; `requirement_definition`
/// builds the definition, with no `Definition` node, and recovers as `simple_definition`
/// does.
#[test]
fn a_requirement_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::REQUIREMENT,
        include_str!("malformed/requirement-definition/def-written-twice.sysml"),
    );
}

/// `requirement-definition/def-missing.sysml`: `requirement A def B;`, then `requirement
/// def C;`. [`def_missing`] states what it pins.
#[test]
fn a_requirement_with_no_def_after_it_begins_no_requirement_definition() {
    def_missing(
        &simple_definitions::REQUIREMENT,
        include_str!("malformed/requirement-definition/def-missing.sysml"),
    );
}

/// `concern-definition/def-written-twice.sysml`: `concern def def A;`, then `concern def
/// B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_concern_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::CONCERN,
        include_str!("malformed/concern-definition/def-written-twice.sysml"),
    );
}

/// `concern-definition/def-missing.sysml`: `concern A def B;`, then `concern def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_concern_with_no_def_after_it_begins_no_concern_definition() {
    def_missing(
        &simple_definitions::CONCERN,
        include_str!("malformed/concern-definition/def-missing.sysml"),
    );
}

/// `view-definition/def-written-twice.sysml`: `view def def A;`, then `view def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn a_view_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::VIEW,
        include_str!("malformed/view-definition/def-written-twice.sysml"),
    );
}

/// `view-definition/def-missing.sysml`: `view A def B;`, then `view def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_view_with_no_def_after_it_begins_no_view_definition() {
    def_missing(
        &simple_definitions::VIEW,
        include_str!("malformed/view-definition/def-missing.sysml"),
    );
}

/// `viewpoint-definition/def-written-twice.sysml`: `viewpoint def def A;`, then `viewpoint
/// def B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_viewpoint_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::VIEWPOINT,
        include_str!("malformed/viewpoint-definition/def-written-twice.sysml"),
    );
}

/// `viewpoint-definition/def-missing.sysml`: `viewpoint A def B;`, then `viewpoint def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_viewpoint_with_no_def_after_it_begins_no_viewpoint_definition() {
    def_missing(
        &simple_definitions::VIEWPOINT,
        include_str!("malformed/viewpoint-definition/def-missing.sysml"),
    );
}

/// `constraint-definition/def-written-twice.sysml`: `constraint def def A;`, then
/// `constraint def B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_constraint_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::CONSTRAINT,
        include_str!("malformed/constraint-definition/def-written-twice.sysml"),
    );
}

/// `constraint-definition/def-missing.sysml`: `constraint A def B;`, then `constraint def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn a_constraint_with_no_def_after_it_begins_no_constraint_definition() {
    def_missing(
        &simple_definitions::CONSTRAINT,
        include_str!("malformed/constraint-definition/def-missing.sysml"),
    );
}

/// `calculation-definition/def-written-twice.sysml`: `calc def def A;`, then `calc def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn a_calculation_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::CALCULATION,
        include_str!("malformed/calculation-definition/def-written-twice.sysml"),
    );
}

/// `calculation-definition/def-missing.sysml`: `calc A def B;`, then `calc def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_calc_with_no_def_after_it_begins_no_calculation_definition() {
    def_missing(
        &simple_definitions::CALCULATION,
        include_str!("malformed/calculation-definition/def-missing.sysml"),
    );
}

/// `action-definition/def-written-twice.sysml`: `action def def A;`, then `action def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn an_action_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::ACTION,
        include_str!("malformed/action-definition/def-written-twice.sysml"),
    );
}

/// `action-definition/def-missing.sysml`: `action A def B;`, then `action def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn an_action_with_no_def_after_it_begins_no_action_definition() {
    def_missing(
        &simple_definitions::ACTION,
        include_str!("malformed/action-definition/def-missing.sysml"),
    );
}

/// `analysis-case-definition/def-written-twice.sysml`: `analysis def def A;`, then
/// `analysis def B;`. [`def_written_twice`] states what it pins.
#[test]
fn an_analysis_case_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::ANALYSIS_CASE,
        include_str!("malformed/analysis-case-definition/def-written-twice.sysml"),
    );
}

/// `analysis-case-definition/def-missing.sysml`: `analysis A def B;`, then `analysis def
/// C;`. [`def_missing`] states what it pins.
#[test]
fn an_analysis_with_no_def_after_it_begins_no_analysis_case_definition() {
    def_missing(
        &simple_definitions::ANALYSIS_CASE,
        include_str!("malformed/analysis-case-definition/def-missing.sysml"),
    );
}

/// `verification-case-definition/def-written-twice.sysml`: `verification def def A;`,
/// then `verification def B;`. [`def_written_twice`] states what it pins.
#[test]
fn a_verification_case_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::VERIFICATION_CASE,
        include_str!("malformed/verification-case-definition/def-written-twice.sysml"),
    );
}

/// `verification-case-definition/def-missing.sysml`: `verification A def B;`, then
/// `verification def C;`. [`def_missing`] states what it pins.
#[test]
fn a_verification_with_no_def_after_it_begins_no_verification_case_definition() {
    def_missing(
        &simple_definitions::VERIFICATION_CASE,
        include_str!("malformed/verification-case-definition/def-missing.sysml"),
    );
}

/// `state-definition/def-written-twice.sysml`: `state def def A;`, then `state def B;`.
/// [`def_written_twice`] states what it pins.
#[test]
fn a_state_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::STATE,
        include_str!("malformed/state-definition/def-written-twice.sysml"),
    );
}

/// `state-definition/def-missing.sysml`: `state A def B;`, then `state def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn a_state_with_no_def_after_it_begins_no_state_definition() {
    def_missing(
        &simple_definitions::STATE,
        include_str!("malformed/state-definition/def-missing.sysml"),
    );
}

/// `interface-definition/def-written-twice.sysml`: `interface def def A;`, then `interface
/// def B;`. [`def_written_twice`] states what it pins.
#[test]
fn an_interface_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    def_written_twice(
        &simple_definitions::INTERFACE,
        include_str!("malformed/interface-definition/def-written-twice.sysml"),
    );
}

/// `interface-definition/def-missing.sysml`: `interface A def B;`, then `interface def C;`.
/// [`def_missing`] states what it pins.
#[test]
fn an_interface_with_no_def_after_it_begins_no_interface_definition() {
    def_missing(
        &simple_definitions::INTERFACE,
        include_str!("malformed/interface-definition/def-missing.sysml"),
    );
}

const CONJUGATE_BODY_UNCLOSED: &str =
    include_str!("malformed/conjugated-port-definition/body-unclosed.sysml");

/// The port definition nearest above `node`, and what its definition declares.
fn enclosing_port_declaration(node: &SyntaxNode) -> Option<String> {
    node.ancestors()
        .find_map(PortDefinition::cast)
        .and_then(|port| port.definition())
        .and_then(|definition| definition.declaration())
        .map(|declaration| declaration.syntax().text().to_string())
}

/// `conjugated-port-definition/body-unclosed.sysml`: `port def A {`, then `port def B;`,
/// then the end of the file. The fixture's header states the recovery and cites the parser
/// for it.
///
/// A conjugate has no text, so this case cannot make one absent. It pins the other thing a
/// zero-width node can get wrong: two of them at one offset, each still its own port
/// definition's.
#[test]
fn an_unclosed_port_body_leaves_two_conjugates_at_one_offset_each_its_own() {
    let parse = trees::parsed(CONJUGATE_BODY_UNCLOSED, Language::SysMl);
    let root = parse.syntax();

    // 1. a tree, holding both conjugates, A's after B's in preorder because B's is
    // inside A's body.
    let conjugates: Vec<ConjugatedPortDefinition> = root
        .descendants()
        .filter_map(ConjugatedPortDefinition::cast)
        .collect();
    assert_eq!(conjugates.len(), 2, "B's and A's");

    // 2. neither is absent and neither guesses: each has its relationship, and neither
    // has any text to have taken from its neighbours.
    for conjugate in &conjugates {
        assert!(
            conjugate.syntax().text_range().is_empty()
                && conjugate.conjugation().is_some_and(|conjugation| {
                    conjugation.kind() == SyntaxKind::PortConjugation
                        && conjugation.text_range().is_empty()
                }),
            "a conjugate is zero width and answers a zero-width PortConjugation, at {:?}",
            conjugate.syntax().text_range()
        );
    }
    // What is absent is A's `}`, reported once, at the end of the file; the package's
    // own `}`, reported at the same offset, is not repeated.
    let end = root.text_range().end();
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| error.range().start())
            .collect::<Vec<_>>(),
        [end],
        "one diagnostic, at the end: {:?}",
        parse.errors()
    );

    // 3. the two are told apart by their ancestors, not by their ranges, which are the
    // same: B's conjugate is B's, and A's is A's though it sits where B's does.
    assert_eq!(
        conjugates[0].syntax().text_range(),
        conjugates[1].syntax().text_range(),
        "A's body ends where B ends, so the two conjugates share an offset"
    );
    assert_eq!(
        conjugates
            .iter()
            .map(|conjugate| enclosing_port_declaration(conjugate.syntax()))
            .collect::<Vec<_>>(),
        [Some("B".to_owned()), Some("A".to_owned())],
        "each conjugate's nearest port definition is its own"
    );
}

/// What a port definition declares, through its `Definition`.
fn port_declared(port: &PortDefinition) -> Option<String> {
    port.definition()
        .and_then(|definition| definition.declaration())
        .map(|declaration| declaration.syntax().text().to_string())
}

/// Part 3 of the `def-written-twice` member case: the Error that recovery leaves after
/// `broken` holds `def A;` and no conjugate member, and `b` is whole and owns its own.
#[expect(
    clippy::expect_used,
    reason = "test support only; a missing node is the failure being reported"
)]
fn assert_conjugate_member_neighbours(broken: &PortDefinition, b: Option<&PortDefinition>) {
    let error = broken
        .syntax()
        .parent()
        .and_then(|member| member.next_sibling())
        .expect("recovery leaves an Error after the broken member");
    assert_eq!(error.kind(), SyntaxKind::Error);
    assert_eq!(error.text().to_string(), "def A;");
    assert_eq!(
        error
            .descendants()
            .filter_map(ConjugatedPortDefinitionMember::cast)
            .count(),
        0,
        "no conjugate is invented for A"
    );
    let b = b.expect("B's port definition is whole");
    assert_eq!(port_declared(b), Some("B".to_owned()));
    assert_eq!(
        b.conjugated_port_definition_member()
            .map(|member| member.syntax().clone()),
        b.syntax().last_child(),
        "B's member is B's last child"
    );
}

const CONJUGATE_MEMBER_DEF_WRITTEN_TWICE: &str =
    include_str!("malformed/conjugated-port-definition-member/def-written-twice.sysml");

/// `conjugated-port-definition-member/def-written-twice.sysml`: `port def def A;`, then
/// `port def B;`. The fixture's header states the recovery and cites the parser for it.
///
/// A member has no text, so this case cannot make one absent. It pins that a port
/// definition broken around it still owns one, and that the name recovery leaves behind
/// is given none.
#[test]
fn a_port_definition_naming_nothing_still_owns_its_conjugate_member() {
    let parse = trees::parsed(CONJUGATE_MEMBER_DEF_WRITTEN_TWICE, Language::SysMl);
    let root = parse.syntax();
    let ports: Vec<PortDefinition> = root
        .descendants()
        .filter_map(PortDefinition::cast)
        .collect();

    // 1. a tree, holding two members.
    assert_eq!(
        root.descendants()
            .filter_map(ConjugatedPortDefinitionMember::cast)
            .count(),
        2,
        "the broken port definition's and B's"
    );

    // 2. the port definition that names nothing still owns its member, last, with its
    // conjugate inside; what is absent is the name, reported once on the second `def`.
    let broken = ports.first().expect("the first port definition survives");
    assert_eq!(
        port_declared(broken),
        Some(String::new()),
        "it declares nothing"
    );
    let member = broken
        .conjugated_port_definition_member()
        .expect("a port definition always owns its conjugate member");
    assert_eq!(
        broken.syntax().last_child().as_ref(),
        Some(member.syntax()),
        "the member is the port definition's last child"
    );
    assert!(
        member.conjugated_port_definition().is_some(),
        "the member owns its conjugate"
    );
    let second_def = CONJUGATE_MEMBER_DEF_WRITTEN_TWICE
        .find("\tport def def A;")
        .map(|at| at + "\tport def ".len());
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        second_def.into_iter().collect::<Vec<_>>(),
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbours: the Error holding A owns no member, and B answers its own.
    assert_conjugate_member_neighbours(broken, ports.get(1));
}

/// A conditional expression read: its `if`, condition, `?`, then branch, `else` and else
/// branch as written, and whether it has its result member.
type ConditionalRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
);

/// Every `ConditionalExpression` in `source`, read, with the start of each diagnostic.
fn conditionals_and_errors(source: &str) -> (Vec<ConditionalRead>, Vec<usize>) {
    let parse = trees::parsed(source, Language::SysMl);
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let read = parse
        .syntax()
        .descendants()
        .filter_map(ConditionalExpression::cast)
        .map(|conditional| {
            (
                token(conditional.if_keyword()),
                text(conditional.condition()),
                token(conditional.question_token()),
                text(conditional.then_branch()),
                token(conditional.else_keyword()),
                text(conditional.else_branch()),
                conditional.result().is_some(),
            )
        })
        .collect();
    let errors = parse
        .errors()
        .iter()
        .map(|error| usize::from(error.range().start()))
        .collect();
    (read, errors)
}

/// A whole conditional, as `conditionals_and_errors` reads it.
fn whole_conditional(condition: &str, then: &str, otherwise: &str) -> ConditionalRead {
    (
        Some("if".to_owned()),
        Some(condition.to_owned()),
        Some("?".to_owned()),
        Some(then.to_owned()),
        Some("else".to_owned()),
        Some(otherwise.to_owned()),
        true,
    )
}

/// Where `marker` begins on the line `line` of `source`, the line found whole so that the
/// fixture's header comment cannot match it.
fn offset_on_line(source: &str, line: &str, marker: &str) -> Option<usize> {
    let at = source.find(line)?;
    line.find(marker).map(|within| at + within)
}

const CONDITIONAL_ELSE_MISSING: &str =
    include_str!("malformed/conditional-expression/else-missing.sysml");

/// `conditional-expression/else-missing.sysml`: `if a ? b;`, then a whole conditional. The
/// fixture's header states the recovery and cites the parser for it.
#[test]
fn a_conditional_with_no_else_has_a_zero_width_else_branch() {
    let (read, errors) = conditionals_and_errors(CONDITIONAL_ELSE_MISSING);
    // 1, 2 and 3: two conditionals; x's `else` absent and its else branch empty, the rest
    // of x whole; y whole.
    assert_eq!(
        read,
        [
            (
                Some("if".to_owned()),
                Some("a".to_owned()),
                Some("?".to_owned()),
                Some("b".to_owned()),
                None,
                Some(String::new()),
                true,
            ),
            whole_conditional("c", "d", "e"),
        ]
    );
    // 2. reported once, on the `;` where the `else` should be.
    assert_eq!(
        errors,
        offset_on_line(CONDITIONAL_ELSE_MISSING, "\tattribute x = if a ? b;", ";")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const CONDITIONAL_QUESTION_MISSING: &str =
    include_str!("malformed/conditional-expression/question-missing.sysml");

/// `conditional-expression/question-missing.sysml`: `if a b else c`, then a whole
/// conditional. The fixture's header states the recovery and cites the parser for it.
#[test]
fn a_conditional_with_no_question_mark_keeps_its_condition_and_branches_apart() {
    let (read, errors) = conditionals_and_errors(CONDITIONAL_QUESTION_MISSING);
    // 1, 2 and 3: x's `?` absent, its condition not swallowing the branch; y whole.
    assert_eq!(
        read,
        [
            (
                Some("if".to_owned()),
                Some("a".to_owned()),
                None,
                Some("b".to_owned()),
                Some("else".to_owned()),
                Some("c".to_owned()),
                true,
            ),
            whole_conditional("d", "e", "f"),
        ]
    );
    // 2. reported once, on the `b` where the `?` should be.
    assert_eq!(
        errors,
        offset_on_line(
            CONDITIONAL_QUESTION_MISSING,
            "\tattribute x = if a b else c;",
            "b else"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const CONDITIONAL_CONDITION_MISSING: &str =
    include_str!("malformed/conditional-expression/condition-missing.sysml");

/// `conditional-expression/condition-missing.sysml`: `if ? b else c`, then a whole
/// conditional. The fixture's header states the recovery and cites the parser for it.
#[test]
fn a_conditional_with_no_condition_has_a_zero_width_condition() {
    let (read, errors) = conditionals_and_errors(CONDITIONAL_CONDITION_MISSING);
    // 1, 2 and 3: x's condition empty, the `?` not taken into it; y whole.
    assert_eq!(
        read,
        [
            whole_conditional("", "b", "c"),
            whole_conditional("d", "e", "f"),
        ]
    );
    // 2. reported once, on the `?` where the condition should be.
    assert_eq!(
        errors,
        offset_on_line(
            CONDITIONAL_CONDITION_MISSING,
            "\tattribute x = if ? b else c;",
            "?"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const CONDITIONAL_BINARY_RIGHT_MISSING: &str =
    include_str!("malformed/conditional-binary-operator-expression/right-operand-missing.sysml");

/// `conditional-binary-operator-expression/right-operand-missing.sysml`: `a and ;`, then a
/// whole `b or c`. The fixture's header states the recovery and cites the parser for it.
#[test]
fn a_conditional_binary_expression_with_no_right_operand_has_a_zero_width_one() {
    let parse = trees::parsed(CONDITIONAL_BINARY_RIGHT_MISSING, Language::SysMl);
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    // 1, 2 and 3: two expressions; x's right operand empty, the rest of x whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(ConditionalBinaryOperatorExpression::cast)
        .map(|expression| {
            (
                text(expression.left_operand()),
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                text(expression.right_operand()),
                expression.result().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some("a".to_owned()),
                Some((SyntaxKind::KwAnd, "and".to_owned())),
                Some(String::new()),
                true,
            ),
            (
                Some("b".to_owned()),
                Some((SyntaxKind::KwOr, "or".to_owned())),
                Some("c".to_owned()),
                true,
            ),
        ]
    );
    // 2. reported once, on the `;` where the operand should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(
            CONDITIONAL_BINARY_RIGHT_MISSING,
            "\tattribute x = a and ;",
            ";"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const BINARY_RIGHT_MISSING: &str =
    include_str!("malformed/binary-operator-expression/right-operand-missing.sysml");

/// `binary-operator-expression/right-operand-missing.sysml`: `a + ;`, then a whole `b * c`.
/// The fixture's header states the recovery and cites the parser for it.
#[test]
fn a_binary_expression_with_no_right_operand_has_a_zero_width_one() {
    let parse = trees::parsed(BINARY_RIGHT_MISSING, Language::SysMl);
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    // 1, 2 and 3: two expressions; x's right operand empty, the rest of x whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(BinaryOperatorExpression::cast)
        .map(|expression| {
            (
                text(expression.left_operand()),
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                text(expression.right_operand()),
                expression.result().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some("a".to_owned()),
                Some((SyntaxKind::Plus, "+".to_owned())),
                Some(String::new()),
                true,
            ),
            (
                Some("b".to_owned()),
                Some((SyntaxKind::Star, "*".to_owned())),
                Some("c".to_owned()),
                true,
            ),
        ]
    );
    // 2. reported once, on the `;` where the operand should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(BINARY_RIGHT_MISSING, "\tattribute x = a + ;", ";")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const CLASSIFICATION_TYPE_MISSING: &str =
    include_str!("malformed/classification-expression/type-missing.sysml");

/// `classification-expression/type-missing.sysml`: `a istype ;`, then a whole `b as C`. The
/// fixture's header states the recovery and cites the parser for it.
#[test]
fn a_classification_expression_with_no_type_has_a_zero_width_type_member() {
    let parse = trees::parsed(CLASSIFICATION_TYPE_MISSING, Language::SysMl);
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    // 1, 2 and 3: two expressions; x's type member empty, the rest of x whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(ClassificationExpression::cast)
        .map(|expression| {
            (
                text(expression.operand()),
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                expression
                    .type_member()
                    .map(|member| (member.kind(), member.text().to_string())),
                expression.result().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some("a".to_owned()),
                Some((SyntaxKind::KwIstype, "istype".to_owned())),
                Some((SyntaxKind::TypeReferenceMember, String::new())),
                true,
            ),
            (
                Some("b".to_owned()),
                Some((SyntaxKind::KwAs, "as".to_owned())),
                Some((SyntaxKind::TypeResultMember, "C".to_owned())),
                true,
            ),
        ]
    );
    // 2. reported once, on the `;` where the type should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(
            CLASSIFICATION_TYPE_MISSING,
            "\tattribute x = a istype ;",
            ";"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const METACLASSIFICATION_TYPE_MISSING: &str =
    include_str!("malformed/metaclassification-expression/type-missing.sysml");

/// `metaclassification-expression/type-missing.sysml`: `a meta ;`, then a whole `b @@ C`.
/// The fixture's header states the recovery and cites the parser for it.
#[test]
fn a_metaclassification_expression_with_no_type_has_a_zero_width_type_member() {
    let parse = trees::parsed(METACLASSIFICATION_TYPE_MISSING, Language::SysMl);
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    // 1, 2 and 3: two expressions; x's type member empty, the rest of x whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(MetaclassificationExpression::cast)
        .map(|expression| {
            (
                text(expression.operand()),
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                expression
                    .type_member()
                    .map(|member| (member.kind(), member.text().to_string())),
                expression.result().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some("a".to_owned()),
                Some((SyntaxKind::KwMeta, "meta".to_owned())),
                Some((SyntaxKind::TypeResultMember, String::new())),
                true,
            ),
            (
                Some("b".to_owned()),
                Some((SyntaxKind::AtAt, "@@".to_owned())),
                Some((SyntaxKind::TypeReferenceMember, "C".to_owned())),
                true,
            ),
        ]
    );
    // 2. reported once, on the `;` where the type should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(
            METACLASSIFICATION_TYPE_MISSING,
            "\tattribute x = a meta ;",
            ";"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const EXTENT_TYPE_MISSING: &str = include_str!("malformed/extent-expression/type-missing.sysml");

/// `extent-expression/type-missing.sysml`: `all ;`, then a whole `all C`. The fixture's
/// header states the recovery and cites the parser for it.
#[test]
fn an_extent_expression_with_no_type_has_a_zero_width_type_member() {
    let parse = trees::parsed(EXTENT_TYPE_MISSING, Language::SysMl);
    // 1, 2 and 3: two expressions; x's type member empty, its operator whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(ExtentExpression::cast)
        .map(|expression| {
            (
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                expression
                    .type_member()
                    .map(|member| member.text().to_string()),
            )
        })
        .collect();
    let all = Some((SyntaxKind::KwAll, "all".to_owned()));
    assert_eq!(
        read,
        [
            (all.clone(), Some(String::new())),
            (all, Some("C".to_owned())),
        ]
    );
    // 2. reported once, on the `;` where the type should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(EXTENT_TYPE_MISSING, "\tattribute x = all ;", ";")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

/// An identification read: each of its four parts' text, absent as `None`.
type IdentificationRead = [Option<String>; 4];

/// Every `Identification` under a `PackageDeclaration` in `root`, read, and how many
/// members the root namespace answers.
fn package_identifications(root: &SyntaxNode) -> (Vec<IdentificationRead>, usize) {
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read = root
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::PackageDeclaration)
        .flat_map(|declaration| declaration.children().filter_map(Identification::cast))
        .map(|identification| {
            [
                text(identification.lt_token()),
                text(identification.short_name()),
                text(identification.gt_token()),
                text(identification.name()),
            ]
        })
        .collect();
    let namespace = RootNamespace::cast(root.clone()).map_or(0, |root| root.members().count());
    (read, namespace)
}

/// `[<, short name, >, name]` as written, `None` where a part is absent.
fn identification_read(parts: [Option<&str>; 4]) -> IdentificationRead {
    parts.map(|part| part.map(str::to_owned))
}

const IDENTIFICATION_SHORT_NAME_MISSING: &str =
    include_str!("malformed/identification/short-name-missing.sysml");

/// `identification/short-name-missing.sysml`: `package <> B;`, then a whole `package <c>
/// C;`. The fixture's header states the recovery and cites the parser for it.
#[test]
fn an_identification_with_an_empty_short_name_keeps_its_name_as_the_name() {
    let parse = trees::parsed(IDENTIFICATION_SHORT_NAME_MISSING, Language::SysMl);
    // 1, 2 and 3: B is the name and no short name is invented; C whole; both members.
    assert_eq!(
        package_identifications(&parse.syntax()),
        (
            vec![
                identification_read([Some("<"), None, Some(">"), Some("B")]),
                identification_read([Some("<"), Some("c"), Some(">"), Some("C")]),
            ],
            2
        )
    );
    // 2. reported once, on the `>` where the short name should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(IDENTIFICATION_SHORT_NAME_MISSING, "\npackage <> B;", ">")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const IDENTIFICATION_GT_MISSING: &str = include_str!("malformed/identification/gt-missing.sysml");

/// `identification/gt-missing.sysml`: `package <a A;`, then a whole `package <c> C;`. The
/// fixture's header states the recovery and cites the parser for it.
#[test]
fn an_identification_with_no_closing_gt_keeps_both_names_in_place() {
    let parse = trees::parsed(IDENTIFICATION_GT_MISSING, Language::SysMl);
    // 1, 2 and 3: a is the short name and A the name, no `>` invented; C whole.
    assert_eq!(
        package_identifications(&parse.syntax()),
        (
            vec![
                identification_read([Some("<"), Some("a"), None, Some("A")]),
                identification_read([Some("<"), Some("c"), Some(">"), Some("C")]),
            ],
            2
        )
    );
    // 2. reported once, on `A` where the `>` should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(IDENTIFICATION_GT_MISSING, "\npackage <a A;", "A")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const IDENTIFICATION_GT_AND_NAME_MISSING: &str =
    include_str!("malformed/identification/gt-and-name-missing.sysml");

/// `identification/gt-and-name-missing.sysml`: `package <b;`, then a whole `package <c>
/// C;`. The one shape where the short name is the last token, so the one that proves
/// `name()` does not take it twice. The fixture's header states the recovery and cites the
/// parser for it.
#[test]
fn an_identification_with_only_a_short_name_has_no_declared_name() {
    let parse = trees::parsed(IDENTIFICATION_GT_AND_NAME_MISSING, Language::SysMl);
    // 1, 2 and 3: b is the short name and nothing else; C whole; both members.
    assert_eq!(
        package_identifications(&parse.syntax()),
        (
            vec![
                identification_read([Some("<"), Some("b"), None, None]),
                identification_read([Some("<"), Some("c"), Some(">"), Some("C")]),
            ],
            2
        )
    );
    // 2. reported once, on the `;` where the `>` should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(IDENTIFICATION_GT_AND_NAME_MISSING, "\npackage <b;", ";")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const PACKAGE_NAME_IS_A_KEYWORD: &str =
    include_str!("malformed/package-declaration/name-is-a-keyword.sysml");

/// `package-declaration/name-is-a-keyword.sysml`: `package package C;`. The reserved word
/// is not taken for the first package's name, and begins the second package. The
/// fixture's header states the recovery and cites the parser for it.
#[test]
fn a_package_declaration_does_not_take_a_keyword_for_its_name() {
    let parse = trees::parsed(PACKAGE_NAME_IS_A_KEYWORD, Language::SysMl);
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    // 1, 2 and 3: two declarations, the first with an empty identification; each package
    // still answers its declaration, and the first its zero-width body.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(Package::cast)
        .map(|package| {
            let declaration = package.declaration();
            (
                declaration
                    .as_ref()
                    .and_then(PackageDeclaration::package_keyword)
                    .map(|keyword| keyword.kind()),
                declaration
                    .as_ref()
                    .and_then(PackageDeclaration::identification)
                    .map(|identification| {
                        (
                            identification.syntax().text().to_string(),
                            text(identification.name()),
                        )
                    }),
                package.body().map(|body| body.syntax().text().to_string()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some(SyntaxKind::KwPackage),
                Some((String::new(), None)),
                Some(String::new()),
            ),
            (
                Some(SyntaxKind::KwPackage),
                Some(("C".to_owned(), Some("C".to_owned()))),
                Some(";".to_owned()),
            ),
        ]
    );
    // 2. reported once, on the second `package`, where a name or a body should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(
            PACKAGE_NAME_IS_A_KEYWORD,
            "\npackage package C;",
            "package C"
        )
        .into_iter()
        .collect::<Vec<_>>()
    );
}

const PACKAGE_BODY_R_BRACE_MISSING: &str =
    include_str!("malformed/package-body/r-brace-missing.sysml");

/// `package-body/r-brace-missing.sysml`: `package A {`, two whole members, then end of
/// file. The fixture's header states the recovery and cites the parser for it.
#[test]
fn an_unclosed_package_body_keeps_its_members_and_reports_the_brace() {
    let parse = trees::parsed(PACKAGE_BODY_R_BRACE_MISSING, Language::SysMl);
    let packages: Vec<Package> = parse
        .syntax()
        .descendants()
        .filter_map(Package::cast)
        .collect();
    let name = |package: &Package| {
        package
            .declaration()
            .and_then(|declaration| declaration.identification())
            .and_then(|identification| identification.name())
            .map(|name| name.text().to_owned())
    };
    let body = |package: &Package| {
        package.body().map(|body| {
            (
                body.semicolon_token().is_some(),
                body.l_brace_token().is_some(),
                body.r_brace_token().is_some(),
                body.members()
                    .map(|member| member.text().to_string())
                    .collect::<Vec<_>>(),
            )
        })
    };
    // 1, 2 and 3: A's body opened, both members in it, no `}` invented; B whole.
    assert_eq!(
        packages
            .iter()
            .map(|package| (name(package), body(package)))
            .collect::<Vec<_>>(),
        [
            (
                Some("A".to_owned()),
                Some((
                    false,
                    true,
                    false,
                    vec!["package B;".to_owned(), "part x;".to_owned()]
                )),
            ),
            (Some("B".to_owned()), Some((true, false, false, Vec::new()))),
        ]
    );
    // 2. reported once, at the end of the file.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        [PACKAGE_BODY_R_BRACE_MISSING.len()]
    );
}

const UNARY_OPERAND_MISSING: &str =
    include_str!("malformed/unary-operator-expression/operand-missing.sysml");

/// `unary-operator-expression/operand-missing.sysml`: `- ;`, then a whole `not b`. The
/// fixture's header states the recovery and cites the parser for it.
#[test]
fn a_unary_expression_with_no_operand_has_a_zero_width_one() {
    let parse = trees::parsed(UNARY_OPERAND_MISSING, Language::SysMl);
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    // 1, 2 and 3: two expressions; x's operand empty, its operator whole; y whole.
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(UnaryOperatorExpression::cast)
        .map(|expression| {
            (
                expression
                    .operator()
                    .map(|operator| (operator.kind(), operator.text().to_owned())),
                text(expression.operand()),
                expression.result().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                Some((SyntaxKind::Minus, "-".to_owned())),
                Some(String::new()),
                true,
            ),
            (
                Some((SyntaxKind::KwNot, "not".to_owned())),
                Some("b".to_owned()),
                true,
            ),
        ]
    );
    // 2. reported once, on the `;` where the operand should be.
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(|error| usize::from(error.range().start()))
            .collect::<Vec<_>>(),
        offset_on_line(UNARY_OPERAND_MISSING, "\tattribute x = - ;", ";")
            .into_iter()
            .collect::<Vec<_>>()
    );
}

const INDIVIDUAL_BEFORE_ATTRIBUTE: &str =
    include_str!("malformed/attribute-definition/individual-before-attribute.sysml");

/// `attribute-definition/individual-before-attribute.sysml`: `individual attribute def
/// A;`, then `attribute def B;`. The one malformed case that is `AttributeDefinition`'s
/// alone.
///
/// `AttributeDefinition = DefinitionPrefix 'attribute' 'def' Definition` (`SysML`
/// 8.2.2.7), and `DefinitionPrefix = BasicDefinitionPrefix? DefinitionExtensionKeyword*`
/// (8.2.2.6.1) has no `individual`: only an occurrence may be individual (8.2.2.9.1).
/// `SIMPLE_DEFINITIONS` marks `attribute` `is_occurrence: false`
/// (`crates/sv2-syntax/src/parser/definition.rs`), so no definition begins at
/// `individual`, and `recover_statement` (`crates/sv2-syntax/src/parser/recovery.rs`)
/// wraps it in an `Error` alone.
///
/// 1. the parse still yields a tree, holding two attribute definitions;
/// 2. A's starts at `attribute`, its prefix is present and empty, and one diagnostic, on
///    the `individual`, reported it;
/// 3. the neighbours still answer: A and B are whole, and `DefinitionPrefix` answers
///    absence for both of A's slots.
#[test]
fn an_attribute_definition_leaves_individual_out_of_its_prefix() {
    let parse = trees::parsed(INDIVIDUAL_BEFORE_ATTRIBUTE, Language::SysMl);
    let root = parse.syntax();

    // 1. two attribute definitions.
    let attributes: Vec<AttributeDefinition> = root
        .descendants()
        .filter_map(AttributeDefinition::cast)
        .collect();
    assert_eq!(
        attributes.len(),
        2,
        "the fixture writes two `attribute def`s"
    );
    let first = &attributes[0];

    // 2a. A begins at its `attribute`, and the `individual` before it is not its prefix's.
    let written = INDIVIDUAL_BEFORE_ATTRIBUTE
        .find("\tindividual attribute def")
        .expect("the fixture writes `individual attribute def`, tab-indented");
    let attribute_at = written + "\tindividual ".len();
    assert_eq!(
        (
            usize::from(first.syntax().text_range().start()),
            first
                .attribute_keyword()
                .map(|token| usize::from(token.text_range().start())),
        ),
        (attribute_at, Some(attribute_at)),
        "A's definition, and its `attribute`, start after the `individual`"
    );
    let prefix = first
        .prefix()
        .expect("simple_definition builds the prefix even when nothing is written");
    assert_eq!(
        prefix.syntax().text().to_string(),
        "",
        "the prefix holds nothing: `individual` is no DefinitionPrefix's"
    );

    // 2b. the `individual` is the Error's, and that was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_individual_alone_reported(&parse, &stray, written + "\t".len());

    // 3. the neighbours: both definitions whole, and the prefix's own accessors find no
    // slot.
    let attribute = &simple_definitions::ATTRIBUTE;
    assert_eq!(
        simple_definitions::every(attribute, &root)
            .iter()
            .map(simple_definitions::summary)
            .collect::<Vec<_>>(),
        [
            simple_definitions::whole(attribute, "A"),
            simple_definitions::whole(attribute, "B")
        ],
        "A and B are each whole"
    );
    assert_eq!(
        (
            prefix
                .basic_prefix()
                .map(|basic| basic.syntax().text().to_string()),
            prefix.extension_keywords().count()
        ),
        (None, 0),
        "DefinitionPrefix finds neither slot in A's prefix"
    );
}

/// Part 2b of `an_attribute_definition_leaves_individual_out_of_its_prefix`, split out
/// for clippy's 60-line limit: `stray`, the `Error`'s first token, is the `individual`
/// written at `at`, and the parse reports exactly that token, once.
fn assert_individual_alone_reported(parse: &sv2_syntax::Parse, stray: &SyntaxToken, at: usize) {
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("individual", at),
        "the Error holds the `individual`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [stray.text_range()],
        "one diagnostic, on the `individual`: {:?}",
        parse.errors()
    );
}

/// An individual definition's keywords, declaration and body as written, and whether it
/// owns its empty multiplicity.
type IndividualSummary = (Option<String>, Option<String>, String, String, bool);

/// `individual`, as text.
fn individual_summary(individual: &sv2_ast::IndividualDefinition) -> IndividualSummary {
    let definition = individual.definition();
    (
        individual
            .individual_keyword()
            .map(|token| token.text().to_owned()),
        individual
            .def_keyword()
            .map(|token| token.text().to_owned()),
        definition
            .as_ref()
            .and_then(Definition::declaration)
            .map(|declaration| declaration.syntax().text().to_string())
            .unwrap_or_default(),
        definition
            .as_ref()
            .and_then(Definition::body)
            .map(|body| body.text().to_string())
            .unwrap_or_default(),
        individual.multiplicity().is_some(),
    )
}

/// That the `Error` in `parse` opens with `text` at byte `at`, and is the one thing
/// reported: a single diagnostic, on that token.
#[expect(
    clippy::expect_used,
    reason = "test support only: the fixture is the test's, and an expectation it fails is \
              the test failing"
)]
fn assert_reported_once_on_the_error(parse: &sv2_syntax::Parse, text: &str, at: u32) {
    let stray = first_error_token(&parse.syntax()).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), u32::from(stray.text_range().start())),
        (text, at),
        "the Error opens with `{text}`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [stray.text_range()],
        "one diagnostic, on the `{text}` the Error opens with: {:?}",
        parse.errors()
    );
}

/// `individual-definition/def-written-twice.sysml`: `individual def def A;`, then
/// `individual def B;`. `individual_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) takes the first `def`;
/// `definition_body` reports the second, and `recover_statement`
/// (`crates/sv2-syntax/src/parser/recovery.rs`) puts it in an `Error` beside the member.
/// The fixture's header states the three things this pins.
#[test]
fn an_individual_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    const SOURCE: &str = include_str!("malformed/individual-definition/def-written-twice.sysml");
    let parse = trees::parsed(SOURCE, Language::SysMl);
    let root = parse.syntax();

    // 1. two instances.
    let individuals: Vec<sv2_ast::IndividualDefinition> = root
        .descendants()
        .filter_map(sv2_ast::IndividualDefinition::cast)
        .collect();
    assert_eq!(
        individuals.len(),
        2,
        "the fixture writes two `individual def`s"
    );
    let first = individuals.first().expect("two, so a first");

    // 2a. the first owns exactly one `def`, the first one written.
    let written = SOURCE
        .find("\tindividual def def")
        .expect("the fixture writes `individual def def`, tab-indented, below its header");
    let first_def = u32::try_from(written + "\tindividual ".len()).expect("the fixture is small");
    assert_eq!(
        first
            .def_keyword()
            .map(|token| u32::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `individual`"
    );
    assert_eq!(
        first.syntax().text().to_string(),
        "individual def ",
        "the first holds the keywords, the space `definition` eats, and nothing after"
    );

    // 2b. the second `def` is the Error's, `def ` (four bytes) after the first, and that
    // was reported, once.
    assert_reported_once_on_the_error(&parse, "def", first_def + 4);

    // 3. the neighbours still answer.
    let whole = |declaration: &str, body: &str| {
        let keywords = (Some("individual".to_owned()), Some("def".to_owned()));
        (
            keywords.0,
            keywords.1,
            declaration.to_owned(),
            body.to_owned(),
            true,
        )
    };
    assert_eq!(
        individuals
            .iter()
            .map(individual_summary)
            .collect::<Vec<_>>(),
        [whole("", ""), whole("B", ";")],
        "the first declares nothing and still owns its multiplicity; B is whole"
    );
}

/// `individual-definition/basic-prefix-after-individual.sysml`: `individual abstract def
/// A;`, then `individual def B;`. `at_individual_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) finds `abstract` where it asks for
/// `def`, so nothing is begun, and `body_elements`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) hands the statement to
/// `recover_statement` (`crates/sv2-syntax/src/parser/recovery.rs`), whole. The fixture's
/// header states the three things this pins.
#[test]
fn an_individual_with_its_basic_prefix_after_it_begins_no_individual_definition() {
    const SOURCE: &str =
        include_str!("malformed/individual-definition/basic-prefix-after-individual.sysml");
    let parse = trees::parsed(SOURCE, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. one instance, and it is B's, with no basic prefix.
    let individuals: Vec<sv2_ast::IndividualDefinition> = root
        .descendants()
        .filter_map(sv2_ast::IndividualDefinition::cast)
        .collect();
    assert_eq!(
        individuals
            .iter()
            .map(|individual| (
                individual
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                individual_summary(individual)
            ))
            .collect::<Vec<_>>(),
        [(
            None,
            (
                Some("individual".to_owned()),
                Some("def".to_owned()),
                "B".to_owned(),
                ";".to_owned(),
                true
            )
        )],
        "only B writes `individual def`, so only B is one, and the `abstract` is no one's"
    );

    // 2b. the statement is one Error, reported once, over the whole of it.
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement builds an Error");
    assert_eq!(
        error.text().to_string(),
        "individual abstract def A;",
        "the Error is the statement, up to and including its `;`"
    );
    assert_eq!(
        parse
            .errors()
            .iter()
            .map(sv2_syntax::Diagnostic::range)
            .collect::<Vec<_>>(),
        [error.text_range()],
        "one diagnostic, over the Error: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the package's members are itself and B's, and no member for A.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [SyntaxKind::Package, SyntaxKind::IndividualDefinition],
        "the package, then B; A's statement is an Error, not a member"
    );
}

/// What a malformed use case case compares of each `UseCaseDefinition`: its three
/// keywords as written, and its declaration and body as text, empty where absent.
type UseCaseSummary = (
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    String,
);

/// Every `UseCaseDefinition` in `root`, read through its view.
///
/// Written out rather than through `simple_definitions`, whose `Production` names one
/// kind keyword: a use case is the one definition in the family whose kind is two.
fn use_case_definitions(root: &SyntaxNode) -> Vec<UseCaseSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(UseCaseDefinition::cast)
        .map(|use_case| {
            (
                token(use_case.use_keyword()),
                token(use_case.case_keyword()),
                token(use_case.def_keyword()),
                text(
                    use_case
                        .declaration()
                        .map(|declaration| declaration.syntax().clone()),
                )
                .unwrap_or_default(),
                text(use_case.body().map(|body| body.syntax().clone())).unwrap_or_default(),
            )
        })
        .collect()
}

/// A whole `use case def <name>;`, as [`use_case_definitions`] reads it.
fn whole_use_case(name: &str) -> UseCaseSummary {
    (
        Some("use".to_owned()),
        Some("case".to_owned()),
        Some("def".to_owned()),
        name.to_owned(),
        ";".to_owned(),
    )
}

/// The ranges of every diagnostic the parse reported.
fn error_ranges(parse: &sv2_syntax::Parse) -> Vec<sv2_syntax::TextRange> {
    parse
        .errors()
        .iter()
        .map(sv2_syntax::Diagnostic::range)
        .collect()
}

/// `use-case-definition/def-written-twice.sysml`: `use case def def A;`, then `use case
/// def B;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_use_case_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    let source = include_str!("malformed/use-case-definition/def-written-twice.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 3. two definitions: the first's declaration and body span nothing; B is whole.
    assert_eq!(
        use_case_definitions(&root),
        [
            (
                Some("use".to_owned()),
                Some("case".to_owned()),
                Some("def".to_owned()),
                String::new(),
                String::new()
            ),
            whole_use_case("B"),
        ],
        "the first declares nothing and has no body; B is whole"
    );

    // 2a. the first owns exactly one `def`, the first one written, and nothing after it.
    let written = source
        .find("\tuse case def def")
        .expect("the fixture writes `use case def def`, tab-indented, below its header");
    let first_def = written + "\tuse case ".len();
    let first = root
        .descendants()
        .find_map(UseCaseDefinition::cast)
        .expect("two, so a first");
    assert_eq!(
        first
            .def_keyword()
            .map(|token| usize::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `case`"
    );
    assert_eq!(
        first.syntax().text().to_string(),
        "use case def ",
        "the first holds its keywords and the space before its empty declaration"
    );

    // 2b. the second `def` is the Error's, and that was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", first_def + "def ".len()),
        "the Error opens with the second `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );
}

/// `use-case-definition/def-missing.sysml`: `use case A def B;`, then `use case def C;`.
/// The header states what it pins and where the outcome comes from.
#[test]
fn a_use_case_with_no_def_after_it_begins_no_use_case_definition() {
    let source = include_str!("malformed/use-case-definition/def-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. one definition, and it is C's.
    assert_eq!(
        use_case_definitions(&root),
        [whole_use_case("C")],
        "only C writes `use case def`, so only C is a UseCaseDefinition"
    );

    // 2b. reported, once, on the `def` A's keywords were not followed by.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    let written = source
        .find("\tuse case A def")
        .expect("the fixture writes `use case A def`, tab-indented, below its header");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", written + "\tuse case A ".len()),
        "the Error opens with the misplaced `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the misplaced `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the first member holds the usage, not a half-built definition.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [
            SyntaxKind::Package,
            SyntaxKind::UseCaseUsage,
            SyntaxKind::UseCaseDefinition
        ],
        "the package, then A as a use case usage, then C"
    );
}

/// `use-case-definition/case-missing.sysml`: `use def A;`, then `use case def B;`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn a_use_with_no_case_after_it_begins_nothing() {
    let source = include_str!("malformed/use-case-definition/case-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. one definition, and it is B's.
    assert_eq!(
        use_case_definitions(&root),
        [whole_use_case("B")],
        "only B writes `use case def`, so only B is a UseCaseDefinition"
    );

    // 2b. the whole statement is the Error's, from its `use` to its `;`, and that was
    // reported, once, over the Error.
    let written = source
        .find("\tuse def A;")
        .expect("the fixture writes `use def A;`, tab-indented, below its header");
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement builds an Error");
    assert_eq!(
        (
            error.text().to_string(),
            usize::from(error.text_range().start())
        ),
        ("use def A;".to_owned(), written + 1),
        "the Error is the whole statement"
    );
    assert_eq!(
        error_ranges(&parse),
        [error.text_range()],
        "one diagnostic, over the skipped statement: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the package holds no member for `use def A;` at all.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [SyntaxKind::Package, SyntaxKind::UseCaseDefinition],
        "the package, then B, and nothing for the `use` with no `case`"
    );
}

/// What a malformed enumeration case compares of each `EnumerationDefinition`: its
/// extension keywords as text, its two keywords as written, and its declaration and body
/// as text, empty where absent.
type EnumerationSummary = (Vec<String>, Option<String>, Option<String>, String, String);

/// Every `EnumerationDefinition` in `root`, read through its view.
///
/// Written out rather than through `simple_definitions`: an enumeration definition has no
/// prefix node, its extension keywords being its own children (`SysML` 8.2.2.8).
fn enumeration_definitions(root: &SyntaxNode) -> Vec<EnumerationSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(EnumerationDefinition::cast)
        .map(|enumeration| {
            (
                enumeration
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                token(enumeration.enum_keyword()),
                token(enumeration.def_keyword()),
                text(
                    enumeration
                        .declaration()
                        .map(|declaration| declaration.syntax().clone()),
                )
                .unwrap_or_default(),
                text(enumeration.body()).unwrap_or_default(),
            )
        })
        .collect()
}

/// A whole `enum def <name>` with no extension keyword and `body`, as
/// [`enumeration_definitions`] reads it.
fn whole_enumeration(name: &str, body: &str) -> EnumerationSummary {
    (
        Vec::new(),
        Some("enum".to_owned()),
        Some("def".to_owned()),
        name.to_owned(),
        body.to_owned(),
    )
}

/// `enumeration-definition/def-written-twice.sysml`: `enum def def A;`, then `enum def
/// B;`. The header states what it pins and where the outcome comes from.
#[test]
fn an_enumeration_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    let source = include_str!("malformed/enumeration-definition/def-written-twice.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 3. two definitions: the first's declaration and body span nothing; B is whole.
    assert_eq!(
        enumeration_definitions(&root),
        [whole_enumeration("", ""), whole_enumeration("B", ";")],
        "the first declares nothing and has no body; B is whole"
    );

    // 2a. the first owns exactly one `def`, the first one written, and nothing after it.
    let written = source
        .find("\tenum def def")
        .expect("the fixture writes `enum def def`, tab-indented, below its header");
    let first_def = written + "\tenum ".len();
    let first = root
        .descendants()
        .find_map(EnumerationDefinition::cast)
        .expect("two, so a first");
    assert_eq!(
        first
            .def_keyword()
            .map(|token| usize::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `enum`"
    );
    assert_eq!(
        first.syntax().text().to_string(),
        "enum def ",
        "the first holds its keywords and the space before its empty declaration"
    );

    // 2b. the second `def` is the Error's, and that was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", first_def + "def ".len()),
        "the Error opens with the second `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );
}

/// `enumeration-definition/def-missing.sysml`: `enum A def B;`, then `enum def C;`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn an_enum_with_no_def_after_it_begins_no_enumeration_definition() {
    let source = include_str!("malformed/enumeration-definition/def-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. one definition, and it is C's.
    assert_eq!(
        enumeration_definitions(&root),
        [whole_enumeration("C", ";")],
        "only C writes `enum def`, so only C is an EnumerationDefinition"
    );

    // 2b. reported, once, on the `def` A's keyword was not followed by.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    let written = source
        .find("\tenum A def")
        .expect("the fixture writes `enum A def`, tab-indented, below its header");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", written + "\tenum A ".len()),
        "the Error opens with the misplaced `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the misplaced `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the first member holds the usage, not a half-built definition.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [
            SyntaxKind::Package,
            SyntaxKind::EnumerationUsage,
            SyntaxKind::EnumerationDefinition
        ],
        "the package, then A as an enumeration usage, then C"
    );
}

/// `enumeration-definition/definition-in-body.sysml`: `enum def E { enum def F; }`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn an_enumeration_definition_in_an_enumeration_body_is_an_error_not_a_definition() {
    let source = include_str!("malformed/enumeration-definition/definition-in-body.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. one definition, E's, whole around the Error.
    assert_eq!(
        enumeration_definitions(&root),
        [whole_enumeration("E", "{ enum def F; }")],
        "only E is an EnumerationDefinition; F is not one"
    );

    // 2b. F's whole statement is an Error inside E's body, reported once over the Error.
    let written = source
        .find("\tenum def E { enum def F;")
        .map(|line| line + "\tenum def E { ".len())
        .expect("the fixture writes `enum def F;` inside E's body, on a tab-indented line");
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement builds an Error");
    assert_eq!(
        (
            error.text().to_string(),
            usize::from(error.text_range().start()),
            error.parent().map(|parent| parent.kind())
        ),
        (
            "enum def F;".to_owned(),
            written,
            Some(SyntaxKind::EnumerationBody)
        ),
        "the Error is F's whole statement, inside E's body"
    );
    assert_eq!(
        error_ranges(&parse),
        [error.text_range()],
        "one diagnostic, over the skipped statement: {:?}",
        parse.errors()
    );
}

/// What a malformed dependency case compares of each `Dependency`: its declaration as
/// text, its clients and suppliers as text, its `to`, and its body as text.
type DependencySummary = (
    Option<String>,
    Vec<String>,
    Option<String>,
    Vec<String>,
    Option<String>,
);

/// Every `Dependency` in `root`, read through its view.
fn dependencies(root: &SyntaxNode) -> Vec<DependencySummary> {
    let names = |names: &mut dyn Iterator<Item = QualifiedName>| {
        names
            .map(|name| name.syntax().text().to_string())
            .collect::<Vec<_>>()
    };
    root.descendants()
        .filter_map(Dependency::cast)
        .map(|dependency| {
            (
                dependency
                    .declaration()
                    .map(|declaration| declaration.text().to_string()),
                names(&mut dependency.clients()),
                dependency.to_keyword().map(|to| to.text().to_owned()),
                names(&mut dependency.suppliers()),
                dependency
                    .body()
                    .map(|body| body.syntax().text().to_string()),
            )
        })
        .collect()
}

/// The diagnostic's range, and the offset of `b` on the fixture's tab-indented `dependency
/// a b;` line.
fn missing_to_at(source: &str, parse: &sv2_syntax::Parse) -> (Vec<sv2_syntax::TextRange>, usize) {
    let written = source
        .find("\tdependency a b;")
        .map(|line| line + "\tdependency a ".len());
    (error_ranges(parse), written.unwrap_or_default())
}

/// `dependency/to-missing.kerml`: `dependency a b;`, then `dependency c to d;`, as `KerML`.
/// The header states what it pins and where the outcome comes from.
#[test]
fn a_kerml_dependency_with_no_to_still_splits_its_names_by_the_lists_read() {
    let source = include_str!("malformed/dependency/to-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two dependencies: the first `a` to `b` with no `to`; the second whole.
    let name = |text: &str| vec![text.to_owned()];
    assert_eq!(
        dependencies(&root),
        [
            (None, name("a"), None, name("b"), Some(";".to_owned())),
            (
                None,
                name("c"),
                Some("to".to_owned()),
                name("d"),
                Some(";".to_owned())
            ),
        ],
        "`a` is the client and `b` the supplier, though no `to` stands between them"
    );

    // 2b. reported, once, at `b`, where the `to` was expected.
    let (ranges, b) = missing_to_at(source, &parse);
    assert_eq!(
        ranges
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [b],
        "one diagnostic, at `b`: {:?}",
        parse.errors()
    );
}

/// `dependency/to-missing.sysml`: the same text as `SysML`. The header states what it pins
/// and where the outcome comes from.
#[test]
fn a_sysml_dependency_with_no_to_keeps_both_names_in_its_declaration() {
    let source = include_str!("malformed/dependency/to-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two dependencies whose names are their declarations', none their own.
    let declared = |text: &str| {
        (
            Some(text.to_owned()),
            Vec::new(),
            None,
            Vec::new(),
            Some(";".to_owned()),
        )
    };
    assert_eq!(
        dependencies(&root),
        [declared("a b"), declared("c to d")],
        "the names and the `to` are the declarations', so the Dependency answers none"
    );

    // 2b. reported, once, at `b`.
    let (ranges, b) = missing_to_at(source, &parse);
    assert_eq!(
        ranges
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [b],
        "one diagnostic, at `b`: {:?}",
        parse.errors()
    );
}

/// What a malformed metadata case compares of each `MetadataDefinition`: its `abstract`,
/// its extension keywords as text, its two keywords as written, and its definition's
/// declaration and body as text, empty where absent.
type MetadataSummary = (
    Option<String>,
    Vec<String>,
    Option<String>,
    Option<String>,
    String,
    String,
);

/// Every `MetadataDefinition` in `root`, read through its view, and through `Definition`'s
/// for the declaration and the body, which are the definition's and not this node's.
///
/// Written out rather than through `simple_definitions`: a metadata definition has no
/// prefix node, its `abstract` being its own token and its extension keywords its own
/// children (`SysML` 8.2.2.27).
fn metadata_definitions(root: &SyntaxNode) -> Vec<MetadataSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(MetadataDefinition::cast)
        .map(|metadata| {
            let definition = metadata.definition();
            (
                token(metadata.abstract_keyword()),
                metadata
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                token(metadata.metadata_keyword()),
                token(metadata.def_keyword()),
                text(
                    definition
                        .as_ref()
                        .and_then(Definition::declaration)
                        .map(|declaration| declaration.syntax().clone()),
                )
                .unwrap_or_default(),
                text(definition.as_ref().and_then(Definition::body)).unwrap_or_default(),
            )
        })
        .collect()
}

/// A whole `metadata def <name>` with no `abstract`, no extension keyword and `body`, as
/// [`metadata_definitions`] reads it.
fn whole_metadata(name: &str, body: &str) -> MetadataSummary {
    (
        None,
        Vec::new(),
        Some("metadata".to_owned()),
        Some("def".to_owned()),
        name.to_owned(),
        body.to_owned(),
    )
}

/// `metadata-definition/def-written-twice.sysml`: `metadata def def A;`, then `metadata
/// def B;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_metadata_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    let source = include_str!("malformed/metadata-definition/def-written-twice.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 3. two definitions: the first's declaration and body span nothing; B is whole.
    assert_eq!(
        metadata_definitions(&root),
        [whole_metadata("", ""), whole_metadata("B", ";")],
        "the first declares nothing and has no body; B is whole"
    );

    // 2a. the first owns exactly one `def`, the first one written, and nothing after it.
    let written = source
        .find("\tmetadata def def")
        .expect("the fixture writes `metadata def def`, tab-indented, below its header");
    let first_def = written + "\tmetadata ".len();
    let first = root
        .descendants()
        .find_map(MetadataDefinition::cast)
        .expect("two, so a first");
    assert_eq!(
        first
            .def_keyword()
            .map(|token| usize::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `metadata`"
    );
    assert_eq!(
        first.syntax().text().to_string(),
        "metadata def ",
        "the first holds its keywords and the space before its empty Definition"
    );

    // 2b. the second `def` is the Error's, and that was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", first_def + "def ".len()),
        "the Error opens with the second `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );
}

/// `metadata-definition/def-missing.sysml`: `metadata A def B;`, then `metadata def C;`.
/// The header states what it pins and where the outcome comes from.
#[test]
fn a_metadata_with_no_def_after_it_begins_no_metadata_definition() {
    let source = include_str!("malformed/metadata-definition/def-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. one definition, and it is C's.
    assert_eq!(
        metadata_definitions(&root),
        [whole_metadata("C", ";")],
        "only C writes `metadata def`, so only C is a MetadataDefinition"
    );

    // 2b. reported, once, on the `def` A's keyword was not followed by.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    let written = source
        .find("\tmetadata A def")
        .expect("the fixture writes `metadata A def`, tab-indented, below its header");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", written + "\tmetadata A ".len()),
        "the Error opens with the misplaced `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the misplaced `def`: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the first member holds the usage, not a half-built definition.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [
            SyntaxKind::Package,
            SyntaxKind::MetadataUsage,
            SyntaxKind::MetadataDefinition
        ],
        "the package, then A as a metadata usage, then C"
    );
}

/// `metadata-definition/variation-prefix.sysml`: `variation metadata def V;`. The header
/// states what it pins and where the outcome comes from.
#[test]
fn a_variation_before_a_metadata_definition_is_an_error_and_not_its_prefix() {
    let source = include_str!("malformed/metadata-definition/variation-prefix.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. one definition, V's, whole, with no `abstract` answering for `variation`.
    assert_eq!(
        metadata_definitions(&root),
        [whole_metadata("V", ";")],
        "V is whole, and owns neither `variation` nor an `abstract`"
    );

    // 2b. `variation` alone is the Error, reported once over it.
    let written = source
        .find("\tvariation metadata def V;")
        .map(|line| line + "\t".len())
        .expect("the fixture writes `variation metadata def V;` on a tab-indented line");
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement builds an Error");
    assert_eq!(
        (
            error.text().to_string(),
            usize::from(error.text_range().start())
        ),
        ("variation".to_owned(), written),
        "the Error is `variation`, where it was written"
    );
    assert_eq!(
        error_ranges(&parse),
        [error.text_range()],
        "one diagnostic, over the Error: {:?}",
        parse.errors()
    );

    // 3. the neighbour: the package's one member is V's definition, outside the Error.
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [SyntaxKind::Package, SyntaxKind::MetadataDefinition],
        "the package, then V"
    );
}

/// What a malformed extended case compares of each `ExtendedDefinition`: its basic prefix
/// and its extension keywords as text, its `def` as written, and its definition's
/// declaration and body as text, empty where absent.
type ExtendedSummary = (Option<String>, Vec<String>, Option<String>, String, String);

/// Every `ExtendedDefinition` in `root`, read through its view, and through `Definition`'s
/// for the declaration and the body, which are the definition's and not this node's.
fn extended_definitions(root: &SyntaxNode) -> Vec<ExtendedSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    root.descendants()
        .filter_map(ExtendedDefinition::cast)
        .map(|extended| {
            let definition = extended.definition();
            (
                text(extended.basic_prefix().map(|basic| basic.syntax().clone())),
                extended
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                extended.def_keyword().map(|token| token.text().to_owned()),
                text(
                    definition
                        .as_ref()
                        .and_then(Definition::declaration)
                        .map(|declaration| declaration.syntax().clone()),
                )
                .unwrap_or_default(),
                text(definition.as_ref().and_then(Definition::body)).unwrap_or_default(),
            )
        })
        .collect()
}

/// A whole `#X def <name>` with no basic prefix and `body`, as [`extended_definitions`]
/// reads it.
fn whole_extended(name: &str, body: &str) -> ExtendedSummary {
    (
        None,
        vec!["#X".to_owned()],
        Some("def".to_owned()),
        name.to_owned(),
        body.to_owned(),
    )
}

/// That `parse` holds exactly one `Error`, reading `text`, reported once over the whole
/// of it, and that the package's members are itself and one `ExtendedDefinition`.
#[expect(
    clippy::expect_used,
    reason = "test support only: the fixture is the test's, and an expectation it fails is \
              the test failing"
)]
fn assert_one_statement_error_beside_one_extended(parse: &sv2_syntax::Parse, text: &str) {
    let root = parse.syntax();
    let error = root
        .descendants()
        .find(|node| node.kind() == SyntaxKind::Error)
        .expect("recover_statement builds an Error");
    assert_eq!(
        error.text().to_string(),
        text,
        "the Error is the statement, up to and including its `;`"
    );
    assert_eq!(
        error_ranges(parse),
        [error.text_range()],
        "one diagnostic, over the Error: {:?}",
        parse.errors()
    );
    assert_eq!(
        members(&root)
            .iter()
            .filter_map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [SyntaxKind::Package, SyntaxKind::ExtendedDefinition],
        "the package, then B; the broken statement is an Error, not a member"
    );
}

/// `extended-definition/def-written-twice.sysml`: `#X def def A;`, then `#X def B;`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn an_extended_definition_owns_its_first_def_and_leaves_the_second_in_an_error() {
    let source = include_str!("malformed/extended-definition/def-written-twice.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 3. two definitions: the first keeps its `#X`, its declaration and body span
    // nothing; B is whole.
    assert_eq!(
        extended_definitions(&root),
        [whole_extended("", ""), whole_extended("B", ";")],
        "the first declares nothing and has no body; B is whole"
    );

    // 2a. the first owns exactly one `def`, the first one written, and nothing after it.
    let written = source
        .find("\t#X def def")
        .expect("the fixture writes `#X def def`, tab-indented, below its header");
    let first_def = written + "\t#X ".len();
    let first = root
        .descendants()
        .find_map(ExtendedDefinition::cast)
        .expect("two, so a first");
    assert_eq!(
        first
            .def_keyword()
            .map(|token| usize::from(token.text_range().start())),
        Some(first_def),
        "def_keyword() is the `def` written straight after `#X`"
    );
    assert_eq!(
        first.syntax().text().to_string(),
        "#X def ",
        "the first holds its keyword, its `def` and the space before its empty Definition"
    );

    // 2b. the second `def` is the Error's, and that was reported, once.
    let stray = first_error_token(&root).expect("recover_statement builds an Error");
    assert_eq!(
        (stray.text(), usize::from(stray.text_range().start())),
        ("def", first_def + "def ".len()),
        "the Error opens with the second `def`"
    );
    assert_eq!(
        error_ranges(&parse),
        [stray.text_range()],
        "one diagnostic, on the second `def`: {:?}",
        parse.errors()
    );
}

/// `extended-definition/extension-keyword-missing.sysml`: `def A;`, then `#X def B;`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn a_def_with_no_extension_keyword_begins_no_extended_definition() {
    let source = include_str!("malformed/extended-definition/extension-keyword-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);

    // 1 and 2a. one definition, and it is B's: A is a missing node, not one with no keyword.
    assert_eq!(
        extended_definitions(&parse.syntax()),
        [whole_extended("B", ";")],
        "only B writes a `#` keyword before `def`, so only B is an ExtendedDefinition"
    );

    // 2b and 3. A's statement is one Error, reported once; the package's member is B's.
    assert_one_statement_error_beside_one_extended(&parse, "def A;");
}

/// `extended-definition/basic-prefix-after-keyword.sysml`: `#X abstract def A;`, then `#X
/// def B;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_basic_prefix_after_an_extension_keyword_begins_no_extended_definition() {
    let source = include_str!("malformed/extended-definition/basic-prefix-after-keyword.sysml");
    let parse = trees::parsed(source, Language::SysMl);

    // 1 and 2a. one definition, B's, and no basic prefix answers for the misplaced one.
    assert_eq!(
        extended_definitions(&parse.syntax()),
        [whole_extended("B", ";")],
        "only B is an ExtendedDefinition, and it owns no `abstract`"
    );

    // 2b and 3. A's statement is one Error, reported once; the package's member is B's.
    assert_one_statement_error_beside_one_extended(&parse, "#X abstract def A;");
}

/// What a malformed filter-package case compares of each `FilterPackage`: its `KerML`
/// declaration and its `SysML` `FilterPackageImport` as text, and its members as text.
type FilterPackageSummary = (Option<String>, Option<String>, Vec<String>);

/// Every `FilterPackage` in `root`, read through its view.
fn filter_packages(root: &SyntaxNode) -> Vec<FilterPackageSummary> {
    root.descendants()
        .filter_map(FilterPackage::cast)
        .map(|filter| {
            (
                filter
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                filter
                    .filter_package_import()
                    .map(|import| import.text().to_string()),
                filter
                    .members()
                    .map(|member| member.text().to_string())
                    .collect(),
            )
        })
        .collect()
}

/// The two halves every `filter-package/condition-unclosed` case asserts beyond the
/// filter packages themselves: one diagnostic, at the first `;`, where the `]` was
/// expected (2b); and both imports still ending in their `;` bodies (3).
fn assert_unclosed_condition_reported(source: &str, parse: &sv2_syntax::Parse) {
    let semicolon = source
        .find("\tpublic import A::**[@S;")
        .map(|line| line + "\tpublic import A::**[@S".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the `]` was expected: {:?}",
        parse.errors()
    );
    assert_eq!(
        imports(&parse.syntax())
            .iter()
            .map(|import| import.body().map(|body| body.syntax().text().to_string()))
            .collect::<Vec<_>>(),
        [Some(";".to_owned()), Some(";".to_owned())],
        "both imports keep their `;` bodies"
    );
}

/// `filter-package/condition-unclosed.kerml`: `public import A::**[@S;`, then `public
/// import B::**[@T];`, as `KerML`. The header states what it pins and where the outcome
/// comes from.
#[test]
fn a_kerml_filter_with_an_unclosed_condition_ends_at_its_one_member() {
    let source = include_str!("malformed/filter-package/condition-unclosed.kerml");
    let parse = trees::parsed(source, Language::KerMl);

    // 1, 2a and 3. two filter packages, each with its own declaration: the first holds the
    // one member written, with no `]`; the second is whole.
    let declared =
        |name: &str, member: &str| (Some(name.to_owned()), None, vec![member.to_owned()]);
    assert_eq!(
        filter_packages(&parse.syntax()),
        [declared("A::**", "[@S"), declared("B::**", "[@T]")],
        "the first filter package ends at its unclosed member; the second is whole"
    );

    // 2b and 3.
    assert_unclosed_condition_reported(source, &parse);
}

/// `filter-package/condition-unclosed.sysml`: the same text as `SysML`. The header states
/// what it pins and where the outcome comes from.
#[test]
fn a_sysml_filter_with_an_unclosed_condition_ends_at_its_one_member() {
    let source = include_str!("malformed/filter-package/condition-unclosed.sysml");
    let parse = trees::parsed(source, Language::SysMl);

    // 1, 2a and 3. two filter packages whose imports are `FilterPackageImport`s, none
    // with a declaration of its own.
    let imported =
        |name: &str, member: &str| (None, Some(name.to_owned()), vec![member.to_owned()]);
    assert_eq!(
        filter_packages(&parse.syntax()),
        [imported("A::**", "[@S"), imported("B::**", "[@T]")],
        "the first filter package ends at its unclosed member; the second is whole"
    );

    // 2b and 3.
    assert_unclosed_condition_reported(source, &parse);
}

/// `feature/body-missing.kerml`: `feature f`, then `feature g;`. The header states what it
/// pins and where the outcome comes from.
#[test]
fn a_feature_with_no_body_keeps_a_zero_width_body_and_the_next_feature_is_whole() {
    let source = include_str!("malformed/feature/body-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two features, each with its keyword and declaration; the first body is
    // empty text, the second `;`.
    let read: Vec<(Option<String>, Option<String>, Option<String>)> = root
        .descendants()
        .filter_map(Feature::cast)
        .map(|feature| {
            (
                feature
                    .feature_keyword()
                    .map(|keyword| keyword.text().to_owned()),
                feature
                    .declaration()
                    .map(|declaration| declaration.text().to_string()),
                feature.body().map(|body| body.text().to_string()),
            )
        })
        .collect();
    let row = |name: &str, body: &str| {
        (
            Some("feature".to_owned()),
            Some(name.to_owned()),
            Some(body.to_owned()),
        )
    };
    assert_eq!(
        read,
        [row("f", ""), row("g", ";")],
        "the first body is present and empty; the second feature is whole"
    );

    // 2b. the empty body holds no token at all, and that was reported, once, at the second
    // `feature`.
    let first_body = root
        .descendants()
        .find_map(Feature::cast)
        .and_then(|feature| feature.body());
    assert_eq!(
        first_body.map(|body| body.children_with_tokens().count()),
        Some(0),
        "the zero-width body holds nothing"
    );
    let second = source
        .find("\tfeature g;")
        .map(|line| line + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the second `feature`: {:?}",
        parse.errors()
    );

    // 3. the package body still holds both members.
    assert_eq!(
        root.descendants()
            .find_map(PackageBody::cast)
            .map(|body| body.members().count()),
        Some(2),
        "both features are still members of the package body"
    );
}

/// `step/value-expression-missing.kerml`: `step s : B =;`, then `step t : B;`. The header
/// states what it pins and where the outcome comes from.
#[test]
fn a_step_whose_value_has_no_expression_keeps_the_equals_and_its_body() {
    let source = include_str!("malformed/step/value-expression-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two steps: the first's value part is the `=` alone, the second has none,
    // and both keep their declarations and `;` bodies.
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string());
    let steps: Vec<Step> = root.descendants().filter_map(Step::cast).collect();
    let read: Vec<[Option<String>; 3]> = steps
        .iter()
        .map(|step| {
            [
                text(step.declaration()),
                text(step.value_part()),
                text(step.body()),
            ]
        })
        .collect();
    let row = |name: &str, value: Option<&str>| {
        [
            Some(name.to_owned()),
            value.map(str::to_owned),
            Some(";".to_owned()),
        ]
    };
    assert_eq!(
        read,
        [row("s : B", Some("=")), row("t : B", None)],
        "the first value part is the `=` alone; the second step is whole"
    );

    // 2b. nothing beneath that value part is an expression: its one node is the
    // FeatureValue, holding the `=` token and no node.
    let below: Vec<SyntaxKind> = steps
        .first()
        .and_then(Step::value_part)
        .map(|value| {
            value
                .descendants()
                .skip(1)
                .map(|node| node.kind())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        below,
        [SyntaxKind::FeatureValue],
        "the value part holds a FeatureValue and no expression"
    );

    // 2c. reported, once, at the `;` after the `=`.
    let semicolon = source
        .find("\tstep s : B =;")
        .map(|line| line + "\tstep s : B =".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the expression was expected: {:?}",
        parse.errors()
    );
}

/// `connector/binary-target-missing.kerml`: `connector c from a to;`, then `connector d
/// from a to b;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_binary_connector_without_its_target_keeps_its_declaration_and_body() {
    let source = include_str!("malformed/connector/binary-target-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two connectors, both binary, both keeping their `;` bodies.
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string());
    let connectors: Vec<Connector> = root.descendants().filter_map(Connector::cast).collect();
    let read: Vec<[Option<String>; 4]> = connectors
        .iter()
        .map(|connector| {
            [
                connector
                    .declaration()
                    .map(|declaration| format!("{:?}", declaration.kind())),
                text(connector.declaration()),
                text(connector.value_part()),
                text(connector.body()),
            ]
        })
        .collect();
    let row = |declaration: &str| {
        [
            Some("BinaryConnectorDeclaration".to_owned()),
            Some(declaration.to_owned()),
            None,
            Some(";".to_owned()),
        ]
    };
    assert_eq!(
        read,
        [row("c from a to"), row("d from a to b")],
        "the first declaration stops at `to`; the second connector is whole"
    );

    // 2b. the first declaration's target end is present and spans no text.
    let ends: Vec<bool> = connectors
        .first()
        .and_then(Connector::declaration)
        .map(|declaration| {
            declaration
                .children()
                .filter(|child| child.kind() == SyntaxKind::ConnectorEndMember)
                .map(|end| end.text_range().is_empty())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        ends,
        [false, true],
        "two ends: the source `a`, and an empty target"
    );

    // 2c. reported, once, at the `;` after the `to`.
    let semicolon = source
        .find("\tconnector c from a to;")
        .map(|line| line + "\tconnector c from a to".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the target was expected: {:?}",
        parse.errors()
    );
}

/// `succession/target-missing.kerml`: `succession first a then;`, then `succession first a
/// then b;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_succession_without_its_target_keeps_its_declaration_and_body() {
    let source = include_str!("malformed/succession/target-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two successions, both keeping their `;` bodies.
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string());
    let successions: Vec<Succession> = root.descendants().filter_map(Succession::cast).collect();
    let read: Vec<[Option<String>; 2]> = successions
        .iter()
        .map(|succession| [text(succession.declaration()), text(succession.body())])
        .collect();
    let row = |declaration: &str| [Some(declaration.to_owned()), Some(";".to_owned())];
    assert_eq!(
        read,
        [row("first a then"), row("first a then b")],
        "the first declaration stops at `then`; the second succession is whole"
    );

    // 2b. the first declaration's target end is present and spans no text.
    let ends: Vec<bool> = successions
        .first()
        .and_then(Succession::declaration)
        .map(|declaration| {
            declaration
                .children()
                .filter(|child| child.kind() == SyntaxKind::ConnectorEndMember)
                .map(|end| end.text_range().is_empty())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        ends,
        [false, true],
        "two ends: the source `a`, and an empty target"
    );

    // 2c. reported, once, at the `;` after the `then`.
    let semicolon = source
        .find("\tsuccession first a then;")
        .map(|line| line + "\tsuccession first a then".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the target was expected: {:?}",
        parse.errors()
    );
}

/// `binding-connector/target-missing.kerml`: `binding of a =;`, then `binding of a = b;`.
/// The header states what it pins and where the outcome comes from.
#[test]
fn a_binding_connector_without_its_second_end_keeps_its_declaration_and_body() {
    let source = include_str!("malformed/binding-connector/target-missing.kerml");
    let parse = trees::parsed(source, Language::KerMl);
    let root = parse.syntax();

    // 1, 2a and 3. two binding connectors, both keeping their `;` bodies.
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string());
    let bindings: Vec<BindingConnector> = root
        .descendants()
        .filter_map(BindingConnector::cast)
        .collect();
    let read: Vec<[Option<String>; 2]> = bindings
        .iter()
        .map(|binding| [text(binding.declaration()), text(binding.body())])
        .collect();
    let row = |declaration: &str| [Some(declaration.to_owned()), Some(";".to_owned())];
    assert_eq!(
        read,
        [row("of a ="), row("of a = b")],
        "the first declaration stops at `=`; the second binding connector is whole"
    );

    // 2b. the first declaration's second end is present and spans no text.
    let ends: Vec<bool> = bindings
        .first()
        .and_then(BindingConnector::declaration)
        .map(|declaration| {
            declaration
                .children()
                .filter(|child| child.kind() == SyntaxKind::ConnectorEndMember)
                .map(|end| end.text_range().is_empty())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        ends,
        [false, true],
        "two ends: the first `a`, and an empty second"
    );

    // 2c. reported, once, at the `;` after the `=`.
    let semicolon = source
        .find("\tbinding of a =;")
        .map(|line| line + "\tbinding of a =".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the second end was expected: {:?}",
        parse.errors()
    );
}

/// `comment/body-missing.sysml`: `comment c about A` with no body, then `comment d /* d
/// */`. The header states what it pins and where the outcome comes from.
#[test]
fn a_comment_without_its_body_reports_none_and_leaves_the_next_whole() {
    let source = include_str!("malformed/comment/body-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two comments: the first keeps its name and annotation and has no body,
    // the second is whole.
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    let read: Vec<[Option<String>; 3]> = root
        .descendants()
        .filter_map(Comment::cast)
        .map(|comment| {
            [
                comment
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                Some(
                    comment
                        .annotations()
                        .map(|annotation| annotation.text().to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                token(comment.body()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [
            [Some("c".to_owned()), Some("A".to_owned()), None],
            [
                Some("d".to_owned()),
                Some(String::new()),
                Some("/* d */".to_owned())
            ],
        ],
        "the first comment has no body; the second is whole"
    );

    // 2b. reported, once, at the second `comment`.
    let second = source
        .find("\tcomment d")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the `comment` where the body was expected: {:?}",
        parse.errors()
    );
}

/// `documentation/body-missing.sysml`: `doc d` with no body, then `doc e /* e */`. The
/// header states what it pins and where the outcome comes from.
#[test]
fn a_documentation_comment_without_its_body_reports_none_and_leaves_the_next_whole() {
    let source = include_str!("malformed/documentation/body-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two documentation comments: the first keeps its name and has no body,
    // the second is whole.
    let read: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(Documentation::cast)
        .map(|documentation| {
            [
                documentation
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                documentation.body().map(|body| body.text().to_owned()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [
            [Some("d".to_owned()), None],
            [Some("e".to_owned()), Some("/* e */".to_owned())],
        ],
        "the first has no body; the second is whole"
    );

    // 2b. reported, once, at the second `doc`.
    let second = source.find("\tdoc e").map(|at| at + 1).unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the `doc` where the body was expected: {:?}",
        parse.errors()
    );
}

/// `textual-representation/language-missing.sysml`: `rep r language /* x */` with no
/// language name, then `language "y" /* y */`. The header states what it pins and where
/// the outcome comes from.
#[test]
fn a_textual_representation_without_its_language_reports_none_and_keeps_its_body() {
    let source = include_str!("malformed/textual-representation/language-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two textual representations: the first keeps its name and its body and
    // has no language name, the second is whole.
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<[Option<String>; 3]> = root
        .descendants()
        .filter_map(TextualRepresentation::cast)
        .map(|representation| {
            [
                representation
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                text(representation.language()),
                text(representation.body()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [
            [Some("r".to_owned()), None, Some("/* x */".to_owned())],
            [None, Some("\"y\"".to_owned()), Some("/* y */".to_owned())],
        ],
        "the first has no language name; the second is whole"
    );

    // 2b. reported, once, at the first body.
    // Anchored on the code line: the header quotes `/* x */` too.
    let body = source
        .find("\trep r language /* x */")
        .map(|at| at + "\trep r language ".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [body],
        "one diagnostic, at the body where the language name was expected: {:?}",
        parse.errors()
    );
}

/// `basic-definition-prefix/both-written.sysml`: `variation abstract part def B;`, then
/// `abstract part def C;`. The header states what it pins and where the outcome comes
/// from.
#[test]
fn a_definition_written_with_both_basic_prefixes_keeps_only_the_second() {
    let source = include_str!("malformed/basic-definition-prefix/both-written.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());

    // 1 and 2a. two prefixes, each `abstract` alone: the first does not claim the
    // `variation` written before it.
    let prefixes: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(BasicDefinitionPrefix::cast)
        .map(|prefix| {
            [
                text(prefix.abstract_keyword()),
                text(prefix.variation_keyword()),
            ]
        })
        .collect();
    assert_eq!(
        prefixes,
        [
            [Some("abstract".to_owned()), None],
            [Some("abstract".to_owned()), None],
        ],
        "two `abstract` prefixes, and no `variation` claimed"
    );

    // 3. the neighbours: each part definition's prefix still holds its basic prefix, and
    // the declarations still name `B` and `C`.
    let definitions: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(PartDefinition::cast)
        .map(|definition| {
            [
                definition
                    .prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                definition
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            ]
        })
        .collect();
    assert_eq!(
        definitions,
        [
            [Some("abstract".to_owned()), Some("B".to_owned())],
            [Some("abstract".to_owned()), Some("C".to_owned())],
        ],
        "both part definitions keep their prefix and their name"
    );

    // 2b. reported, once, at `variation`.
    let variation = source
        .find("\tvariation abstract")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [variation],
        "one diagnostic, at the `variation` no member begins at: {:?}",
        parse.errors()
    );
}

/// Each part definition under `root`: whether its prefix is individual, whether that
/// prefix answers a membership it holds itself, and the declaration, as text.
fn individual_part_definitions(root: &SyntaxNode) -> Vec<(bool, bool, Option<String>)> {
    root.descendants()
        .filter_map(PartDefinition::cast)
        .map(|definition| {
            let prefix = definition.prefix();
            (
                prefix
                    .as_ref()
                    .is_some_and(OccurrenceDefinitionPrefix::is_individual),
                prefix
                    .as_ref()
                    .and_then(OccurrenceDefinitionPrefix::multiplicity)
                    .is_some_and(|member| {
                        member.syntax().parent().as_ref() == prefix.as_ref().map(AstNode::syntax)
                    }),
                definition
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect()
}

/// `empty-multiplicity-member/individual-written-twice.sysml`: `individual individual part
/// def A;`, then `individual part def B;`. The header states what it pins and where the
/// outcome comes from.
#[test]
fn a_doubled_individual_brings_no_second_empty_multiplicity() {
    let source = include_str!("malformed/empty-multiplicity-member/individual-written-twice.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1 and 2a. two memberships, each held by a prefix and each holding its one empty
    // multiplicity; the `Error` holding the stray `individual` holds none.
    let members: Vec<(Option<SyntaxKind>, bool)> = root
        .descendants()
        .filter_map(EmptyMultiplicityMember::cast)
        .map(|member| {
            (
                member.syntax().parent().map(|parent| parent.kind()),
                member.empty_multiplicity().is_some(),
            )
        })
        .collect();
    let prefix = Some(SyntaxKind::OccurrenceDefinitionPrefix);
    assert_eq!(
        members,
        [(prefix, true), (prefix, true)],
        "two memberships, one per prefix, none for the stray `individual`"
    );

    // 3. the neighbours: each prefix is individual and answers its own membership, and
    // the declarations still name `A` and `B`.
    let definitions = individual_part_definitions(&root);
    assert_eq!(
        definitions,
        [
            (true, true, Some("A".to_owned())),
            (true, true, Some("B".to_owned())),
        ],
        "both part definitions keep their individual prefix, membership and name"
    );

    // 2b. reported, once, at the first `individual`.
    let first = source
        .find("\tindividual individual")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [first],
        "one diagnostic, at the `individual` no member begins at: {:?}",
        parse.errors()
    );
}

/// `definition-declaration/specializes-missing.sysml`: `part def A Vehicle;`, then
/// `part def B :> C;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_supertype_without_specializes_is_no_subclassification_part() {
    let source = include_str!("malformed/definition-declaration/specializes-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two declarations: the first names `A` and specializes nothing; the
    // second is whole.
    let read: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(DefinitionDeclaration::cast)
        .map(|declaration| {
            [
                declaration
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                declaration
                    .subclassification_part()
                    .map(|part| part.text().to_string()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [
            [Some("A".to_owned()), None],
            [Some("B".to_owned()), Some(":> C".to_owned())],
        ],
        "the first specializes nothing; the second is whole"
    );

    // 2b. reported, once, at `Vehicle`.
    // Anchored on the code line: the header quotes `A Vehicle;` too.
    let vehicle = source
        .find("\tpart def A Vehicle;")
        .map(|at| at + "\tpart def A ".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [vehicle],
        "one diagnostic, at the supertype written without `:>`: {:?}",
        parse.errors()
    );
}

/// `requirement-body/terminator-missing.sysml`: `requirement def R` with neither `;` nor
/// `{`, then `requirement def S;`. The header states what it pins and where the outcome
/// comes from.
#[test]
fn a_requirement_body_with_no_terminator_is_present_and_empty() {
    let source = include_str!("malformed/requirement-body/terminator-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two definitions: the first named `R` with an empty body, the second
    // whole. Each row is the declaration, then the body's `;`, `{`, items and `}`.
    let read: Vec<(Option<String>, [Option<String>; 3], usize)> = root
        .descendants()
        .filter_map(sv2_ast::RequirementDefinition::cast)
        .map(|definition| {
            let body = definition.body();
            let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                [
                    body.as_ref().and_then(|body| token(body.semicolon_token())),
                    body.as_ref().and_then(|body| token(body.l_brace_token())),
                    body.as_ref().and_then(|body| token(body.r_brace_token())),
                ],
                body.map_or(0, |body| body.items().count()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("R".to_owned()), [None, None, None], 0),
            (Some("S".to_owned()), [Some(";".to_owned()), None, None], 0),
        ],
        "the first body is empty; the second is a `;`"
    );
    let first_body = root
        .descendants()
        .find_map(sv2_ast::RequirementBody::cast)
        .map(|body| body.syntax().text_range().is_empty());
    assert_eq!(
        first_body,
        Some(true),
        "the first body is present and zero width"
    );

    // 2b. reported, once, at the second `requirement`.
    // Anchored on the code line: the header quotes `requirement def S;` too.
    let second = source
        .find("\trequirement def S;")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the definition the body found instead of `;` or `{{`: {:?}",
        parse.errors()
    );
}

/// `view-definition-body/terminator-missing.sysml`: `view def R` with neither `;` nor
/// `{`, then `view def S;`. The header states what it pins and where the outcome comes
/// from.
#[test]
fn a_view_definition_body_with_no_terminator_is_present_and_empty() {
    let source = include_str!("malformed/view-definition-body/terminator-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two definitions: the first named `R` with an empty body, the second
    // whole. Each row is the declaration, then the body's `;`, `{` and `}`, and its items.
    let read: Vec<(Option<String>, [Option<String>; 3], usize)> = root
        .descendants()
        .filter_map(sv2_ast::ViewDefinition::cast)
        .map(|definition| {
            let body = definition.body();
            let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                [
                    body.as_ref().and_then(|body| token(body.semicolon_token())),
                    body.as_ref().and_then(|body| token(body.l_brace_token())),
                    body.as_ref().and_then(|body| token(body.r_brace_token())),
                ],
                body.map_or(0, |body| body.items().count()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("R".to_owned()), [None, None, None], 0),
            (Some("S".to_owned()), [Some(";".to_owned()), None, None], 0),
        ],
        "the first body is empty; the second is a `;`"
    );
    let first_body = root
        .descendants()
        .find_map(sv2_ast::ViewDefinitionBody::cast)
        .map(|body| body.syntax().text_range().is_empty());
    assert_eq!(
        first_body,
        Some(true),
        "the first body is present and zero width"
    );

    // 2b. reported, once, at the second `view`.
    // Anchored on the code line: the header quotes `view def S;` too.
    let second = source
        .find("\tview def S;")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the definition the body found instead of `;` or `{{`: {:?}",
        parse.errors()
    );
}

/// `succession-as-usage/target-end-missing.sysml`: `first a then ;`, then
/// `first c then d;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_succession_with_no_target_has_an_empty_target_end() {
    let source = include_str!("malformed/succession-as-usage/target-end-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two successions, each read as its keywords, its source end, its
    // target end and its body.
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<[Option<String>; 5]> = root
        .descendants()
        .filter_map(sv2_ast::SuccessionAsUsage::cast)
        .map(|succession| {
            [
                token(succession.first_keyword()),
                text(succession.source_end()),
                token(succession.then_keyword()),
                text(succession.target_end()),
                text(succession.body()),
            ]
        })
        .collect();
    let row = |cells: [&str; 5]| cells.map(|cell| Some(cell.to_owned()));
    assert_eq!(
        read,
        [
            row(["first", "a", "then", "", ";"]),
            row(["first", "c", "then", "d", ";"]),
        ],
        "the first target end is empty; the second succession is whole"
    );

    // 2b. reported, once, at the `;` where the target's name should be.
    // Anchored on the code line: the header quotes `first a then ;` too.
    let semicolon = source
        .find("\tfirst a then ;")
        .map(|at| at + "\tfirst a then ".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the target end should be: {:?}",
        parse.errors()
    );
}

/// `binding-connector-as-usage/equals-missing.sysml`: `bind a ;`, then `bind c = d;`.
/// The header states what it pins and where the outcome comes from.
#[test]
fn a_binding_with_no_equals_has_no_equals_and_an_empty_second_end() {
    let source = include_str!("malformed/binding-connector-as-usage/equals-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two bindings, each read as its keyword, its first end, its `=`, its
    // second end and its body.
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<[Option<String>; 5]> = root
        .descendants()
        .filter_map(sv2_ast::BindingConnectorAsUsage::cast)
        .map(|binding| {
            [
                token(binding.bind_keyword()),
                text(binding.source_end()),
                token(binding.eq_token()),
                text(binding.target_end()),
                text(binding.body()),
            ]
        })
        .collect();
    let some = |cell: &str| Some(cell.to_owned());
    assert_eq!(
        read,
        [
            [some("bind"), some("a"), None, some(""), some(";")],
            [some("bind"), some("c"), some("="), some("d"), some(";")],
        ],
        "the first binding has no `=` and an empty second end; the second is whole"
    );

    // 2b. reported, once, at the `;` where the `=` should be.
    // Anchored on the code line: the header quotes `bind a ;` too.
    let semicolon = source
        .find("\tbind a ;")
        .map(|at| at + "\tbind a ".len())
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [semicolon],
        "one diagnostic, at the `;` where the `=` should be: {:?}",
        parse.errors()
    );
}

/// `action-body/terminator-missing.sysml`: `action def R` with neither `;` nor `{`, then
/// `action def S;`. The header states what it pins and where the outcome comes from.
#[test]
fn an_action_body_with_no_terminator_is_present_and_empty() {
    let source = include_str!("malformed/action-body/terminator-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two definitions: the first named `R` with an empty body, the second
    // whole. Each row is the declaration, then the body's `;`, `{` and `}`, and its items.
    let read: Vec<(Option<String>, [Option<String>; 3], usize)> = root
        .descendants()
        .filter_map(sv2_ast::ActionDefinition::cast)
        .map(|definition| {
            let body = definition.body();
            let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                [
                    body.as_ref().and_then(|body| token(body.semicolon_token())),
                    body.as_ref().and_then(|body| token(body.l_brace_token())),
                    body.as_ref().and_then(|body| token(body.r_brace_token())),
                ],
                body.map_or(0, |body| body.items().count()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("R".to_owned()), [None, None, None], 0),
            (Some("S".to_owned()), [Some(";".to_owned()), None, None], 0),
        ],
        "the first body is empty; the second is a `;`"
    );
    let first_body = root
        .descendants()
        .find_map(sv2_ast::ActionBody::cast)
        .map(|body| body.syntax().text_range().is_empty());
    assert_eq!(
        first_body,
        Some(true),
        "the first body is present and zero width"
    );

    // 2b. reported, once, at the second `action`.
    // Anchored on the code line: the header quotes `action def S;` too.
    let second = source
        .find("\taction def S;")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the definition the body found instead of `;` or `{{`: {:?}",
        parse.errors()
    );
}

/// `calculation-body/terminator-missing.sysml`: `calc def R` with neither `;` nor `{`,
/// then `calc def S;`. The header states what it pins and where the outcome comes from.
#[test]
fn a_calculation_body_with_no_terminator_is_present_and_empty() {
    let source = include_str!("malformed/calculation-body/terminator-missing.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. two definitions: the first named `R` with an empty body, the second
    // whole. Each row is the declaration, then the body's `;`, `{` and `}`, and whether it
    // has a body part.
    let read: Vec<(Option<String>, [Option<String>; 3], bool)> = root
        .descendants()
        .filter_map(sv2_ast::CalculationDefinition::cast)
        .map(|definition| {
            let body = definition.body();
            let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                [
                    body.as_ref().and_then(|body| token(body.semicolon_token())),
                    body.as_ref().and_then(|body| token(body.l_brace_token())),
                    body.as_ref().and_then(|body| token(body.r_brace_token())),
                ],
                body.is_some_and(|body| body.body_part().is_some()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("R".to_owned()), [None, None, None], false),
            (
                Some("S".to_owned()),
                [Some(";".to_owned()), None, None],
                false
            ),
        ],
        "the first body is empty; the second is a `;`"
    );
    let first_body = root
        .descendants()
        .find_map(sv2_ast::CalculationBody::cast)
        .map(|body| body.syntax().text_range().is_empty());
    assert_eq!(
        first_body,
        Some(true),
        "the first body is present and zero width"
    );

    // 2b. reported, once, at the second `calc`.
    // Anchored on the code line: the header quotes `calc def S;` too.
    let second = source
        .find("\tcalc def S;")
        .map(|at| at + 1)
        .unwrap_or_default();
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [second],
        "one diagnostic, at the definition the body found instead of `;` or `{{`: {:?}",
        parse.errors()
    );
}

/// `case-body/unclosed.sysml`: an analysis definition at the root whose body holds a
/// subject and a result expression and has no `}`. The header states what it pins and
/// where the outcome comes from.
#[test]
fn an_unclosed_case_body_has_no_closing_brace_and_keeps_its_contents() {
    let source = include_str!("malformed/case-body/unclosed.sysml");
    let parse = trees::parsed(source, Language::SysMl);
    let root = parse.syntax();

    // 1, 2a and 3. one definition, `R`, whose body has its `{`, no `}`, one subject item
    // and the result expression `v.m`.
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<ReadCaseBody> = root
        .descendants()
        .filter_map(sv2_ast::AnalysisCaseDefinition::cast)
        .map(|definition| {
            let body = definition.body();
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                [
                    body.as_ref().and_then(|body| token(body.semicolon_token())),
                    body.as_ref().and_then(|body| token(body.l_brace_token())),
                    body.as_ref().and_then(|body| token(body.r_brace_token())),
                ],
                body.as_ref()
                    .map(|body| body.items().map(|item| item.kind()).collect())
                    .unwrap_or_default(),
                body.and_then(|body| body.result_expression_member())
                    .map(|result| result.text().to_string()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("R".to_owned()),
            [None, Some("{".to_owned()), None],
            vec![SyntaxKind::SubjectMember],
            Some("v.m".to_owned()),
        )],
        "the body is unclosed and still holds its subject and its result expression"
    );

    // 2b. reported, once, at the end of the file, where the `}` should be.
    assert_eq!(
        error_ranges(&parse)
            .iter()
            .map(|range| usize::from(range.start()))
            .collect::<Vec<_>>(),
        [source.len()],
        "one diagnostic, at the end of the file: {:?}",
        parse.errors()
    );
}

/// A case definition read: its declaration, its body's `;`, `{` and `}`, its items' kinds
/// and its result expression.
type ReadCaseBody = (
    Option<String>,
    [Option<String>; 3],
    Vec<SyntaxKind>,
    Option<String>,
);
