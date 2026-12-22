// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! Well-formed cases: one read from the pinned corpus, one written to isolate a
//! distinction the corpus does not happen to contain.
//!
//! Expectations come from the corpus file's own text or from a cited clause, never from
//! what an accessor printed (`.claude/rules/tests.md`). The sweep already asserts every
//! accessor's differential over all 610 trees; what a case here adds is a named,
//! human-checkable statement, so a defect reads as "`PrivateImportTest` has four imports
//! and we found three" rather than as a failure at tree 412.
//!
//! A hand-written case earns its place only when no pinned file distinguishes the two
//! behaviours. `an_import_does_not_claim_an_all_from_its_filter_expression` is here
//! because mutating `is_import_all` to read descendants instead of direct children
//! passed the whole sweep: nothing in 610 trees writes `all` below an import without
//! writing one above it, so the corpus cannot tell a correct accessor from that one.

mod trees;

use sv2_ast::{
    AliasMember, AstNode, AttributeDefinition, ElementFilterMember, Import, MemberPrefix,
    PackageMember, PartDefinition,
};
use sv2_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};

/// The file the frozen grammar unit cites as evidence for the optional `all`
/// (`.claude/state/grammar/units/Import.json`, evidence[2]).
const PRIVATE_IMPORT_TEST: &str = "vendor/corpus/sysml/src/examples/Import Tests/\
                                   PrivateImportTest.sysml";

/// Eight lines holding a `PackageMember` beside the two other memberships that stand at
/// the same position in a package body, which is what makes it useful.
const PACKAGE_EXAMPLE: &str = "vendor/corpus/sysml/src/training/01. Packages/\
                               Package Example.sysml";

/// Twenty-two lines carrying all three visibility keywords, under several different
/// membership productions.
const ITEM_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/ItemTest.sysml";

#[expect(
    clippy::panic,
    reason = "test support only; an unreadable pinned corpus file means this test \
              cannot run at all, and saying which file is the whole diagnosis"
)]
fn tree_of(relative: &str) -> SyntaxNode {
    let path = trees::workspace().join(relative);
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("the pinned corpus file {relative} must be readable: {e}"));
    trees::tree(&source, trees::language_of(&path))
}

/// `PrivateImportTest.sysml` writes four imports, and exactly one of them is an
/// `import all`.
///
/// Read off the file, in source order:
///
/// ```text
///   package P2 { private import P1::*; }        private, not all
///   public import P2::*;                        public,  not all
///   private import P3::*;                       private, not all
///   package P4 { public import all P2::*; }     public,  ALL
/// ```
///
/// This is the shape the clause states — `visibility = VisibilityIndicator 'import'
/// ( isImportAll ?= 'all' )? ImportDeclaration RelationshipBody`, `SysML` 8.2.2.5.1
/// and `KerML` 8.2.3.4.2 — with the visibility written every time, which makes it
/// evidence that the visibility is mandatory rather than merely common.
#[test]
fn private_import_test_writes_four_imports_one_of_them_import_all() {
    let root = tree_of(PRIVATE_IMPORT_TEST);
    let imports: Vec<Import> = root.descendants().filter_map(Import::cast).collect();

    assert_eq!(imports.len(), 4, "the file writes four imports");

    let visibilities: Vec<String> = imports
        .iter()
        .map(|import| {
            import
                .visibility()
                .and_then(|visibility| visibility.keyword())
                .map_or_else(|| "<none>".to_owned(), |token| token.text().to_string())
        })
        .collect();
    assert_eq!(
        visibilities,
        ["private", "public", "private", "public"],
        "the visibilities, in source order, as the file writes them"
    );

    let all: Vec<bool> = imports.iter().map(Import::is_import_all).collect();
    assert_eq!(
        all,
        [false, false, false, true],
        "only the import in package P4 is written `import all`"
    );

    // Every import here is well formed, so every part the production states is present
    // and carries text. This is the half the malformed case cannot assert: there, the
    // declaration is present and empty, and a test that only ever saw that state would
    // not notice an accessor which returned an empty node for every import in the repository.
    for (index, import) in imports.iter().enumerate() {
        let declaration = import
            .declaration()
            .unwrap_or_else(|| panic!("import {index} must have a declaration"));
        // `cast` guarantees the kind, so assert what it cannot: the alternative is
        // there, and the declaration spans something.
        assert!(
            declaration.imported().is_some(),
            "import {index} wraps an alternative"
        );
        assert!(
            declaration.syntax().text_range().len() > 0.into(),
            "import {index} names something, so its declaration cannot be zero width"
        );
        let body = import
            .body()
            .unwrap_or_else(|| panic!("import {index} must have a relationship body"));
        // `cast` guarantees the kind, so assert what it cannot: which alternative this
        // body is, read from the token that closed it, and that it owns nothing.
        assert_eq!(
            body.terminator().map(|token| token.kind()),
            Some(SyntaxKind::Semicolon),
            "every import in this file closes with a semicolon rather than a braced body"
        );
        assert_eq!(body.elements().count(), 0, "a `;` body owns nothing");
    }
}

/// An import's `all` is its own, and an `all` written inside its filter expression is
/// not it.
///
/// Two clauses, two different `all`s, and the accessor must not confuse them:
///
/// - `Import = visibility = VisibilityIndicator 'import' ( isImportAll ?= 'all' )?
///   ImportDeclaration RelationshipBody` — `SysML` 8.2.2.5.1, `KerML` 8.2.3.4.2. The
///   `all` that sets `isImportAll` stands between `import` and the declaration;
/// - `ExtentExpression : OperatorExpression = operator = 'all'
///   ownedRelationship += TypeReferenceMember` — `KerML` 8.2.5.8.1. Here `all` is an
///   operator inside an expression, and a `FilterPackageMember` is
///   `'[' ownedRelatedElement += OwnedExpression ']'` (`SysML` 8.2.2.5.1), so such an
///   expression is reachable **inside** an import's own declaration.
///
/// `public import A::*[all B];` therefore writes exactly one `all`, and it belongs to the
/// extent expression, not to the import. `isImportAll` is false. Reading the import's
/// descendants rather than its direct children inverts that, and the pinned corpus
/// cannot catch it, because no file there writes this shape.
#[test]
fn an_import_does_not_claim_an_all_from_its_filter_expression() {
    const FILTERED: &str = "public import A::*[all B];";

    let parse = trees::parsed(FILTERED, sv2_syntax::Language::SysMl);
    assert!(
        parse.errors().is_empty(),
        "the clauses admit this text, so a diagnostic here is the parser disagreeing \
         with them, not the test being wrong: {:?}",
        parse.errors()
    );
    let root = parse.syntax();

    let imports: Vec<Import> = root.descendants().filter_map(Import::cast).collect();
    assert_eq!(imports.len(), 1, "one import is written");
    let import = &imports[0];

    // The premise: there IS an `all` inside this import, so the test is not vacuous. If
    // the parser ever stopped putting the extent expression under the import, this would
    // fail and say so, rather than the case silently proving nothing.
    let all_below = import
        .syntax()
        .descendants_with_tokens()
        .filter_map(sv2_syntax::SyntaxElement::into_token)
        .any(|token| token.kind() == SyntaxKind::KwAll);
    assert!(
        all_below,
        "the extent expression's `all` must be inside the import, or this case cannot \
         distinguish direct children from descendants"
    );

    // And the claim: it is not the import's own.
    assert!(
        !import.is_import_all(),
        "the `all` here is the extent expression's operator (KerML 8.2.5.8.1), not the \
         import's isImportAll (SysML 8.2.2.5.1)"
    );
}

/// `Package Example.sysml` writes two package members, and four things that are not
/// package members although they sit in the same position and share its prefix shape.
///
/// Read off the file, which is eight lines whole:
///
/// ```text
///   package 'Package Example' {            PackageMember, no visibility
///       public import ISQ::TorqueValue;    Import
///       private import ScalarValues::*;    Import
///       private part def Automobile;       PackageMember, private
///       public alias Car for Automobile;   AliasMember
///       alias Torque for ISQ::TorqueValue; AliasMember
///   }
/// ```
///
/// `PackageBodyElement` admits all three kinds (`SysML` 8.2.2.5.1), and `Import`,
/// `AliasMember` and `PackageMember` each open with a `MemberPrefix` or a visibility — so
/// a cast that went by shape rather than by kind would collect six "members" here instead
/// of two. That is what this file is for, and no hand-written input would do it as well:
/// these are the real neighbours, in a real file, in the order a real author wrote them.
///
/// It also pins both prefix states against one another. The outer package is written with
/// no visibility, so its prefix is present and **zero width**; `Automobile` is written
/// `private`, so its prefix carries a `VisibilityIndicator`. A test that saw only one of
/// those would not notice an accessor that always returned the same thing.
#[test]
fn package_example_writes_two_members_beside_other_memberships() {
    let root = tree_of(PACKAGE_EXAMPLE);
    let members: Vec<PackageMember> = root.descendants().filter_map(PackageMember::cast).collect();

    assert_eq!(
        members.len(),
        2,
        "the outer package and `private part def Automobile;` are the package members; \
         the imports and aliases are not, although they stand in the same place"
    );

    // The elements, by the kind each alternation resolved to. `DefinitionElement` and
    // `UsageElement` build no node, so these are the concrete elements.
    let elements: Vec<SyntaxKind> = members
        .iter()
        .map(|member| {
            member
                .element()
                .map_or(SyntaxKind::Error, |element| element.kind())
        })
        .collect();
    assert_eq!(
        elements,
        [SyntaxKind::Package, SyntaxKind::PartDefinition],
        "the outer member owns the package; the inner one owns the part definition"
    );

    // Both prefix states, in one file: empty for the package, `private` for the part
    // definition. The node is present in both cases, by deliberate choice in the parser.
    let prefixes: Vec<String> = members
        .iter()
        .map(|member| {
            member.prefix().map_or_else(
                || "<none>".to_owned(),
                |prefix| prefix.syntax().text().to_string(),
            )
        })
        .collect();
    assert_eq!(
        prefixes,
        ["", "private"],
        "a member written without a visibility has an empty prefix, not an absent one"
    );

    // And the neighbours really are there, so the count above is a discrimination rather
    // than an accident of a file that happens to hold two of something.
    let kinds: Vec<SyntaxKind> = root.descendants().map(|node| node.kind()).collect();
    let count = |want: SyntaxKind| kinds.iter().filter(|kind| **kind == want).count();
    assert_eq!(count(SyntaxKind::Import), 2, "two imports are written");
    assert_eq!(count(SyntaxKind::AliasMember), 2, "two aliases are written");
}

/// The two aliases `Package Example.sysml` writes, one with a visibility and one without,
/// one target qualified and one not.
///
/// ```text
///   public alias Car for Automobile;      public,  target Automobile
///   alias Torque for ISQ::TorqueValue;    no visibility, target ISQ::TorqueValue
/// ```
///
/// Both name slots behave the same way in the pinned corpus — every alias in all 311
/// files writes a member name and no short name — so this file pins the ordinary shape
/// and `an_alias_short_name_is_the_one_inside_the_brackets` pins the rest.
#[test]
fn package_example_writes_two_aliases_one_qualified() {
    let root = tree_of(PACKAGE_EXAMPLE);
    let aliases: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();

    assert_eq!(aliases.len(), 2, "the file writes two aliases");

    let named: Vec<String> = aliases
        .iter()
        .map(|alias| {
            alias
                .name()
                .map_or_else(|| "<none>".to_owned(), |token| token.text().to_owned())
        })
        .collect();
    assert_eq!(
        named,
        ["Car", "Torque"],
        "the member names, in source order"
    );

    assert!(
        aliases.iter().all(|alias| alias.short_name().is_none()),
        "no alias in the pinned corpus writes a short name"
    );

    let targets: Vec<String> = aliases
        .iter()
        .map(|alias| {
            alias.target().map_or_else(
                || "<none>".to_owned(),
                |target| target.syntax().text().to_string(),
            )
        })
        .collect();
    assert_eq!(
        targets,
        ["Automobile", "ISQ::TorqueValue"],
        "the second target is qualified, so a target accessor that stopped at the first \
         name would read `ISQ` and not notice"
    );

    let prefixes: Vec<String> = aliases
        .iter()
        .map(|alias| {
            alias.prefix().map_or_else(
                || "<none>".to_owned(),
                |prefix| prefix.syntax().text().to_string(),
            )
        })
        .collect();
    assert_eq!(
        prefixes,
        ["public", ""],
        "one is written public, one is bare"
    );
}

/// The short name is the one inside the brackets, and neither slot stands in for the
/// other when it is empty.
///
/// Hand written, and it has to be: the short-name slot is **not exercised by the pinned
/// corpus at all**. The only two occurrences of `alias <` in 311 files are inside `//`
/// comments (`SimpleVehicleModel.sysml:458`, `// with alias <fm>`), which the parser in
/// this project reads as trivia, not as a short name. The parser says so at
/// `alias_member` too. So no corpus file can tell a correct accessor from one that
/// confuses the two slots, and the expectation comes from the clause instead:
/// `'alias' ( '<' memberShortName = NAME '>' )? ( memberName = NAME )?`, `SysML`
/// 8.2.2.5.1. Every input here parses with no diagnostic — the damaged spellings of the
/// same slot are pinned in `tests/malformed/alias-member/`.
#[test]
fn an_alias_short_name_is_the_one_inside_the_brackets() {
    // (source, short name, member name) — read straight off the production.
    let cases = [
        ("alias <c> Car for Automobile;", Some("c"), Some("Car")),
        ("alias <c> for Automobile;", Some("c"), None),
        ("alias Car for Automobile;", None, Some("Car")),
        // Both slots are optional and both are 0..1 on the metaclass, so this is well
        // formed as far as the syntax goes — the parser's own note says as much.
        ("alias for Automobile;", None, None),
    ];

    for (source, short, name) in cases {
        let parse = trees::parsed(source, sv2_syntax::Language::SysMl);
        assert!(
            parse.errors().is_empty(),
            "the clause admits {source:?}, so a diagnostic here is the parser \
             disagreeing with it, not the test being wrong: {:?}",
            parse.errors()
        );
        let root = parse.syntax();
        let aliases: Vec<AliasMember> = root.descendants().filter_map(AliasMember::cast).collect();
        assert_eq!(aliases.len(), 1, "{source:?} writes one alias");
        let alias = &aliases[0];

        assert_eq!(
            alias.short_name().map(|token| token.text().to_owned()),
            short.map(str::to_owned),
            "short name of {source:?}"
        );
        assert_eq!(
            alias.name().map(|token| token.text().to_owned()),
            name.map(str::to_owned),
            "member name of {source:?}"
        );
    }
}

/// Every visibility keyword the language has, across four different membership
/// productions, in one twenty-two-line file.
///
/// `ItemTest.sysml`, read in source order — the non-empty prefixes only:
///
/// ```text
///   public item def A {            public
///       protected ref part c: C;   protected
///   abstract item def B {
///       public abstract part a: A; public
///   private part def C {           private
///       private in ref y: A, B;    private
/// ```
///
/// This is the file that shows `MemberPrefix` is **shared**, which is the whole reason it
/// was taken out of worklist order: its parents here are `PackageMember`,
/// `OccurrenceUsageMember` and `NonOccurrenceUsageMember`, so a visibility accessor bolted
/// onto `PackageMember` alone would have answered for one of three callers and left the
/// others to reach into the node themselves.
#[test]
fn item_test_writes_every_visibility_across_several_memberships() {
    let root = tree_of(ITEM_TEST);
    let prefixes: Vec<MemberPrefix> = root.descendants().filter_map(MemberPrefix::cast).collect();

    let written: Vec<String> = prefixes
        .iter()
        .filter_map(MemberPrefix::visibility)
        .filter_map(|visibility| visibility.keyword())
        .map(|token| token.text().to_string())
        .collect();
    assert_eq!(
        written,
        ["public", "protected", "public", "private", "private"],
        "the visibilities this file writes, in source order"
    );

    // Most members carry none, and that must read as none rather than as damage.
    assert!(
        prefixes.len() > written.len(),
        "this file also writes members with no visibility, and they must still have a \
         prefix node: {} prefixes, {} of them written",
        prefixes.len(),
        written.len()
    );

    // The visibility is a VisibilityIndicator node, not a bare keyword token: that
    // production has its own kind, and now its own view, which `visibility()` returns.
    assert!(
        prefixes
            .iter()
            .filter_map(MemberPrefix::visibility)
            .all(|visibility| visibility.syntax().kind() == SyntaxKind::VisibilityIndicator),
        "every visibility comes back as its own node"
    );

    // Shared across membership productions, which is the claim that justified the
    // reordering. Asserted as a set, so adding a membership kind to the parser does not
    // break it, but dropping below two would.
    let mut parents: Vec<SyntaxKind> = prefixes
        .iter()
        .filter_map(|prefix| prefix.syntax().parent())
        .map(|parent| parent.kind())
        .collect();
    parents.sort_unstable();
    parents.dedup();
    assert!(
        parents.len() >= 2,
        "MemberPrefix must appear under more than one membership production here, or the \
         case does not show what it claims: {parents:?}"
    );
    assert!(
        parents.contains(&SyntaxKind::PackageMember),
        "PackageMember is one of them: {parents:?}"
    );
}

/// The training file for filtering: two filter members, one condition each, and the two
/// conditions are of DIFFERENT expression kinds — which is the whole reason `filter()`
/// returns a raw node.
const FILTERING_EXAMPLE: &str = "vendor/corpus/sysml/src/training/40. Filtering/\
                                 Filtering Example-1.sysml";

/// `Filtering Example-1.sysml`, whose two filters are written (lines 29 and 35):
///
/// ```text
///   filter @Safety;
///   filter @Safety and (as Safety).isMandatory;
/// ```
///
/// Read off the production, `MemberPrefix 'filter' OwnedExpression ';'` (`SysML`
/// 8.2.2.5.1, `KerML` 8.2.5.13): each member has one condition, and its text is the
/// text between the keyword and the semicolon.
///
/// What this case says that the sweep cannot is that the two conditions are **different
/// kinds of node**. `@Safety` alone is a `ClassificationExpression` — the operand of a
/// classification test is optional, which is what lets `@Safety` stand by itself inside
/// a filter (`KerML` 8.2.5.8.1, and the frozen unit's own decision says so). Put `and`
/// between two of them and the top of the expression is the conditional operator
/// instead. `OwnedExpression` builds no node of its own, so what arrives in the slot is
/// whichever concrete expression matched, and an accessor that promised one type would
/// be wrong on the next corpus file.
#[test]
fn the_two_filters_in_one_file_hold_conditions_of_different_kinds() {
    let root = tree_of(FILTERING_EXAMPLE);
    let filters: Vec<ElementFilterMember> = root
        .descendants()
        .filter_map(ElementFilterMember::cast)
        .collect();
    assert_eq!(filters.len(), 2, "this file writes two filters");

    // The conditions, as the file writes them.
    let conditions: Vec<String> = filters
        .iter()
        .filter_map(ElementFilterMember::filter)
        .map(|node| node.text().to_string())
        .collect();
    assert_eq!(
        conditions,
        ["@Safety", "@Safety and (as Safety).isMandatory"],
        "each filter's condition is the text between `filter` and `;`"
    );

    // And they are different kinds, which is the claim. Asserted as "not equal" and then
    // by name: the inequality is the part that stays true as the expression layer grows,
    // the names are what make a failure readable.
    let kinds: Vec<SyntaxKind> = filters
        .iter()
        .filter_map(ElementFilterMember::filter)
        .map(|node| node.kind())
        .collect();
    assert_ne!(
        kinds[0], kinds[1],
        "the two conditions must not be the same kind, or this case shows nothing: \
         {kinds:?}"
    );
    assert_eq!(
        kinds[0],
        SyntaxKind::ClassificationExpression,
        "`@Safety` standing alone is a classification test with no operand \
         (KerML 8.2.5.8.1)"
    );
    assert_eq!(
        kinds[1],
        SyntaxKind::ConditionalBinaryOperatorExpression,
        "`and` is the conditional operator, so it is the top of the second condition \
         (KerML 8.2.5.8.1, tier table row for `and`)"
    );

    // Neither filter is written a visibility here, and that must read as none rather
    // than as damage: the prefix node is still built (`member_prefix`,
    // crates/sv2-syntax/src/parser/namespace.rs).
    for filter in &filters {
        let prefix = filter.prefix().expect("the prefix node is always built");
        assert!(
            prefix.visibility().is_none(),
            "neither filter in this file is written a visibility"
        );
    }
}

/// The corpus file that tells the global scope qualifier apart from a package NAMED `$`.
/// `KerML`, because the qualifier is stated in `KerML` 8.2.3.4.1.
const SCOPING: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Scoping.kerml";

/// `Scoping.kerml` writes a package named `'$'` (line 21) and then refers both to it and
/// to the global scope — which is the one distinction this accessor can get wrong.
///
/// ```text
///   line 32:  class D :> '$'::Objects::Object   a package NAMED `$`: three segments
///   line 35:  class E :>  $ ::Objects::Object   the QUALIFIER: two segments, global
/// ```
///
/// `KerML` 8.2.3.4.1, Note 3: a qualified name is "a sequence of segment names separated
/// by `::` punctuation, optionally with the global scope qualifier `$` as an initial
/// segment", and "an unqualified name can be considered the degenerate case of a
/// qualified name with a single segment name". So the quoted `'$'` is a segment name like
/// any other and the bare `$` is not a segment at all — it is punctuation about where
/// resolution starts.
///
/// The two spellings differ by two characters of quoting and by nothing else, which is
/// why no hand-written case is needed here: the pinned corpus already contains the pair,
/// and the file exists to exercise exactly this.
///
/// Every qualified name in the file, in source order, read off the text above and the
/// production `( '$' '::' )? ( NAME '::' )* NAME`.
#[test]
fn scoping_tells_a_package_named_dollar_from_the_global_qualifier() {
    let root = tree_of(SCOPING);
    let names: Vec<sv2_ast::QualifiedName> = root
        .descendants()
        .filter_map(sv2_ast::QualifiedName::cast)
        .collect();

    let segments: Vec<Vec<String>> = names
        .iter()
        .map(|name| {
            name.segments()
                .map(|token| token.text().to_owned())
                .collect()
        })
        .collect();
    assert_eq!(
        segments,
        [
            vec!["A"],                        // line 11, `class B :> A`
            vec!["g"],                        // line 12, `feature :>> g`
            vec!["Objects", "Object"],        // line 29
            vec!["test1"],                    // line 30
            vec!["'$'", "Objects", "Object"], // line 32, a package NAMED `$`
            vec!["test2"],                    // line 33
            vec!["Objects", "Object"],        // line 35, the QUALIFIER, not a segment
            vec!["subobjects"],               // line 36
        ],
        "every qualified name this file writes, in source order"
    );

    // Exactly one of them is written with the qualifier, and it is the one on line 35.
    let global: Vec<bool> = names
        .iter()
        .map(sv2_ast::QualifiedName::is_global)
        .collect();
    assert_eq!(
        global,
        [false, false, false, false, false, false, true, false],
        "only line 35 writes the bare `$`"
    );

    // The pair that makes this file worth reading: same trailing segments, and the
    // quoted one is NOT global. An accessor testing the node's text for a leading `$`
    // would call both of them global.
    let quoted = &names[4];
    let qualified = &names[6];
    assert!(
        !quoted.is_global(),
        "`'$'` is a segment name, not the qualifier (8.2.3.4.1 Note 3)"
    );
    assert!(qualified.is_global(), "`$::` is the qualifier");
    assert_eq!(
        quoted.segments().count(),
        qualified.segments().count() + 1,
        "the quoted spelling has one more segment, which is the `$` itself"
    );

    // And the final segment is the same name in both: what differs is where resolution
    // starts, not what is being identified.
    assert_eq!(
        quoted.name().map(|token| token.text().to_owned()),
        qualified.name().map(|token| token.text().to_owned()),
        "both identify a final segment called `Object`"
    );
    assert_eq!(
        qualified.name().map(|token| token.text().to_owned()),
        Some("Object".to_owned()),
        "the last segment written is the one the name identifies"
    );
}

/// All three visibility keywords come back as the token kind that names them, under both
/// of the productions that carry an indicator.
///
/// `VisibilityIndicator = 'public' | 'private' | 'protected'` (`KerML` 8.2.3.4.1, `SysML`
/// 8.2.2.5.1). `ItemTest.sysml` writes `public`, `protected` and `private`, which is all
/// three, and it writes them under `MemberPrefix`; `PrivateImportTest.sysml` writes them
/// under `Import`. Both files are already read above for other claims.
///
/// What this case adds is that the accessor hands back the **token**, so a caller tells
/// the three apart by `kind()` and never by comparing text. That is the whole reason it
/// does not return an enum: the frozen unit
/// (`.claude/state/grammar/units/VisibilityIndicator.json`) records that the Xtext's
/// `enum VisibilityIndicator returns SysML::VisibilityKind` binding "is abstract-syntax
/// assignment, not concrete syntax, and it is not carried across: what parses is the
/// keyword, and which enum literal it becomes belongs to whoever builds the element".
/// Constructing a metaclass is not this crate's work (`.claude/rules/ast.md`).
#[test]
fn every_visibility_keyword_comes_back_as_its_own_token_kind() {
    let root = tree_of(ITEM_TEST);
    let indicators: Vec<sv2_ast::VisibilityIndicator> = root
        .descendants()
        .filter_map(sv2_ast::VisibilityIndicator::cast)
        .collect();

    let kinds: Vec<SyntaxKind> = indicators
        .iter()
        .filter_map(sv2_ast::VisibilityIndicator::keyword)
        .map(|token| token.kind())
        .collect();
    assert_eq!(
        kinds,
        [
            SyntaxKind::KwPublic,    // public item def A
            SyntaxKind::KwProtected, // protected ref part c: C
            SyntaxKind::KwPublic,    // public abstract part a: A
            SyntaxKind::KwPrivate,   // private part def C
            SyntaxKind::KwPrivate,   // private in ref y: A, B
        ],
        "the visibilities this file writes, in source order, by token kind"
    );
    assert_eq!(
        kinds.len(),
        indicators.len(),
        "every indicator in the file reported a keyword; an empty one is unreachable \
         (`at_visibility` gates the only caller that could build one)"
    );

    // All three keywords are exercised, which is the whole alternation. Asserted as a
    // set so that reading a different file would still satisfy it.
    let mut distinct = kinds.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        3,
        "this file writes all three keywords: {kinds:?}"
    );

    // The other production that carries an indicator. Two parents is what makes this a
    // shared child, the same reason `MemberPrefix` was taken out of worklist order.
    let under_import = tree_of(PRIVATE_IMPORT_TEST)
        .descendants()
        .filter_map(sv2_ast::VisibilityIndicator::cast)
        .filter_map(|indicator| indicator.syntax().parent().map(|parent| parent.kind()))
        .collect::<Vec<_>>();
    assert_eq!(
        under_import,
        [SyntaxKind::Import; 4],
        "all four of that file's indicators sit under an Import, not a MemberPrefix"
    );
}

/// The corpus file written to exercise imports, and the only one that puts both
/// alternatives of `ImportDeclaration` in the same package.
const IMPORTS: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Imports.kerml";

/// `Imports.kerml`, whose five imports are written:
///
/// ```text
///   line 27:  public import Q::*;    namespace
///   line 32:  public import P::*;    namespace
///   line 33:  public import Q::**;   MEMBERSHIP, recursive
///   line 41:  public import P::*;    namespace
///   line 42:  public import R::*;    namespace
/// ```
///
/// The third one is why this case exists. Read off the two productions (`KerML`
/// 8.2.3.4.2):
///
/// ```text
/// MembershipImport = [QualifiedName] ( '::' isRecursive ?= '**' )?
/// NamespaceImport  = [QualifiedName] '::' '*' ( '::' isRecursive ?= '**' )?
/// ```
///
/// what makes an import a `NamespaceImport` is the `::*`, and **not** the presence of
/// stars. `Q::**` has no `::*` in it, so it matches the first alternative with
/// `isRecursive` set: a recursive import of the membership `Q`, not of its namespace.
/// Anything deciding the alternative by looking for a `*` character gets it backwards,
/// and this file is the pinned input that says so.
///
/// `imported()` returns the raw node because the child is one of **two** kinds and
/// `AstNode` declares one `KIND` per view, so no typed signature admits both. The kind is
/// therefore the discriminator, which is what this case reads.
#[test]
fn a_double_star_without_a_single_one_is_a_membership_import() {
    let root = tree_of(IMPORTS);
    let declarations: Vec<sv2_ast::ImportDeclaration> = root
        .descendants()
        .filter_map(sv2_ast::ImportDeclaration::cast)
        .collect();

    let alternatives: Vec<SyntaxKind> = declarations
        .iter()
        .filter_map(sv2_ast::ImportDeclaration::imported)
        .map(|node| node.kind())
        .collect();
    assert_eq!(
        alternatives,
        [
            SyntaxKind::NamespaceImport,  // Q::*
            SyntaxKind::NamespaceImport,  // P::*
            SyntaxKind::MembershipImport, // Q::**  <- no `::*`, so the first alternative
            SyntaxKind::NamespaceImport,  // P::*
            SyntaxKind::NamespaceImport,  // R::*
        ],
        "the alternative each import matched, in source order"
    );
    assert_eq!(
        alternatives.len(),
        declarations.len(),
        "every declaration carries its alternative; the node is built at a checkpoint, \
         so there is no tree in which it is missing"
    );

    // The one that proves the rule: same trailing characters as a namespace import would
    // have, and a different alternative. Its name is `Q`, with the `**` outside the name.
    let recursive = declarations
        .iter()
        .find(|declaration| {
            declaration
                .imported()
                .is_some_and(|node| node.kind() == SyntaxKind::MembershipImport)
        })
        .expect("line 33 writes one");
    assert_eq!(
        recursive.syntax().text().to_string(),
        "Q::**",
        "the declaration spans the name and the recursive marker"
    );
    let membership = recursive
        .imported()
        .and_then(sv2_ast::MembershipImport::cast)
        .expect("the alternative found above is a membership import");
    assert!(
        membership.is_recursive(),
        "`Q::**` sets isRecursive on the membership import"
    );
    let name = membership
        .name()
        .expect("the alternative carries a QualifiedName");
    assert_eq!(
        name.segments()
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>(),
        ["Q"],
        "`**` is not a segment of the name; it is the alternative's own token"
    );
}

/// The corpus file that writes a braced relationship body among many terminated ones.
const PARTS_TREE: &str = "vendor/corpus/sysml/src/validation/01-Parts Tree/1a-Parts Tree.sysml";

/// `1a-Parts Tree.sysml` writes one braced relationship body and terminates every other
/// one with a semicolon:
///
/// ```text
///   lines 27-32:  private import Definitions::* {
///                     /* A "private" private import makes ... */
///                 }
/// ```
///
/// `RelationshipBody = ';' | '{' ( ownedRelationship += OwnedAnnotation )* '}'` (`SysML`
/// 8.2.2.2). Both alternatives end in a token, which is what `terminator()` returns, and
/// the token's kind is therefore the discriminator between them — there is deliberately no
/// second accessor saying which alternative was written.
///
/// What this case says that the sweep cannot: the two alternatives really do both occur in
/// one pinned file, the braced one owns the comment as an `OwnedAnnotation` rather than
/// skipping it as trivia, and every other body in the file is a bare `;` owning nothing.
#[test]
fn one_braced_body_among_semicolons_owns_its_comment() {
    let root = tree_of(PARTS_TREE);
    let bodies: Vec<sv2_ast::RelationshipBody> = root
        .descendants()
        .filter_map(sv2_ast::RelationshipBody::cast)
        .collect();
    assert!(
        bodies.len() > 1,
        "this file writes several relationships, or the contrast is not there: {}",
        bodies.len()
    );

    // Exactly one is braced, and it is the only one owning anything.
    let braced: Vec<&sv2_ast::RelationshipBody> = bodies
        .iter()
        .filter(|body| body.terminator().map(|token| token.kind()) == Some(SyntaxKind::RBrace))
        .collect();
    assert_eq!(
        braced.len(),
        1,
        "lines 27-32 write the file's only braced body"
    );
    assert_eq!(
        braced[0]
            .elements()
            .map(|node| node.kind())
            .collect::<Vec<_>>(),
        [SyntaxKind::OwnedAnnotation],
        "the comment inside the braces is owned as an annotation, not skipped as trivia"
    );

    // Every other body is a bare `;` owning nothing. Asserted as the complement, so a
    // body that stopped being terminated would land here rather than going unnoticed.
    for body in &bodies {
        if body.terminator().map(|token| token.kind()) == Some(SyntaxKind::RBrace) {
            continue;
        }
        assert_eq!(
            body.terminator().map(|token| token.kind()),
            Some(SyntaxKind::Semicolon),
            "every other relationship in this file closes with `;`, at {:?}",
            body.syntax().text_range()
        );
        assert_eq!(
            body.elements().count(),
            0,
            "a `;` body owns nothing, at {:?}",
            body.syntax().text_range()
        );
    }
}

/// The `KerML` corpus file whose package body holds both namespace member productions,
/// and whose one feature member owns something other than a `Feature`.
const BEHAVIORS: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Behaviors.kerml";

/// `Behaviors.kerml`, whose package body holds four members:
///
/// ```text
///   line  2:  behavior A { ... }            NonFeatureMember
///   line  9:  behavior B specializes A {}   NonFeatureMember
///   line 13:  class C { ... }               NonFeatureMember
///   line 20:  abstract flow msg of C;       NamespaceFeatureMember
/// ```
///
/// `NamespaceFeatureMember = MemberPrefix ownedRelatedElement += FeatureElement` (`KerML`
/// 8.2.3.4.1), and a namespace's other members arrive through `NonFeatureMember`. The two
/// are told apart by what they own, not by how they are written, and this file is the
/// pinned input where both occur side by side.
///
/// The point of this case is the element. `FeatureElement` has ten alternatives and
/// `feature_element` dispatches to all ten, but 130 of the 133 feature members in the
/// repository's trees own a plain `Feature` (pinned by `tests/corpus_counts.rs`) — so a case reading any other file would not distinguish
/// `element()` from "the Feature child". Line 20 owns a `Flow`, which is one of the three
/// kinds that actually occur (`Feature` 130, `Expression` 2, `Flow` 1).
///
/// `KerML` only: ADR-0015 re-scoped this unit to the kerml grammar, and all 133 instances
/// in the repository come from `.kerml` files.
#[test]
fn the_one_feature_member_in_behaviors_owns_a_flow_not_a_feature() {
    let root = tree_of(BEHAVIORS);
    let members: Vec<sv2_ast::NamespaceFeatureMember> = root
        .descendants()
        .filter_map(sv2_ast::NamespaceFeatureMember::cast)
        .collect();
    assert_eq!(
        members.len(),
        1,
        "line 20 is the file's only namespace-level feature member"
    );

    // The element is a Flow, which is what makes this file worth reading: an accessor
    // that looked for a Feature child specifically would report nothing here.
    assert_eq!(
        members[0].element().map(|node| node.kind()),
        Some(SyntaxKind::Flow),
        "`abstract flow msg of C;` owns a Flow, not a Feature"
    );

    // No visibility is written on it, and that must read as none rather than as damage:
    // only one of the 133 feature members in the corpus writes one at all.
    let prefix = members[0]
        .prefix()
        .expect("MemberPrefix is built whether or not a visibility is written");
    assert!(
        prefix.visibility().is_none(),
        "line 20 writes no visibility"
    );
    assert_eq!(
        prefix.syntax().text_range().len(),
        0.into(),
        "so its prefix is zero width"
    );

    // And the sibling production is present in the same body, which is the contrast that
    // makes the kind mean something. Read off the file: three non-feature members.
    let body = members[0]
        .syntax()
        .parent()
        .expect("the member sits in the package body");
    let kinds: Vec<SyntaxKind> = body.children().map(|child| child.kind()).collect();
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == SyntaxKind::NonFeatureMember)
            .count(),
        3,
        "two behaviors and a class, none of them feature members: {kinds:?}"
    );
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == SyntaxKind::NamespaceFeatureMember)
            .count(),
        1,
        "and the one flow: {kinds:?}"
    );
}

/// `Behaviors.kerml`'s non-feature members, in source order, and what each owns.
///
/// Read off the file:
///
/// ```text
///   line  1:  package Behaviors { ... }     the root's one member, owning a Package
///   line  2:  behavior A { ... }            owning a Behavior
///   line  9:  behavior B specializes A {}   owning a Behavior
///   line 13:  class C { ... }               owning a Class
/// ```
///
/// `NonFeatureMember = MemberPrefix ownedRelatedElement += MemberElement` (`KerML`
/// 8.2.3.4.1), and `MemberElement = AnnotatingElement | NonFeatureElement` (8.2.3.4.3) is
/// an alternation that builds no node, so the element is the concrete one. The case
/// is chosen for its behaviors: 243 of the 608 non-feature members in the repository's
/// trees own a `Class` or a `Package` (pinned by `tests/corpus_counts.rs`), and a case reading only those could not tell `element()` from
/// an accessor that looked for one of them. Lines 2 and 9 own neither.
///
/// The members inside `class C { ... }` are features (`in x;`, `step a : A;`, ...) and
/// arrive through `FeatureMember`, and line 20 is the file's one `NamespaceFeatureMember`,
/// so none of them is counted here.
#[test]
fn the_non_feature_members_of_behaviors_own_a_package_two_behaviors_and_a_class() {
    let root = tree_of(BEHAVIORS);
    let members: Vec<sv2_ast::NonFeatureMember> = root
        .descendants()
        .filter_map(sv2_ast::NonFeatureMember::cast)
        .collect();
    assert_eq!(
        members
            .iter()
            .map(|member| member.element().map(|element| element.kind()))
            .collect::<Vec<_>>(),
        [
            Some(SyntaxKind::Package),
            Some(SyntaxKind::Behavior),
            Some(SyntaxKind::Behavior),
            Some(SyntaxKind::Class),
        ],
        "lines 1, 2, 9 and 13, in source order"
    );

    // The element is the member's own child, not something found further down: line 2's
    // Behavior holds a `composite step b`, and that must not stand in for it.
    for member in &members {
        assert_eq!(
            member
                .element()
                .and_then(|element| element.parent())
                .as_ref(),
            Some(member.syntax()),
            "each element is a direct child of its member"
        );
    }

    // No member in the file writes a visibility, and that reads as none, not as damage.
    for member in &members {
        let prefix = member
            .prefix()
            .expect("MemberPrefix is built whether or not a visibility is written");
        assert!(
            prefix.visibility().is_none(),
            "Behaviors.kerml writes no visibility"
        );
    }
}

/// Sixteen lines holding four packages, one with a braced body and three with `;`.
const DEPENDENCY_12A: &str = "vendor/corpus/sysml/src/validation/\
                              12-Dependency Relationships/12a-Dependency.sysml";

/// `12a-Dependency.sysml`'s packages, in source order, each with its own declaration and
/// body.
///
/// Read off the file:
///
/// ```text
///   line 1:  package '12a-Dependency' { ... }   braced body, holding the other three
///   line 3:  package 'Application Layer';       `;` body
///   line 4:  package 'Service Layer';           `;` body
///   line 5:  package 'Data Layer';              `;` body
/// ```
///
/// `Package = ( ownedRelationship += PrefixMetadataMember )* PackageDeclaration
/// PackageBody` and `PackageBody = ';' | '{' PackageBodyElement* '}'` (`SysML` 8.2.2.5.1).
/// The file is chosen because the outer package's body holds three packages of its own:
/// an accessor that reached into the body for a nested declaration, or that returned the
/// declaration for the body, reports a different name or a different first token here.
#[test]
fn the_packages_of_12a_dependency_each_report_their_own_declaration_and_body() {
    let root = tree_of(DEPENDENCY_12A);
    let packages: Vec<sv2_ast::Package> = root
        .descendants()
        .filter_map(sv2_ast::Package::cast)
        .collect();

    let declarations: Vec<Option<String>> = packages
        .iter()
        .map(|package| package.declaration().map(|d| d.syntax().text().to_string()))
        .collect();
    assert_eq!(
        declarations,
        [
            Some("package '12a-Dependency'".to_owned()),
            Some("package 'Application Layer'".to_owned()),
            Some("package 'Service Layer'".to_owned()),
            Some("package 'Data Layer'".to_owned()),
        ],
        "lines 1, 3, 4 and 5, in source order"
    );

    // Each body opens on the token the file writes: `{` for line 1, `;` for the rest.
    let openers: Vec<Option<SyntaxKind>> = packages
        .iter()
        .map(|package| {
            package
                .body()
                .and_then(|body| body.syntax().first_token())
                .map(|token| token.kind())
        })
        .collect();
    assert_eq!(
        openers,
        [
            Some(SyntaxKind::LBrace),
            Some(SyntaxKind::Semicolon),
            Some(SyntaxKind::Semicolon),
            Some(SyntaxKind::Semicolon),
        ],
        "one braced body, then three `;` bodies"
    );

    // And none of the four writes prefix metadata, which reads as none.
    assert!(
        packages
            .iter()
            .all(|package| package.prefix_metadata().next().is_none()),
        "12a-Dependency.sysml writes no `#` before any package"
    );
}

/// `#Safety #Approved package P;`, written by hand: two prefix metadata members, in
/// source order, then the declaration and the body.
///
/// `Package = ( ownedRelationship += PrefixMetadataMember )* PackageDeclaration
/// PackageBody` (`SysML` 8.2.2.5.1, and `KerML` 8.2.5.13 identically). Hand-written because
/// **no pinned file writes prefix metadata on a package** — none of the 666 packages in the
/// repository's 610 trees has one — so the corpus cannot tell `prefix_metadata()` from an
/// accessor that always returned nothing. Two, so that the order is observable too: the
/// clause's `ownedRelationship +=` is an ordered property, and source order is it.
#[test]
fn prefix_metadata_on_a_package_is_reported_in_source_order() {
    let root = trees::tree("#Safety #Approved package P;", sv2_syntax::Language::SysMl);
    let packages: Vec<sv2_ast::Package> = root
        .descendants()
        .filter_map(sv2_ast::Package::cast)
        .collect();
    assert_eq!(packages.len(), 1, "one package");
    let package = &packages[0];

    assert_eq!(
        package
            .prefix_metadata()
            .map(|member| member.text().to_string().trim().to_owned())
            .collect::<Vec<_>>(),
        ["#Safety", "#Approved"],
        "both members, in the order written"
    );
    assert_eq!(
        package
            .declaration()
            .map(|d| d.syntax().text().to_string())
            .as_deref(),
        Some("package P"),
        "the metadata is not the declaration"
    );
    assert_eq!(
        package
            .body()
            .map(|b| b.syntax().text().to_string())
            .as_deref(),
        Some(";"),
        "and the body is the `;`"
    );
}

const LANGUAGE_EXTENSIONS_14C: &str =
    "vendor/corpus/sysml/src/validation/14-Language Extensions/14c-Language Extensions.sysml";

/// `14c-Language Extensions.sysml`, whose outer package holds three packages, two of them
/// library packages:
///
/// ```text
///   line   1:  package '14c-Language-Extensions' {
///   line   4:      library package FMEALibrary {       ... closed on line 75
///   line  77:      library package FMEAMetadata {      ... closed on line 139
///   line 141:      package FMEAUserModel {             a Package, not a LibraryPackage
/// ```
///
/// `LibraryPackage = ( isStandard ?= 'standard' ) 'library' ( ownedRelationship +=
/// PrefixMetadataMember )* PackageDeclaration PackageBody` (`SysML` 8.2.2.5.1, `'standard'`
/// optional by deviation `LibraryPackage`). Neither writes `standard` or prefix metadata,
/// and each body is braced. The lines are where each body's `}` is written: an accessor
/// that returned another package's body, or a nested one, closes on a different line.
#[test]
fn the_two_library_packages_of_14c_are_not_standard_and_close_their_own_bodies() {
    let path = trees::workspace().join(LANGUAGE_EXTENSIONS_14C);
    let source = std::fs::read_to_string(&path).expect("14c-Language Extensions.sysml is pinned");
    let root = trees::tree(&source, sv2_syntax::Language::SysMl);
    let libraries: Vec<sv2_ast::LibraryPackage> = root
        .descendants()
        .filter_map(sv2_ast::LibraryPackage::cast)
        .collect();

    assert_eq!(
        libraries
            .iter()
            .map(|library| library.declaration().map(|d| d.syntax().text().to_string()))
            .collect::<Vec<_>>(),
        [
            Some("package FMEALibrary".to_owned()),
            Some("package FMEAMetadata".to_owned()),
        ],
        "lines 4 and 77, in source order; FMEAUserModel is not a library package"
    );

    let closing_lines: Vec<Option<usize>> = libraries
        .iter()
        .map(|library| {
            library.body().and_then(|body| {
                let end = usize::from(body.syntax().text_range().end());
                let text = source.get(..end)?;
                text.ends_with('}')
                    .then(|| text.bytes().filter(|&b| b == b'\n').count() + 1)
            })
        })
        .collect();
    assert_eq!(
        closing_lines,
        [Some(75), Some(139)],
        "each body is braced and closes on the line the file closes it"
    );

    assert_eq!(
        libraries
            .iter()
            .map(|library| (library.is_standard(), library.prefix_metadata().count()))
            .collect::<Vec<_>>(),
        [(false, 0), (false, 0)],
        "the file writes `library package`, with no `standard` and no `#`"
    );
}

/// Written by hand: a library package holding a standard one, each with prefix metadata
/// after `library`.
///
/// ```text
/// library #Safety package Outer {
///     standard library #Approved #Reviewed package Inner;
/// }
/// ```
///
/// `LibraryPackage = ( isStandard ?= 'standard' ) 'library' ( ownedRelationship +=
/// PrefixMetadataMember )* PackageDeclaration PackageBody` (`SysML` 8.2.2.5.1, and `KerML`
/// 8.2.5.13 identically). Hand-written because **no pinned file writes `standard` or prefix
/// metadata on a library package** — none of the 10 in the repository's 610 trees has
/// either — so the corpus cannot tell `is_standard()` or `prefix_metadata()` from an
/// accessor that always answered "no". The nesting is the point: `Outer` is not standard
/// and owns one member, while the package inside its body is standard and owns two, so an
/// accessor that read past its own children answers `Outer` with `Inner`'s. Two members on
/// `Inner`, so that order is observable: `ownedRelationship +=` is ordered, and source
/// order is it.
#[test]
fn standard_and_prefix_metadata_are_each_library_packages_own() {
    let parse = trees::parsed(
        "library #Safety package Outer {\n\tstandard library #Approved #Reviewed package Inner;\n}",
        sv2_syntax::Language::SysMl,
    );
    let libraries: Vec<sv2_ast::LibraryPackage> = parse
        .syntax()
        .descendants()
        .filter_map(sv2_ast::LibraryPackage::cast)
        .collect();

    let slots: Vec<(bool, Vec<String>, Option<String>)> = libraries
        .iter()
        .map(|library| {
            (
                library.is_standard(),
                library
                    .prefix_metadata()
                    .map(|member| member.text().to_string().trim().to_owned())
                    .collect(),
                library.declaration().map(|d| d.syntax().text().to_string()),
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            (
                false,
                vec!["#Safety".to_owned()],
                Some("package Outer".to_owned())
            ),
            (
                true,
                vec!["#Approved".to_owned(), "#Reviewed".to_owned()],
                Some("package Inner".to_owned())
            ),
        ],
        "each package's own `standard` and metadata, in the order written"
    );
    assert_eq!(
        libraries
            .iter()
            .map(|library| library
                .body()
                .and_then(|body| body.syntax().first_token())
                .map(|t| t.kind()))
            .collect::<Vec<_>>(),
        [Some(SyntaxKind::LBrace), Some(SyntaxKind::Semicolon)],
        "Outer's body is braced, Inner's is the `;`"
    );
    assert!(
        parse.errors().is_empty(),
        "both are well-formed: {:?}",
        parse.errors()
    );
}

const SAFETY_AND_SECURITY_11B: &str = "vendor/corpus/sysml/src/validation/11-View and Viewpoint/\
                                       11b-Safety and Security Feature Views.sysml";

/// `11b-Safety and Security Feature Views.sysml`, whose three membership imports are
/// written:
///
/// ```text
///   line 49:  private import PartsTree::vehicle;     two segments, not recursive
///   line 52:  expose vehicle;                        a MembershipExpose, not recursive
///   line 61:  expose vehicle::**[@Safety and ...];   recursive, the head of a FilterPackage
/// ```
///
/// and one import that is **not** among them:
///
/// ```text
///   line 56:  expose vehicle::*::**;                 recursive, but a NamespaceImport
/// ```
///
/// `MembershipImport = importedMembership = [QualifiedName] ( '::' isRecursive ?= '**' )?`
/// and `NamespaceImport = importedNamespace = [QualifiedName] '::' '*' ( '::' isRecursive
/// ?= '**' )?` (`KerML` 8.2.3.4.2, `SysML` 8.2.2.5.1). The file is chosen for its spread:
/// a multi-segment name, where the `::` inside the name is not the suffix's; an `expose`,
/// which holds the alternative without an `ImportDeclaration` (`SysML` 8.2.2.26.2); a
/// recursive one inside a filter; and line 56, whose `**` belongs to a namespace import.
#[test]
fn the_membership_imports_of_11b_name_what_they_import_and_say_which_recurse() {
    let root = tree_of(SAFETY_AND_SECURITY_11B);
    let memberships: Vec<sv2_ast::MembershipImport> = root
        .descendants()
        .filter_map(sv2_ast::MembershipImport::cast)
        .collect();

    let read: Vec<(Vec<String>, bool, Option<SyntaxKind>)> = memberships
        .iter()
        .map(|membership| {
            (
                membership
                    .name()
                    .map(|name| name.segments().map(|t| t.text().to_owned()).collect())
                    .unwrap_or_default(),
                membership.is_recursive(),
                membership.syntax().parent().map(|parent| parent.kind()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                vec!["PartsTree".to_owned(), "vehicle".to_owned()],
                false,
                Some(SyntaxKind::ImportDeclaration)
            ),
            (
                vec!["vehicle".to_owned()],
                false,
                Some(SyntaxKind::MembershipExpose)
            ),
            (
                vec!["vehicle".to_owned()],
                true,
                Some(SyntaxKind::ImportDeclaration)
            ),
        ],
        "lines 49, 52 and 61, in source order; line 56 is a namespace import"
    );
}

/// Written by hand: two membership imports whose names are quoted and contain stars.
///
/// ```text
/// public import A::'**';      a name whose last segment is `'**'`: NOT recursive
/// public import 'b**'::**;    a name `'b**'`, then the suffix: recursive
/// ```
///
/// An `UnrestrictedName` is one `NAME` token whatever its quotes enclose (`KerML` 8.2.2.3),
/// so the stars inside one are a segment's text and never the `( '::' isRecursive ?= '**'
/// )?` of `MembershipImport` (8.2.3.4.2). Hand-written because no pinned file quotes a
/// name containing `*`, so the corpus cannot tell `is_recursive()` from an accessor that
/// looked for stars in the text — the same mistake `ImportDeclaration::imported` warns
/// against for telling the alternatives apart.
#[test]
fn stars_inside_a_quoted_name_are_not_the_recursive_suffix() {
    let parse = trees::parsed(
        "package P {\n\tpublic import A::'**';\n\tpublic import 'b**'::**;\n}",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<(Vec<String>, bool)> = parse
        .syntax()
        .descendants()
        .filter_map(sv2_ast::MembershipImport::cast)
        .map(|membership| {
            (
                membership
                    .name()
                    .map(|name| name.segments().map(|t| t.text().to_owned()).collect())
                    .unwrap_or_default(),
                membership.is_recursive(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (vec!["A".to_owned(), "'**'".to_owned()], false),
            (vec!["'b**'".to_owned()], true),
        ],
        "the quoted stars are segments; only the second writes the suffix"
    );
    assert!(
        parse.errors().is_empty(),
        "both are well-formed: {:?}",
        parse.errors()
    );
}

/// `11b-Safety and Security Feature Views.sysml` again, for its seven namespace imports:
///
/// ```text
///   line  1:  private import Views::*;                      at the root
///   line  3:  private import ScalarValues::*;
///   line 13:  public import AnnotationDefinitions::*;
///   line 34:  public import AnnotationDefinitions::*;
///   line 48:  private import ViewDefinitions::*;
///   line 56:  expose vehicle::*::**;                        recursive, in a NamespaceExpose
///   line 61:  expose vehicle::**[@Safety and ...];          the FilterPackage alternative
/// ```
///
/// ```text
/// NamespaceImport = importedNamespace = [QualifiedName] '::' '*' ( '::' isRecursive ?= '**' )?
///                 | importedNamespace = FilterPackage { ownedRelatedElement += importedNamespace }
/// ```
///
/// (`KerML` 8.2.3.4.2, `SysML` 8.2.2.5.1; the expose is `NamespaceExpose = NamespaceImport`,
/// 8.2.2.26.2). Line 61 is why the file was picked. Its second alternative names nothing
/// and assigns no `isRecursive`, but the `MembershipImport` *inside* its filter names
/// `vehicle` and writes `**`. So an accessor that reads this node's descendants rather
/// than its own children reports a name and a recursion that belong to the import it
/// filters.
#[test]
fn the_namespace_imports_of_11b_name_a_namespace_or_carry_a_filter_and_say_which_recurse() {
    let root = tree_of(SAFETY_AND_SECURITY_11B);
    let read: Vec<(Vec<String>, bool, bool, Option<SyntaxKind>)> = root
        .descendants()
        .filter_map(sv2_ast::NamespaceImport::cast)
        .map(|namespace| {
            (
                namespace
                    .name()
                    .map(|name| name.segments().map(|t| t.text().to_owned()).collect())
                    .unwrap_or_default(),
                namespace.is_recursive(),
                namespace.filter_package().is_some(),
                namespace.syntax().parent().map(|parent| parent.kind()),
            )
        })
        .collect();
    let plain = |name: &str| {
        (
            vec![name.to_owned()],
            false,
            false,
            Some(SyntaxKind::ImportDeclaration),
        )
    };
    assert_eq!(
        read,
        [
            plain("Views"),
            plain("ScalarValues"),
            plain("AnnotationDefinitions"),
            plain("AnnotationDefinitions"),
            plain("ViewDefinitions"),
            (
                vec!["vehicle".to_owned()],
                true,
                false,
                Some(SyntaxKind::NamespaceExpose)
            ),
            (vec![], false, true, Some(SyntaxKind::NamespaceExpose)),
        ],
        "lines 1, 3, 13, 34, 48, 56 and 61, in source order"
    );
}

const COMMENT_EXAMPLE: &str = "vendor/corpus/sysml/src/training/01. Packages/\
                               Comment Example.sysml";
const DOCUMENTATION_EXAMPLE: &str = "vendor/corpus/sysml/src/training/01. Packages/\
                                     Documentation Example.sysml";

/// `Comment Example.sysml` and `Documentation Example.sysml`, the two training siblings,
/// each owning exactly one annotation through a relationship and several more as members.
///
/// ```text
///   Comment Example        lines 2, 5, 7:   comments owned as members of the package
///                          lines 14-19:     alias Car for Automobile { /* ... */ }
///   Documentation Example  lines 2, 7:      documentation owned by its namespace
///                          lines 10-12:     alias Car for Automobile { doc /* ... */ }
/// ```
///
/// `OwnedAnnotation : Annotation = ownedRelatedElement += AnnotatingElement` and
/// `AnnotatingElement = Comment | Documentation | TextualRepresentation | MetadataFeature`
/// (`SysML` 8.2.2.4.1, `KerML` 8.2.3.3.1), reached from a braced `RelationshipBody`
/// (`SysML` 8.2.2.2). Only the alias bodies are relationship bodies. Everything else in
/// either file is a member, and is not an `OwnedAnnotation`.
///
/// Read together because no pinned file writes both alternatives. Comment Example alone
/// cannot fail an `element()` that looked only for a `Comment`, nor Documentation Example
/// one that looked only for a `Documentation`. Read together they fail both.
#[test]
fn the_alias_bodies_of_the_two_training_examples_each_own_one_annotation() {
    for (file, kind, written, annotating) in [
        (
            COMMENT_EXAMPLE,
            SyntaxKind::Comment,
            "/*\n\t\t * This is a comment annotating its owning\n\t\t * element.\n\t\t */",
            4,
        ),
        (
            DOCUMENTATION_EXAMPLE,
            SyntaxKind::Documentation,
            "doc /* This is documentation of the alias. */",
            3,
        ),
    ] {
        let root = tree_of(file);
        assert_eq!(
            root.descendants()
                .filter(|node| node.kind() == kind)
                .count(),
            annotating,
            "{file}: every {kind:?} the file writes, annotation or member"
        );
        let annotations: Vec<sv2_ast::OwnedAnnotation> = root
            .descendants()
            .filter_map(sv2_ast::OwnedAnnotation::cast)
            .collect();
        let read: Vec<(Option<SyntaxKind>, Option<String>)> = annotations
            .iter()
            .map(|annotation| {
                let element = annotation.element();
                (
                    element.as_ref().map(SyntaxNode::kind),
                    element.map(|node| node.text().to_string()),
                )
            })
            .collect();
        assert_eq!(
            read,
            [(Some(kind), Some(written.to_owned()))],
            "{file}: the alias body owns one annotation, and it is the one written there"
        );
        let alias = annotations[0]
            .syntax()
            .ancestors()
            .find_map(AliasMember::cast)
            .expect("the annotation is inside `alias Car`'s body");
        assert_eq!(
            alias.name().map(|token| token.text().to_owned()).as_deref(),
            Some("Car"),
            "{file}: the alias that owns it"
        );
    }
}

/// Written by hand: an alias body owning each annotating element the corpus never owns
/// through a relationship, in both languages.
///
/// ```text
/// alias A for B { @M; }                            SysML: a MetadataUsage
/// alias A for B { language "ocl" /* x > 0 */ }     SysML: a TextualRepresentation
/// alias A for B { @M; }                            KerML: a MetadataFeature
/// ```
///
/// `AnnotatingElement = Comment | Documentation | TextualRepresentation |
/// MetadataFeature` (`SysML` 8.2.2.4.1, `KerML` 8.2.3.3.1). `SysML`'s fourth alternative
/// is a `MetadataUsage` by deviation `AnnotatingElement` (`follow_xtext`), and `KerML`'s is
/// the clause's own `MetadataFeature`. `TextualRepresentation = ( 'rep' Identification
/// )? 'language' language = STRING_VALUE body = REGULAR_COMMENT` (`SysML` 8.2.2.4.3).
/// Hand-written because every one of the corpus's 8 owned annotations is a `Comment` or
/// a `Documentation`. An `element()` that skipped the metadata alternative survived the
/// whole 610-tree sweep.
#[test]
fn an_owned_annotation_owns_every_alternative_of_annotating_element() {
    for (source, language, kind) in [
        (
            "package P {\n\talias A for B { @M; }\n}",
            sv2_syntax::Language::SysMl,
            SyntaxKind::MetadataUsage,
        ),
        (
            "package P {\n\talias A for B { language \"ocl\" /* x > 0 */ }\n}",
            sv2_syntax::Language::SysMl,
            SyntaxKind::TextualRepresentation,
        ),
        (
            "package P {\n\talias A for B { @M; }\n}",
            sv2_syntax::Language::KerMl,
            SyntaxKind::MetadataFeature,
        ),
    ] {
        let parse = trees::parsed(source, language);
        let read: Vec<Option<SyntaxKind>> = parse
            .syntax()
            .descendants()
            .filter_map(sv2_ast::OwnedAnnotation::cast)
            .map(|annotation| annotation.element().map(|element| element.kind()))
            .collect();
        assert_eq!(
            read,
            [Some(kind)],
            "{language:?} {source:?}: one annotation, owning the alternative written"
        );
        assert!(
            parse.errors().is_empty(),
            "{language:?} {source:?} is well-formed: {:?}",
            parse.errors()
        );
    }
}

const INDIVIDUAL_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/IndividualTest.sysml";

/// What one `OccurrenceDefinitionPrefix` says: its basic prefix's text, whether it is
/// individual, whether it carries the empty multiplicity, and its extension keywords.
type PrefixReading = (Option<String>, bool, bool, Vec<String>);

fn prefixes_of(relative: &str) -> Vec<PrefixReading> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::OccurrenceDefinitionPrefix::cast)
        .map(|prefix| {
            (
                prefix
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                prefix.is_individual(),
                prefix.multiplicity().is_some(),
                prefix
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
            )
        })
        .collect()
}

/// `14c-Language Extensions.sysml`, whose thirteen occurrence definitions write two
/// `abstract`s and one `#fmea`:
///
/// ```text
///   line   6:  abstract occurrence def Situation;
///   lines 10, 16, 22:  occurrence def Cause / FailureMode / Effect
///   line  28:  item def FMEAItem
///   lines 38, 45, 49, 55:  connection, requirement, requirement, connection
///   line  62:  abstract connection def ControllingMeasure
///   lines 67, 71:  connection def Prevention / Mitigation
///   line 161:  #fmea item def 'Glucose FMEA Item'
/// ```
///
/// `OccurrenceDefinitionPrefix = BasicDefinitionPrefix? ( isIndividual ?= 'individual'
/// ownedRelationship += EmptyMultiplicityMember )? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.9.1), the prefix of the occurrence, item, connection and requirement definitions
/// (8.2.2.9.1, .10, .13.1, .21.1). The file's `enum def`s and `metadata def`s are not among
/// them: neither production opens with this prefix.
#[test]
fn the_occurrence_definition_prefixes_of_14c_write_abstract_twice_and_one_extension() {
    let plain: PrefixReading = (None, false, false, vec![]);
    let abstract_: PrefixReading = (Some("abstract".to_owned()), false, false, vec![]);
    let fmea: PrefixReading = (None, false, false, vec!["#fmea".to_owned()]);
    assert_eq!(
        prefixes_of(LANGUAGE_EXTENSIONS_14C),
        [
            abstract_.clone(), // 6
            plain.clone(),     // 10
            plain.clone(),     // 16
            plain.clone(),     // 22
            plain.clone(),     // 28
            plain.clone(),     // 38
            plain.clone(),     // 45
            plain.clone(),     // 49
            plain.clone(),     // 55
            abstract_,         // 62
            plain.clone(),     // 67
            plain,             // 71
            fmea,              // 161
        ],
        "the thirteen prefixes, in source order"
    );
}

/// `IndividualTest.sysml`, whose eight `individual`s belong to only seven prefixes:
///
/// ```text
///   line  2:  individual def IO1;              an IndividualDefinition: NO prefix
///   line  3:  individual occurrence def IO2    individual
///   line  7:  individual item def II1          individual
///   line 11:  item def I                       plain
///   line 14:  individual item def II2 :> I     individual
///   line 18:  individual part def IP1          individual
///   line 22:  part def P                       plain
///   line 25:  individual part def IP2 :> P     individual
///   line 29:  individual action def AP1        individual
///   line 33:  action def A                     plain
///   line 36:  individual action def IA2 :> A   individual
/// ```
///
/// Line 2 is why the file was picked. `IndividualDefinition : OccurrenceDefinition =
/// BasicDefinitionPrefix? isIndividual ?= 'individual' DefinitionExtensionKeyword* 'def'
/// Definition ownedRelationship += EmptyMultiplicityMember` (`SysML` 8.2.2.9.1) writes its
/// `individual` without an `OccurrenceDefinitionPrefix` around it. So a count of `individual`
/// keywords is not a count of individual prefixes. Each of the other seven carries
/// `ownedRelationship += EmptyMultiplicityMember` with its `individual`. The Pilot writes
/// `IndividualDefinition`'s multiplicity straight after `individual` (`SysML.xtext:816`),
/// not last; it consumes no tokens, so both accept the same text, and `individual_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) records that no deviation is needed.
#[test]
fn the_individual_prefixes_of_individual_test_are_seven_of_its_eight_individuals() {
    let plain: PrefixReading = (None, false, false, vec![]);
    let individual: PrefixReading = (None, true, true, vec![]);
    assert_eq!(
        prefixes_of(INDIVIDUAL_TEST),
        [
            individual.clone(), // 3
            individual.clone(), // 7
            plain.clone(),      // 11
            individual.clone(), // 14
            individual.clone(), // 18
            plain.clone(),      // 22
            individual.clone(), // 25
            individual.clone(), // 29
            plain,              // 33
            individual,         // 36
        ],
        "ten prefixes, in source order; line 2's `individual` is not a prefix's"
    );
}

/// Written by hand: prefixes that write more than one slot, and more than one
/// user-defined keyword.
///
/// ```text
/// #A #B part def X;                        two extension keywords, in order
/// abstract individual #A #B part def Y;    every slot, in the production's order
/// ```
///
/// `OccurrenceDefinitionPrefix = BasicDefinitionPrefix? ( isIndividual ?= 'individual'
/// ownedRelationship += EmptyMultiplicityMember )? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.9.1), and "It is also possible to include more than one user defined-keyword in
/// a declaration" (7.27.4, receipt 0f2c5bd1). Hand-written because no corpus prefix writes
/// two slots or two keywords: of 1,020, the 50 that write anything write exactly one. So
/// the corpus cannot tell `extension_keywords()` from one that reversed them or kept only
/// the first, and both survived the 610-tree sweep.
#[test]
fn a_prefix_writes_its_slots_together_and_its_keywords_in_order() {
    let parse = trees::parsed(
        "package P {\n\t#A #B part def X;\n\tabstract individual #A #B part def Y;\n}",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<PrefixReading> = parse
        .syntax()
        .descendants()
        .filter_map(sv2_ast::OccurrenceDefinitionPrefix::cast)
        .map(|prefix| {
            (
                prefix
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                prefix.is_individual(),
                prefix.multiplicity().is_some(),
                prefix
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (None, false, false, vec!["#A".to_owned(), "#B".to_owned()]),
            (
                Some("abstract".to_owned()),
                true,
                true,
                vec!["#A".to_owned(), "#B".to_owned()]
            ),
        ],
        "both keywords in source order, and every slot of the second"
    );
    assert!(
        parse.errors().is_empty(),
        "both are well-formed: {:?}",
        parse.errors()
    );
}

const VARIATION_DEFINITIONS: &str = "vendor/corpus/sysml/src/training/36. Variability/\
                                     Variation Definitions.sysml";
const AHF_CORE_LIB: &str =
    "vendor/corpus/sysml/src/examples/Arrowhead Framework Example/AHFCoreLib.sysml";

/// What one `DefinitionPrefix` says: its basic prefix's text and its extension keywords.
fn definition_prefixes_of(relative: &str) -> Vec<(Option<String>, Vec<String>)> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::DefinitionPrefix::cast)
        .map(|prefix| {
            (
                prefix
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                prefix
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
            )
        })
        .collect()
}

/// `Variation Definitions.sysml` and `AHFCoreLib.sysml`, two of the four corpus files that
/// write a `DefinitionPrefix` with something in it (the others are
/// `VehicleVariabilityModel.sysml` and `AHFNorwayTopics.sysml`, one prefix each):
///
/// ```text
///   Variation Definitions  line  5:  attribute def Diameter            plain
///                          line 25:  variation attribute def ...       variation
///                          line 30:  variation part def EngineChoices  NOT a DefinitionPrefix
///   AHFCoreLib             lines 7, 12, 15, 19:  #service port def ...
/// ```
///
/// `DefinitionPrefix : Definition = BasicDefinitionPrefix? DefinitionExtensionKeyword*`
/// (`SysML` 8.2.2.6.1), the prefix of `AttributeDefinition` (8.2.2.7) and `PortDefinition`
/// (8.2.2.12), the definitions that are not occurrences. Line 30 is why the first file
/// was picked. A `part def` is an occurrence definition and opens with an
/// `OccurrenceDefinitionPrefix` (8.2.2.11), so the file writes two `variation`s and only
/// one of them is a `DefinitionPrefix`'s.
#[test]
fn two_corpus_files_write_variation_once_and_service_four_times_in_definition_prefixes() {
    assert_eq!(
        definition_prefixes_of(VARIATION_DEFINITIONS),
        [(None, vec![]), (Some("variation".to_owned()), vec![])],
        "lines 5 and 25; line 30's `variation` is an occurrence definition's"
    );
    let service = (None, vec!["#service".to_owned()]);
    assert_eq!(
        definition_prefixes_of(AHF_CORE_LIB),
        [service.clone(), service.clone(), service.clone(), service],
        "lines 7, 12, 15 and 19"
    );
}

/// Written by hand: a `DefinitionPrefix` writing both slots and two user-defined keywords.
///
/// ```text
/// abstract #A #B attribute def X;
/// ```
///
/// `DefinitionPrefix = BasicDefinitionPrefix? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.6.1), and "It is also possible to include more than one user defined-keyword in
/// a declaration" (7.27.4, receipt 0f2c5bd1). Hand-written because no corpus
/// `DefinitionPrefix` writes two slots or two keywords: of 291, the 7 that write anything
/// write exactly one.
#[test]
fn a_definition_prefix_writes_both_slots_and_its_keywords_in_order() {
    let parse = trees::parsed(
        "package P {\n\tabstract #A #B attribute def X;\n}",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<(Option<String>, Vec<String>)> = parse
        .syntax()
        .descendants()
        .filter_map(sv2_ast::DefinitionPrefix::cast)
        .map(|prefix| {
            (
                prefix
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                prefix
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("abstract".to_owned()),
            vec!["#A".to_owned(), "#B".to_owned()]
        )],
        "both slots, and both keywords in source order"
    );
    assert!(
        parse.errors().is_empty(),
        "well-formed: {:?}",
        parse.errors()
    );
}

const CART_SAMPLE: &str =
    "vendor/corpus/sysml/src/examples/State Space Representation Examples/CartSample.sysml";

/// `CartSample.sysml`, one of the four corpus files that nest a definition inside another
/// definition's body:
///
/// ```text
///   line  5:  part def Cart {                                    owns four
///   line  8:      attribute def CartInput :> Input { ... }
///   line 12:      attribute def CartOutput :> Output { ... }
///   line 16:      attribute def CartState :> StateSpace { ... }
///   line 20:      attribute def CartStateDerivative :> StateDerivative { ... }
///   line 26:  part def Pusher {                                  owns one
///   line 27:      attribute def PusherOutput :> Output { ... }
/// ```
///
/// `Definition = DefinitionDeclaration DefinitionBody` (`SysML` 8.2.2.6.1). Chosen for the
/// nesting: only four of the corpus's 311 files nest a definition in another's body, so a
/// `body()` that reached a nested definition's body, or a `declaration()` that reached a
/// nested declaration, would be invisible on almost every file. Here each definition's
/// declaration names it, and its body owns the definitions written in its braces, and no
/// others.
#[test]
fn the_definitions_of_cart_sample_declare_their_names_and_own_their_nested_definitions() {
    let read: Vec<(String, usize)> = tree_of(CART_SAMPLE)
        .descendants()
        .filter_map(sv2_ast::Definition::cast)
        .map(|definition| {
            let owned = definition.body().map_or(0, |body| {
                body.descendants()
                    .filter(|node| node.kind() == SyntaxKind::Definition)
                    .filter(|nested| {
                        nested
                            .ancestors()
                            .skip(1)
                            .find(|above| above.kind() == SyntaxKind::Definition)
                            .as_ref()
                            == Some(definition.syntax())
                    })
                    .count()
            });
            (
                definition
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string())
                    .unwrap_or_default(),
                owned,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("Cart".to_owned(), 4),
            ("CartInput :> Input".to_owned(), 0),
            ("CartOutput :> Output".to_owned(), 0),
            ("CartState :> StateSpace".to_owned(), 0),
            ("CartStateDerivative :> StateDerivative".to_owned(), 0),
            ("Pusher".to_owned(), 1),
            ("PusherOutput :> Output".to_owned(), 0),
        ],
        "lines 5, 8, 12, 16, 20, 26 and 27, in source order"
    );
}

/// A part definition's two keywords, whether its prefix is `individual`, and what its
/// definition declares.
type PartDefinitionRead = (Option<String>, Option<String>, bool, Option<String>);

const INDIVIDUALS_AND_ROLES: &str =
    "vendor/corpus/sysml/src/training/28. Individuals/Individuals and Roles-1.sysml";

/// `Individuals and Roles-1.sysml`, three part definitions and a part usage that looks
/// like one:
///
/// ```text
///   line  4:  part def Wheel;                                    no prefix
///   line  6:  individual part def Vehicle_1 :> Vehicle { ... }   individual
///   line 11:  individual part def Wheel_1 :> Wheel;              individual
///   line 13:  individual part vehicle_1 : Vehicle_1 { ... }      a PartUsage: no `def`
/// ```
///
/// `PartDefinition = OccurrenceDefinitionPrefix 'part' 'def' Definition` (`SysML`
/// 8.2.2.11). Chosen because it writes the definition with and without a prefix side by
/// side, and line 13 beside them: `PartUsage` (8.2.2.11) writes `part` and no `def`, so it
/// is not one of these, however much it reads like one.
#[test]
fn the_part_definitions_of_individuals_and_roles_read_their_keywords_prefix_and_definition() {
    let read: Vec<PartDefinitionRead> = tree_of(INDIVIDUALS_AND_ROLES)
        .descendants()
        .filter_map(PartDefinition::cast)
        .map(|part| {
            (
                part.part_keyword().map(|token| token.text().to_owned()),
                part.def_keyword().map(|token| token.text().to_owned()),
                part.prefix().is_some_and(|prefix| prefix.is_individual()),
                part.definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    let def = |individual: bool, declaration: &str| {
        (
            Some("part".to_owned()),
            Some("def".to_owned()),
            individual,
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        read,
        [
            def(false, "Wheel"),
            def(true, "Vehicle_1 :> Vehicle"),
            def(true, "Wheel_1 :> Wheel"),
        ],
        "lines 4, 6 and 11, in source order, and not the usage on line 13"
    );
}

/// An attribute definition's two keywords, its prefix's basic prefix, and what its
/// definition declares.
type AttributeDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// `Variation Definitions.sysml`, two attribute definitions and a part definition written
/// with the same prefix keyword:
///
/// ```text
///   line  5:  attribute def Diameter :> ISQ::LengthValue;          no prefix
///   line 25:  variation attribute def DiameterChoices :> Diameter  variation
///   line 30:  variation part def EngineChoices :> Engine           a PartDefinition
/// ```
///
/// `AttributeDefinition = DefinitionPrefix 'attribute' 'def' Definition` (`SysML`
/// 8.2.2.7). Chosen because it is one of the two corpus files whose attribute definition
/// writes a prefix, beside one that writes none, and because line 30 is the same shape
/// with another kind keyword: `PartDefinition` (8.2.2.11) is a sibling built by the same
/// parser method, and none of these.
#[test]
fn the_attribute_definitions_of_variation_definitions_read_their_keywords_prefix_and_definition() {
    let read: Vec<AttributeDefinitionRead> = tree_of(VARIATION_DEFINITIONS)
        .descendants()
        .filter_map(AttributeDefinition::cast)
        .map(|attribute| {
            (
                attribute
                    .attribute_keyword()
                    .map(|token| token.text().to_owned()),
                attribute.def_keyword().map(|token| token.text().to_owned()),
                attribute
                    .prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                attribute
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    let def = |basic: Option<&str>, declaration: &str| {
        (
            Some("attribute".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        read,
        [
            def(None, "Diameter :> ISQ::LengthValue"),
            def(Some("variation"), "DiameterChoices :> Diameter"),
        ],
        "lines 5 and 25, in source order, and not the part definition on line 30"
    );
}

/// An occurrence definition's two keywords, whether its prefix is `individual`, and what
/// its definition declares.
type OccurrenceDefinitionRead = (Option<String>, Option<String>, bool, Option<String>);

const OCCURRENCE_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/OccurrenceTest.sysml";

/// Every `OccurrenceDefinition` in the corpus file at `relative`, read.
fn occurrence_definitions_of(relative: &str) -> Vec<OccurrenceDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::OccurrenceDefinition::cast)
        .map(|occurrence| {
            (
                occurrence
                    .occurrence_keyword()
                    .map(|token| token.text().to_owned()),
                occurrence
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                occurrence
                    .prefix()
                    .is_some_and(|prefix| prefix.is_individual()),
                occurrence
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect()
}

/// `OccurrenceTest.sysml` and `IndividualTest.sysml`, read for their occurrence
/// definitions:
///
/// ```text
///   OccurrenceTest   line  2:  occurrence def Occ { ... }             no prefix
///                    line 13:  occurrence occ : Occ { ... }           an OccurrenceUsage
///                    line 19:  individual occurrence def Ind { ... }  individual
///                    line 23:  individual occurrence ind : ...        an OccurrenceUsage
///   IndividualTest   line  2:  individual def IO1;                    an IndividualDefinition
///                    line  3:  individual occurrence def IO2 { ... }  individual
/// ```
///
/// `OccurrenceDefinition = OccurrenceDefinitionPrefix 'occurrence' 'def' Definition`
/// (`SysML` 8.2.2.9.1). The first file writes the definition with and without a prefix
/// beside usages of the same keyword (`OccurrenceUsage`, 8.2.2.9.2), which write no `def`.
/// The second is chosen for line 2: `IndividualDefinition` (8.2.2.9.1) has the metaclass
/// `OccurrenceDefinition` too ("individual may be used in place of the kind keyword",
/// 7.9.4, receipt 8c84370d), but it is another production, with no `occurrence` keyword
/// and no `OccurrenceDefinitionPrefix`, and this parser builds it as another node.
#[test]
fn the_occurrence_definitions_of_two_simple_tests_read_their_keywords_prefix_and_definition() {
    let def = |individual: bool, declaration: &str| {
        (
            Some("occurrence".to_owned()),
            Some("def".to_owned()),
            individual,
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        occurrence_definitions_of(OCCURRENCE_TEST),
        [def(false, "Occ"), def(true, "Ind")],
        "lines 2 and 19, in source order, and neither usage"
    );
    assert_eq!(
        occurrence_definitions_of(INDIVIDUAL_TEST),
        [def(true, "IO2")],
        "line 3, and not the individual definition on line 2"
    );
}

/// A `simple_definition` production's two keywords, its prefix's basic keyword, and what its
/// definition declares: what the item and later definitions' positive cases compare.
type SimpleDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// `ItemTest.sysml`, read for its item definitions:
///
/// ```text
///   line  3:  item f: A;                 an ItemUsage
///   line  5:  public item def A { ... }  no prefix: `public` is the member's
///   line  6:    item b: B;               an ItemUsage
///   line 10:  abstract item def B { ... } abstract
///   lines 19, 20:  in item a1 / out item a2   ItemUsages
/// ```
///
/// `ItemDefinition = OccurrenceDefinitionPrefix 'item' 'def' Definition` (`SysML`
/// 8.2.2.10). The file writes the definition with and without `abstract`, beside usages of
/// the same keyword (`ItemUsage = OccurrenceUsagePrefix 'item' Usage`, 8.2.2.10), which
/// write no `def`. `public` is a visibility, which the member's prefix owns, not the
/// definition's (8.2.2.5.1).
#[test]
fn the_item_definitions_of_item_test_read_their_keywords_prefix_and_definition() {
    let read: Vec<SimpleDefinitionRead> = tree_of(ITEM_TEST)
        .descendants()
        .filter_map(sv2_ast::ItemDefinition::cast)
        .map(|item| {
            (
                item.item_keyword().map(|token| token.text().to_owned()),
                item.def_keyword().map(|token| token.text().to_owned()),
                item.prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                item.definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    let def = |basic: Option<&str>, declaration: &str| {
        (
            Some("item".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        read,
        [def(None, "A"), def(Some("abstract"), "B")],
        "lines 5 and 10, in source order, and none of the usages"
    );
}

const CONNECTION_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/ConnectionTest.sysml";

/// `ConnectionTest.sysml`, read for its connection definitions:
///
/// ```text
///   lines 12, 16, 17:  connect p to y; ...       ConnectionUsages, with no `connection`
///   line 31:  abstract connection def C { ... }  abstract
///   line 43:  connection bus : C connect (...);  a ConnectionUsage
///   lines 45, 51:  connection : C { ... }, connection { ... }   ConnectionUsages
///   line 57:  abstract flow def F;               a FlowDefinition, a sibling
///   line 67:  connection def AB { ... }          no prefix
/// ```
///
/// `ConnectionDefinition = OccurrenceDefinitionPrefix 'connection' 'def' Definition`
/// (`SysML` 8.2.2.13.1). The file writes the definition with and without `abstract`,
/// beside usages that open with the same keyword and write no `def` (`ConnectionUsage`,
/// 8.2.2.13.1), and beside a flow definition, which `simple_definition` builds with the same
/// method and another node kind.
#[test]
fn the_connection_definitions_of_connection_test_read_their_keywords_prefix_and_definition() {
    let read: Vec<SimpleDefinitionRead> = tree_of(CONNECTION_TEST)
        .descendants()
        .filter_map(sv2_ast::ConnectionDefinition::cast)
        .map(|connection| {
            (
                connection
                    .connection_keyword()
                    .map(|token| token.text().to_owned()),
                connection
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                connection
                    .prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                connection
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    let def = |basic: Option<&str>, declaration: &str| {
        (
            Some("connection".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        read,
        [def(Some("abstract"), "C"), def(None, "AB")],
        "lines 31 and 67, in source order, and neither the usages nor the flow definition"
    );
}

const FLOW_DEFINITION_EXAMPLE: &str =
    "vendor/corpus/sysml/src/training/13. Flows/Flow Definition Example.sysml";

/// Every `FlowDefinition` in the corpus file at `relative`, read.
fn flow_definitions_of(relative: &str) -> Vec<SimpleDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::FlowDefinition::cast)
        .map(|flow| {
            (
                flow.flow_keyword().map(|token| token.text().to_owned()),
                flow.def_keyword().map(|token| token.text().to_owned()),
                flow.prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                flow.definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect()
}

/// The corpus's two flow definitions, one in each of two files:
///
/// ```text
///   ConnectionTest            line 57:  abstract flow def F;             abstract
///                             line 59:  message : F from p to p;         a Message
///   Flow Definition Example   line  6:  flow def FuelFlow { ... }        no prefix
///                             line 16:  flow : FuelFlow of Fuel ...;     a FlowUsage
/// ```
///
/// `FlowDefinition = OccurrenceDefinitionPrefix 'flow' 'def' Definition` (`SysML`
/// 8.2.2.16). Each file writes the definition beside a usage of it that writes no `def`:
/// a `FlowUsage`, or a `Message`, whose metaclass is `FlowUsage` (8.2.2.16). And
/// `ConnectionTest` writes it among connection definitions, which `simple_definition`
/// builds with the same method and another node kind.
#[test]
fn the_flow_definitions_of_two_files_read_their_keywords_prefix_and_definition() {
    let def = |basic: Option<&str>, declaration: &str| {
        (
            Some("flow".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        flow_definitions_of(CONNECTION_TEST),
        [def(Some("abstract"), "F")],
        "line 57, and none of the connection definitions or usages"
    );
    assert_eq!(
        flow_definitions_of(FLOW_DEFINITION_EXAMPLE),
        [def(None, "FuelFlow")],
        "line 6, and not the flow usage on line 16"
    );
}

const ALLOCATION_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/AllocationTest.sysml";

/// `AllocationTest.sysml`, read for its allocation definitions:
///
/// ```text
///   line 19:  allocate l.component to assembly.element;          an AllocationUsage
///   line 22:  allocation def A;                                  no prefix
///   line 24:  allocation def Logical_to_Physical :> A { ... }    no prefix
///   lines 29, 30:  allocation allocation1 / allocation2 : ...    AllocationUsages
///   line 35:  allocate l.component to p.assembly.element;        an AllocationUsage
/// ```
///
/// `AllocationDefinition = OccurrenceDefinitionPrefix 'allocation' 'def' Definition`
/// (`SysML` 8.2.2.15). The file writes the definition with a body and without, beside
/// usages that open with the same keyword or with `allocate` and write no `def`
/// (`AllocationUsage`, 8.2.2.15).
///
/// No corpus file writes a prefix on an allocation definition (all six are listed by
/// `grep -rnE '\ballocation\s+def\b' vendor/corpus`), so this case cannot tell a `prefix()`
/// that answers nothing from one that answers an empty prefix. The sweep can: it asserts
/// the prefix node is there on every allocation definition in every tree.
#[test]
fn the_allocation_definitions_of_allocation_test_read_their_keywords_prefix_and_definition() {
    let read: Vec<SimpleDefinitionRead> = tree_of(ALLOCATION_TEST)
        .descendants()
        .filter_map(sv2_ast::AllocationDefinition::cast)
        .map(|allocation| {
            (
                allocation
                    .allocation_keyword()
                    .map(|token| token.text().to_owned()),
                allocation
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                allocation
                    .prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                allocation
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    let def = |declaration: &str| {
        (
            Some("allocation".to_owned()),
            Some("def".to_owned()),
            None,
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        read,
        [def("A"), def("Logical_to_Physical :> A")],
        "lines 22 and 24, in source order, and none of the usages"
    );
}

const VIEW_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/ViewTest.sysml";

/// `ViewTest.sysml`, read for its one rendering definition, the corpus's only one:
///
/// ```text
///   line 23:  rendering def R;                  no prefix
///   line 25:  rendering r : R;                  a RenderingUsage
///   line 32:  render rendering r1: R[0..1];     a rendering usage, under `render`
///   line 36:  render r;                         a reference, under `render`
///   line 38:  rendering r2;                     a RenderingUsage
/// ```
///
/// `RenderingDefinition = OccurrenceDefinitionPrefix 'rendering' 'def' Definition`
/// (`SysML` 8.2.2.26.4). The file writes it beside four usages, opening with the same
/// keyword or with `render` and writing no `def` (`RenderingUsage`, 8.2.2.26.4;
/// `ViewRenderingMember`, 8.2.2.26.1), and beside the concern, viewpoint and view
/// definitions, none of which `simple_definition` builds.
///
/// The one rendering definition writes no prefix, so this case cannot tell a `prefix()`
/// that answers nothing from one that answers an empty prefix. The sweep can: it asserts
/// the prefix node is there on every rendering definition in every tree.
#[test]
fn the_rendering_definition_of_view_test_reads_its_keywords_prefix_and_definition() {
    let read: Vec<SimpleDefinitionRead> = tree_of(VIEW_TEST)
        .descendants()
        .filter_map(sv2_ast::RenderingDefinition::cast)
        .map(|rendering| {
            (
                rendering
                    .rendering_keyword()
                    .map(|token| token.text().to_owned()),
                rendering.def_keyword().map(|token| token.text().to_owned()),
                rendering
                    .prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                rendering
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("rendering".to_owned()),
            Some("def".to_owned()),
            None,
            Some("R".to_owned()),
        )],
        "line 23, and none of the four usages"
    );
}

/// A port definition's two keywords, its prefix's `#` keywords, and what its definition
/// declares.
type PortDefinitionRead = (Option<String>, Option<String>, Vec<String>, Option<String>);

const CONJUGATION_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/ConjugationTest.sysml";

/// Every `PortDefinition` in the corpus file at `relative`, read.
fn port_definitions_of(relative: &str) -> Vec<PortDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::PortDefinition::cast)
        .map(|port| {
            (
                port.port_keyword().map(|token| token.text().to_owned()),
                port.def_keyword().map(|token| token.text().to_owned()),
                port.prefix()
                    .map(|prefix| {
                        prefix
                            .extension_keywords()
                            .map(|keyword| keyword.text().to_string())
                            .collect()
                    })
                    .unwrap_or_default(),
                port.definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
            )
        })
        .collect()
}

/// `ConjugationTest.sysml` and `AHFCoreLib.sysml`, read for their port definitions:
///
/// ```text
///   ConjugationTest   line  2:  port def P;                              no prefix
///                     lines 5, 6, 10, 11, ...:  port p1: P; port p2: ~P; PortUsages
///   AHFCoreLib        line  7:  #service port def ServiceDiscovery { }   #service
///                     line 12:  #service port def ServiceDiscoveryDD :> ServiceDiscovery
///                     line 15:  #service port def Authorisation { ... }
///                     line 19:  #service port def AuthorisationDD :> Authorisation
///                     line 28:  #service serviceDiscovery : ServiceDiscovery;   no port
/// ```
///
/// `PortDefinition = DefinitionPrefix 'port' 'def' Definition ownedRelationship +=
/// ConjugatedPortDefinitionMember` (`SysML` 8.2.2.12). The first file writes the
/// definition beside usages of it and of its conjugate, which write no `def` (`PortUsage`,
/// 8.2.2.12). No corpus file writes `abstract` or `variation` before `port def`; the
/// second file is chosen because it writes a prefix all the same, a user-defined keyword
/// (`DefinitionExtensionKeyword`, 8.2.2.6.1), and writes it on non-port elements too.
#[test]
fn the_port_definitions_of_two_files_read_their_keywords_prefix_and_definition() {
    let def = |extensions: &[&str], declaration: &str| {
        (
            Some("port".to_owned()),
            Some("def".to_owned()),
            extensions
                .iter()
                .map(|&keyword| keyword.to_owned())
                .collect::<Vec<_>>(),
            Some(declaration.to_owned()),
        )
    };
    assert_eq!(
        port_definitions_of(CONJUGATION_TEST),
        [def(&[], "P")],
        "line 2, and none of the usages"
    );
    assert_eq!(
        port_definitions_of(AHF_CORE_LIB),
        [
            def(&["#service"], "ServiceDiscovery"),
            def(&["#service"], "ServiceDiscoveryDD :> ServiceDiscovery"),
            def(&["#service"], "Authorisation"),
            def(&["#service"], "AuthorisationDD :> Authorisation"),
        ],
        "lines 7, 12, 15 and 19, in source order"
    );
}

/// For every `ConjugatedPortDefinition` in the corpus file at `relative`: what the nearest
/// port definition above it declares, whether it is zero width, and whether what
/// `conjugation()` answers is a `PortConjugation`, zero width.
fn conjugates_of(relative: &str) -> Vec<(Option<String>, bool, bool)> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::ConjugatedPortDefinition::cast)
        .map(|conjugate| {
            (
                conjugate
                    .syntax()
                    .ancestors()
                    .find_map(sv2_ast::PortDefinition::cast)
                    .and_then(|port| port.definition())
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
                conjugate.syntax().text_range().is_empty(),
                conjugate.conjugation().is_some_and(|conjugation| {
                    conjugation.kind() == SyntaxKind::PortConjugation
                        && conjugation.text_range().is_empty()
                }),
            )
        })
        .collect()
}

/// `ConjugationTest.sysml` and `AHFCoreLib.sysml`, read for their conjugated port
/// definitions: one per port definition, and none for a `~`.
///
/// ```text
///   ConjugationTest   line 2:  port def P;              declares ~P without writing it
///                     lines 6, 11, 16, 22, 27, 31:  ... : ~P   six ConjugatedPortTypings
///   AHFCoreLib        lines 7, 12, 15, 19:  #service port def ...   four port definitions
/// ```
///
/// "Every port definition implicitly declares its conjugate": `PortDefinition` ends with
/// `ownedRelationship += ConjugatedPortDefinitionMember`, and `ConjugatedPortDefinition =
/// ownedRelationship += PortConjugation`, `PortConjugation = { }` (`SysML` 8.2.2.12), so
/// each port definition has one, written nowhere and so zero width. The first file is
/// chosen because it writes `~P` six times, and `~` is a `ConjugatedPortTyping` (8.2.2.12),
/// which names the conjugate and declares none: the file has one conjugate, not seven. The
/// second has four port definitions, two of them subclassifying the other two, and a
/// conjugate for each, in source order.
#[test]
fn every_port_definition_has_one_conjugate_and_a_tilde_declares_none() {
    let conjugate = |declaration: &str| (Some(declaration.to_owned()), true, true);
    assert_eq!(
        conjugates_of(CONJUGATION_TEST),
        [conjugate("P")],
        "P's, and nothing for the six `~P`s"
    );
    assert_eq!(
        conjugates_of(AHF_CORE_LIB),
        [
            conjugate("ServiceDiscovery"),
            conjugate("ServiceDiscoveryDD :> ServiceDiscovery"),
            conjugate("Authorisation"),
            conjugate("AuthorisationDD :> Authorisation"),
        ],
        "one per port definition, in source order"
    );
}

/// For every `PortDefinition` under `root`: what it declares, whether its conjugate member
/// is its own last child, and whether that member owns a conjugated port definition.
fn conjugate_members_in(root: &SyntaxNode) -> Vec<(Option<String>, bool, bool)> {
    root.descendants()
        .filter_map(sv2_ast::PortDefinition::cast)
        .map(|port| {
            let member = port.conjugated_port_definition_member();
            (
                port.definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
                member.as_ref().map(|member| member.syntax().clone()) == port.syntax().last_child(),
                member.is_some_and(|member| member.conjugated_port_definition().is_some()),
            )
        })
        .collect()
}

/// `AHFCoreLib.sysml`, read for each port definition's conjugate member:
///
/// ```text
///   line  7:  #service port def ServiceDiscovery { ... }
///   line 12:  #service port def ServiceDiscoveryDD :> ServiceDiscovery{ ... }
///   line 15:  #service port def Authorisation { attribute publickey:String; ... }
///   line 19:  #service port def AuthorisationDD :> Authorisation{ ... }
/// ```
///
/// `PortDefinition = DefinitionPrefix 'port' 'def' Definition ownedRelationship +=
/// ConjugatedPortDefinitionMember`, and `ConjugatedPortDefinitionMember : OwningMembership
/// = ownedRelatedElement += ConjugatedPortDefinition` (`SysML` 8.2.2.12): each port
/// definition owns its member last, after its `Definition`, and the member owns the
/// conjugate. Chosen for four port definitions in a row, each with a body, so a member
/// answered from the wrong port definition would be read against a neighbour's.
#[test]
fn each_port_definition_of_ahf_core_lib_owns_its_conjugate_member_last() {
    let owns = |declaration: &str| (Some(declaration.to_owned()), true, true);
    assert_eq!(
        conjugate_members_in(&tree_of(AHF_CORE_LIB)),
        [
            owns("ServiceDiscovery"),
            owns("ServiceDiscoveryDD :> ServiceDiscovery"),
            owns("Authorisation"),
            owns("AuthorisationDD :> Authorisation"),
        ],
        "lines 7, 12, 15 and 19, in source order"
    );
}

/// A port definition nested in another's body, hand-written because no tree in the
/// repository has one (pinned by `tests/corpus_counts.rs`):
///
/// ```text
/// package P { port def A { port def B; } }
/// ```
///
/// A `DefinitionBody` admits a `DefinitionMember` (`SysML` 8.2.2.6.1), so B is A's member,
/// and each port definition owns its own conjugate member (8.2.2.12). B's comes first in
/// preorder, inside A's body, and A's comes after A's body. So an accessor that searched
/// below A rather than among A's children would answer B's member for A; this case says
/// A answers its own, its last child.
#[test]
fn a_port_definition_nested_in_another_does_not_lend_it_its_conjugate_member() {
    let root = trees::tree(
        "package P { port def A { port def B; } }",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        conjugate_members_in(&root),
        [
            (Some("A".to_owned()), true, true),
            (Some("B".to_owned()), true, true),
        ],
        "A's own member, and B's own"
    );
}

const EXPRESSIONS_KERML: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Expressions.kerml";

const LOGICAL_EXPRESSIONS_15_04: &str = "vendor/corpus/sysml/src/validation/\
     15-Properties-Values-Expressions/15_04-Logical Expressions.sysml";

/// A conditional expression read: its condition, then branch and else branch as written,
/// each with its whitespace collapsed, and whether its `if`, `?` and `else` are its own.
type ConditionalRead = (String, String, String, bool);

/// Every `ConditionalExpression` under `root`, in preorder, read.
fn conditionals_in(root: &SyntaxNode) -> Vec<ConditionalRead> {
    let text = |node: Option<SyntaxNode>| {
        node.map(|node| {
            node.text()
                .to_string()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
    };
    root.descendants()
        .filter_map(sv2_ast::ConditionalExpression::cast)
        .map(|conditional| {
            let own = |token: Option<SyntaxToken>, kind: SyntaxKind| {
                token.is_some_and(|token| {
                    token.kind() == kind && token.parent().as_ref() == Some(conditional.syntax())
                })
            };
            (
                text(conditional.condition()),
                text(conditional.then_branch()),
                text(conditional.else_branch()),
                own(conditional.if_keyword(), SyntaxKind::KwIf)
                    && own(conditional.question_token(), SyntaxKind::Question)
                    && own(conditional.else_keyword(), SyntaxKind::KwElse),
            )
        })
        .collect()
}

/// A conditional read as `conditionals_in` reads a whole one.
fn conditional(condition: &str, then: &str, otherwise: &str) -> ConditionalRead {
    (
        condition.to_owned(),
        then.to_owned(),
        otherwise.to_owned(),
        true,
    )
}

/// `Expressions.kerml` and `15_04-Logical Expressions.sysml`, read for their conditional
/// expressions:
///
/// ```text
///   Expressions        line 14:  b = if x > y? x-y else y-x;
///                      lines 41-44:  xx = if x == 1 and y == 2? a
///                                         else if x == 2? b
///                                         else if x == 3? c
///                                         else 0;
///   Logical Expressions  lines 19-20:  if isHighPerformance? engine istype '6CylEngine'
///                                      else engine istype '4CylEngine'
/// ```
///
/// `ConditionalExpression = 'if' ArgumentMember '?' ArgumentExpressionMember 'else'
/// ArgumentExpressionMember EmptyResultMember` (`KerML` 8.2.5.8.1). The `else` branch is
/// read at the same tier, so the chain on lines 41-44 is three conditionals, each the
/// previous one's else branch, and each answers its own condition and branches, not a
/// nested one's. The first file is chosen for that chain and for operands of three kinds
/// (comparison, `and`, arithmetic); the second for the same production in `SysML`, with
/// `istype` classifications as branches.
#[test]
fn the_conditionals_of_two_files_read_their_own_condition_and_branches() {
    assert_eq!(
        conditionals_in(&tree_of(EXPRESSIONS_KERML)),
        [
            conditional("x > y", "x-y", "y-x"),
            conditional(
                "x == 1 and y == 2",
                "a",
                "if x == 2? b else if x == 3? c else 0"
            ),
            conditional("x == 2", "b", "if x == 3? c else 0"),
            conditional("x == 3", "c", "0"),
        ],
        "line 14, then the chain outermost first"
    );
    assert_eq!(
        conditionals_in(&tree_of(LOGICAL_EXPRESSIONS_15_04)),
        [conditional(
            "isHighPerformance",
            "engine istype '6CylEngine'",
            "engine istype '4CylEngine'"
        )],
        "lines 19-20"
    );
}

/// A conditional nested in the THEN branch, and one in the condition, hand-written because
/// the corpus nests conditionals only in else branches:
///
/// ```text
/// attribute x = if (if p ? q else r) ? if a ? b else c else d;
/// ```
///
/// The then branch is read at tier 15, so it may itself be a bare conditional, and the
/// condition one tier tighter, so a conditional there is parenthesized (`KerML` 8.2.5.8.1,
/// and `conditional_expression` in `crates/sv2-syntax/src/parser/expression.rs`). Both
/// inner conditionals come before the outer one's own `?`, `else` and second branch in
/// preorder, so an accessor searching below the outer node rather than among its children
/// would answer an inner one's. Each answers its own.
#[test]
fn a_conditional_nested_in_a_then_branch_or_condition_lends_the_outer_nothing() {
    let parse = trees::parsed(
        "package P { attribute x = if (if p ? q else r) ? if a ? b else c else d; }",
        sv2_syntax::Language::SysMl,
    );
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    assert_eq!(
        conditionals_in(&parse.syntax()),
        [
            conditional("(if p ? q else r)", "if a ? b else c", "d"),
            conditional("p", "q", "r"),
            conditional("a", "b", "c"),
        ],
        "the outer one first, then the condition's, then the then branch's"
    );
}

/// A conditional binary operator expression read: its left operand, operator and right
/// operand as written, whitespace collapsed, and whether it has its result member.
type ConditionalBinaryRead = (String, String, String, bool);

/// Every `ConditionalBinaryOperatorExpression` under `root`, in preorder, read.
fn conditional_binaries_in(root: &SyntaxNode) -> Vec<ConditionalBinaryRead> {
    let collapse = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = |node: Option<SyntaxNode>| {
        collapse(node.map(|node| node.text().to_string()).unwrap_or_default())
    };
    root.descendants()
        .filter_map(sv2_ast::ConditionalBinaryOperatorExpression::cast)
        .map(|expression| {
            (
                text(expression.left_operand()),
                expression
                    .operator()
                    .map(|operator| operator.text().to_owned())
                    .unwrap_or_default(),
                text(expression.right_operand()),
                expression.result().is_some(),
            )
        })
        .collect()
}

/// `Expressions.kerml`, read for its conditional binary operator expressions:
///
/// ```text
///   line 10:  z : Boolean = aa & true xor zz | false implies z;
///   line 11:  zz : Boolean = aa and true xor aa or false implies z;
///   line 41:  xx = if x == 1 and y == 2? a ...
///   line 47:  partMass + (subparts->collect {...}->reduce '+' ?? 0.0)
/// ```
///
/// `ConditionalBinaryOperatorExpression = ArgumentMember ConditionalBinaryOperator
/// ArgumentExpressionMember EmptyResultMember`, `ConditionalBinaryOperator = '??' | 'or' |
/// 'and' | 'implies'` (`KerML` 8.2.5.8.1). The grouping is the clause's precedence table
/// (`docs/operator-precedence.toml`): `and` binds tighter than `xor`, `xor` than `or`, `or`
/// than `implies`. So line 11 is `(((aa and true) xor aa) or false) implies z`, three of
/// this kind nested in the left operand, each answering its own operator and operands, the
/// outermost first. Line 10 has one: its `&`, `xor` and `|` are
/// `BinaryOperatorExpression`s, which this view does not cast. Chosen because the file
/// writes all four operators.
#[test]
fn the_conditional_binary_expressions_of_expressions_kerml_read_their_own_parts() {
    let read = |left: &str, operator: &str, right: &str| {
        (left.to_owned(), operator.to_owned(), right.to_owned(), true)
    };
    assert_eq!(
        conditional_binaries_in(&tree_of(EXPRESSIONS_KERML)),
        [
            read("aa & true xor zz | false", "implies", "z"),
            read("aa and true xor aa or false", "implies", "z"),
            read("aa and true xor aa", "or", "false"),
            read("aa", "and", "true"),
            read("x == 1", "and", "y == 2"),
            read(
                "subparts->collect {in p; totalMass(partMass, subparts)}->reduce '+'",
                "??",
                "0.0"
            ),
        ],
        "lines 10, 11 (outermost first), 41 and 47"
    );
}

/// `Expressions.kerml` lines 8-12, read for their binary operator expressions:
///
/// ```text
///   line  8:  x = ToString(a * a + 3 == 4);
///   line 10:  z : Boolean = aa & true xor zz | false implies z;
///   line 11:  zz : Boolean = aa and true xor aa or false implies z;
///   line 12:  grp = -x + x * y * y + a ** 3 ^ 4;
/// ```
///
/// `BinaryOperatorExpression = ArgumentMember BinaryOperator ArgumentMember
/// EmptyResultMember` (`KerML` 8.2.5.8.1). The grouping is the clause's precedence table
/// (`docs/operator-precedence.toml`): `*` binds tighter than `+`, `+` than `==`; `&` than
/// `xor`, `xor` than `|`; `^` and `**` share a tier and group to the RIGHT, every other operator to the
/// left. So line 8 is `((a * a) + 3) == 4`, an argument of an invocation, line 10 is `((aa & true) xor zz) | false`, line 11's `xor` sits between
/// `and` and `or` (both conditional, so not read here), and line 12 is
/// `(-x + ((x * y) * y)) + (a ** (3 ^ 4))`: nesting in the left operand and, for `**`, in
/// the right. Each answers its own operands and operator, outermost first. Read up to line
/// 14, where the next expressions begin.
#[test]
fn the_binary_expressions_of_expressions_kerml_group_by_the_precedence_table() {
    let root = tree_of(EXPRESSIONS_KERML);
    let source = root.text().to_string();
    let end = source
        .find("\tb = if x > y?")
        .and_then(|at| u32::try_from(at).ok())
        .map(sv2_syntax::TextSize::from)
        .expect("line 14 is in the file");
    let collapse = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = |node: Option<SyntaxNode>| {
        collapse(node.map(|node| node.text().to_string()).unwrap_or_default())
    };
    let read: Vec<(String, String, String, bool)> = root
        .descendants()
        .filter(|node| node.text_range().end() <= end)
        .filter_map(sv2_ast::BinaryOperatorExpression::cast)
        .map(|expression| {
            (
                text(expression.left_operand()),
                expression
                    .operator()
                    .map(|operator| operator.text().to_owned())
                    .unwrap_or_default(),
                text(expression.right_operand()),
                expression.result().is_some(),
            )
        })
        .collect();
    let row = |left: &str, operator: &str, right: &str| {
        (left.to_owned(), operator.to_owned(), right.to_owned(), true)
    };
    assert_eq!(
        read,
        [
            row("a * a + 3", "==", "4"),
            row("a * a", "+", "3"),
            row("a", "*", "a"),
            row("aa & true xor zz", "|", "false"),
            row("aa & true", "xor", "zz"),
            row("aa", "&", "true"),
            row("aa and true", "xor", "aa"),
            row("-x + x * y * y", "+", "a ** 3 ^ 4"),
            row("-x", "+", "x * y * y"),
            row("x * y", "*", "y"),
            row("x", "*", "y"),
            row("a", "**", "3 ^ 4"),
            row("3", "^", "4"),
        ],
        "lines 8, 10, 11 and 12, outermost first"
    );
}

/// An individual definition's basic prefix, `individual`, `#` keywords and `def` as
/// written, what its definition declares, and whether it owns its empty multiplicity.
type IndividualDefinitionRead = (
    Option<String>,
    Option<String>,
    Vec<String>,
    Option<String>,
    Option<String>,
    bool,
);

/// Every `IndividualDefinition` under `root`, read.
fn individual_definitions_in(root: &SyntaxNode) -> Vec<IndividualDefinitionRead> {
    root.descendants()
        .filter_map(sv2_ast::IndividualDefinition::cast)
        .map(|individual| {
            (
                individual
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                individual
                    .individual_keyword()
                    .map(|token| token.text().to_owned()),
                individual
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                individual
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                individual
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
                individual.multiplicity().is_some(),
            )
        })
        .collect()
}

/// An individual definition with nothing before `individual` and nothing between it and
/// `def`, declaring `declaration`: the only kind the corpus writes.
fn bare_individual(declaration: &str) -> IndividualDefinitionRead {
    (
        None,
        Some("individual".to_owned()),
        vec![],
        Some("def".to_owned()),
        Some(declaration.to_owned()),
        true,
    )
}

const VERIFICATION_CASE_USAGE_EXAMPLE: &str =
    "vendor/corpus/sysml/src/training/34. Verification/Verification Case Usage Example.sysml";

/// `IndividualTest.sysml` and `Verification Case Usage Example.sysml`, read for their
/// individual definitions:
///
/// ```text
///   IndividualTest   line  2:  individual def IO1;                    an IndividualDefinition
///                    lines 3, 7, 14, 18, 25, 29, 36:  individual <kind> def ...
///                              occurrence, item, part and action definitions, each
///                              with an `individual` OccurrenceDefinitionPrefix
///   Verification     line 30:  individual def TestSystem :> MassVerificationSystem;
///                    lines 32, 33:  individual def TestVehicle1 / TestVehicle2 :> Vehicle;
///                    line 35:  individual testSystem : TestSystem ...  a usage, no `def`
/// ```
///
/// `IndividualDefinition : OccurrenceDefinition = BasicDefinitionPrefix? isIndividual ?=
/// 'individual' DefinitionExtensionKeyword* 'def' Definition ownedRelationship +=
/// EmptyMultiplicityMember` (`SysML` 8.2.2.9.1): "individual may be used in place of the
/// kind keyword" (7.9.4, receipt 8c84370d). The first file is chosen because it writes
/// this production once beside seven definitions whose `individual` stands before a kind
/// keyword, which are other productions; the second because it writes it beside an
/// individual usage. Each owns its `EmptyMultiplicityMember`, which the clause puts there
/// and which spans no text.
#[test]
fn the_individual_definitions_of_two_files_read_their_keywords_and_definition() {
    assert_eq!(
        individual_definitions_in(&tree_of(INDIVIDUAL_TEST)),
        [bare_individual("IO1")],
        "line 2, and none of the definitions whose individual is a prefix's"
    );
    assert_eq!(
        individual_definitions_in(&tree_of(VERIFICATION_CASE_USAGE_EXAMPLE)),
        [
            bare_individual("TestSystem :> MassVerificationSystem"),
            bare_individual("TestVehicle1 :> Vehicle"),
            bare_individual("TestVehicle2 :> Vehicle"),
        ],
        "lines 30, 32 and 33, in source order, and not the usage on line 35"
    );
}

/// An individual definition's prefix slots, which no corpus file writes.
///
/// `BasicDefinitionPrefix? 'individual' DefinitionExtensionKeyword* 'def'` (`SysML`
/// 8.2.2.9.1), with `BasicDefinitionPrefix = isAbstract ?= 'abstract' | isVariation ?=
/// 'variation'` and `DefinitionExtensionKeyword = ownedRelationship +=
/// PrefixMetadataMember`, a `#` and a name (8.2.2.6.1). Every individual definition in the
/// corpus writes `individual def` and nothing else before its name (`grep -rnE
/// '\b(abstract|variation)\s+individual\s+def\b|\bindividual\s+#\S+\s+def\b'
/// vendor/corpus` finds none), so `basic_prefix()` and `extension_keywords()` would answer
/// nothing on every corpus tree whatever they did. This text writes each slot: one with
/// `abstract` and one keyword, one with `variation` and two, whose order is the source's.
#[test]
fn an_individual_definition_reads_the_prefix_slots_the_corpus_never_writes() {
    const PREFIXED: &str = "package P {\n\
                            \tmetadata def M;\n\
                            \tmetadata def N;\n\
                            \tabstract individual #M def X;\n\
                            \tvariation individual #N #M def Y;\n\
                            }\n";

    let parse = trees::parsed(PREFIXED, sv2_syntax::Language::SysMl);
    assert!(
        parse.errors().is_empty(),
        "the clauses admit this text, so a diagnostic here is the parser disagreeing \
         with them, not the test being wrong: {:?}",
        parse.errors()
    );
    let written = |basic: &str, keywords: &[&str], declaration: &str| {
        (
            Some(basic.to_owned()),
            Some("individual".to_owned()),
            keywords
                .iter()
                .map(|&keyword| keyword.to_owned())
                .collect::<Vec<_>>(),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            true,
        )
    };
    assert_eq!(
        individual_definitions_in(&parse.syntax()),
        [
            written("abstract", &["#M"], "X"),
            written("variation", &["#N", "#M"], "Y"),
        ],
        "X and Y, each slot as written, in source order"
    );
}

/// An individual definition's slots and multiplicity are its own, not those of one nested
/// in its body.
///
/// `IndividualDefinition = BasicDefinitionPrefix? 'individual'
/// DefinitionExtensionKeyword* 'def' Definition EmptyMultiplicityMember` (`SysML`
/// 8.2.2.9.1), and a `Definition`'s body admits another definition (`DefinitionBodyItem`,
/// 8.2.2.6.1). Here X writes no basic prefix and no `#` keyword, and Y, in X's body, writes
/// both. X's multiplicity is the last element X owns, after its body, so in preorder Y's
/// comes first. Reading descendants rather than children would hand X Y's `abstract`, Y's
/// `#M` and Y's multiplicity. No corpus file nests an individual definition (none writes
/// a prefix slot on one at all), so only this text can tell the two apart.
#[test]
fn an_individual_definition_does_not_claim_the_slots_of_one_in_its_body() {
    const NESTED: &str = "package P {\n\
                          \tmetadata def M;\n\
                          \tindividual def X {\n\
                          \t\tabstract individual #M def Y;\n\
                          \t}\n\
                          }\n";

    let parse = trees::parsed(NESTED, sv2_syntax::Language::SysMl);
    assert!(
        parse.errors().is_empty(),
        "the clauses admit this text, so a diagnostic here is the parser disagreeing \
         with them, not the test being wrong: {:?}",
        parse.errors()
    );
    let root = parse.syntax();
    let individuals: Vec<sv2_ast::IndividualDefinition> = root
        .descendants()
        .filter_map(sv2_ast::IndividualDefinition::cast)
        .collect();
    assert_eq!(
        individuals
            .iter()
            .map(|individual| (
                individual
                    .definition()
                    .and_then(|definition| definition.declaration())
                    .map(|declaration| declaration.syntax().text().to_string()),
                individual
                    .basic_prefix()
                    .map(|basic| basic.syntax().text().to_string()),
                individual
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect::<Vec<_>>(),
                individual
                    .multiplicity()
                    .and_then(|multiplicity| multiplicity.syntax().parent())
                    .as_ref()
                    == Some(individual.syntax()),
            ))
            .collect::<Vec<_>>(),
        [
            (Some("X".to_owned()), None, vec![], true),
            (
                Some("Y".to_owned()),
                Some("abstract".to_owned()),
                vec!["#M".to_owned()],
                true
            ),
        ],
        "X has no slot written and owns its own multiplicity; Y has both slots and its own"
    );
}

/// A requirement or concern definition's two keywords, what its declaration declares, and
/// the first token of its body: `;` or `{`.
type RequirementShapedRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// The first token of `body`, as written.
fn opening(body: &SyntaxNode) -> Option<String> {
    body.first_token().map(|token| token.text().to_owned())
}

const REQUIREMENT_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/RequirementTest.sysml";

/// `RequirementTest.sysml`, read for its requirement definitions:
///
/// ```text
///   line  5:  requirement def R { ... }               R
///   line  9:    requirement;                          a RequirementUsage
///   line 10:    requirement def <'1'> A { ... }       nested in R, with a short name
///   line 15:  requirement def R1 { ... }              R1
///   lines 20, 25:  requirement r : R; / r1 : R1;      RequirementUsages
///   line 33:  requirement def R2 { ... }              R2
/// ```
///
/// `RequirementDefinition = OccurrenceDefinitionPrefix 'requirement' 'def'
/// DefinitionDeclaration RequirementBody` (`SysML` 8.2.2.21.1): no `Definition` node, the
/// declaration and the body are the definition's own. The file writes the definition at
/// the top and nested in another's body, with a short name, beside usages of the same
/// keyword that write no `def` (`RequirementUsage`, 8.2.2.21.2). In preorder the nested
/// one comes before R's later siblings.
///
/// No corpus file writes a prefix on a requirement definition (`grep -rnE
/// '\b(abstract|variation|individual)\s+requirement\s+def\b|#\S+\s+requirement\s+def'
/// vendor/corpus` finds none), so this case cannot tell a `prefix()` that answers nothing
/// from one that answers an empty prefix. The sweep can: it asserts the prefix node is
/// there on every requirement definition in every tree.
#[test]
fn the_requirement_definitions_of_requirement_test_read_their_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(REQUIREMENT_TEST)
        .descendants()
        .filter_map(sv2_ast::RequirementDefinition::cast)
        .map(|requirement| {
            (
                requirement
                    .requirement_keyword()
                    .map(|token| token.text().to_owned()),
                requirement
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                requirement
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                requirement
                    .body()
                    .as_ref()
                    .map(AstNode::syntax)
                    .and_then(opening),
            )
        })
        .collect();
    let def = |declaration: &str| {
        (
            Some("requirement".to_owned()),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            Some("{".to_owned()),
        )
    };
    assert_eq!(
        read,
        [def("R"), def("<'1'> A"), def("R1"), def("R2")],
        "lines 5, 10, 15 and 33, in preorder, and none of the usages"
    );
}

/// `ViewTest.sysml`, read for its concern definitions:
///
/// ```text
///   line  9:  concern def C { subject; stakeholder s : S; }   C
///   line 14:  concern c : C { ... }                           a ConcernUsage
///   line 29:  frame concern c1;                               a concern usage, under `frame`
///   line 30:  concern c2;                                     a ConcernUsage
/// ```
///
/// `ConcernDefinition = OccurrenceDefinitionPrefix 'concern' 'def' DefinitionDeclaration
/// RequirementBody` (`SysML` 8.2.2.21.3): "specified exactly like a regular requirement
/// definition" with the kind keyword `concern` (7.21.3, receipt 0e50a373), so no
/// `Definition` node. The file writes one with a body holding a subject and a
/// stakeholder, which are `RequirementBody` items and no definition body's, beside usages
/// of the same keyword that write no `def` (`ConcernUsage`, 8.2.2.21.3).
///
/// No corpus file writes a prefix on a concern definition (all three are listed by
/// `grep -rnE '\bconcern\s+def\b' vendor/corpus`), so this case cannot tell a `prefix()`
/// that answers nothing from one that answers an empty prefix. The sweep can: it asserts
/// the prefix node is there on every concern definition in every tree.
#[test]
fn the_concern_definition_of_view_test_reads_its_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(VIEW_TEST)
        .descendants()
        .filter_map(sv2_ast::ConcernDefinition::cast)
        .map(|concern| {
            (
                concern
                    .concern_keyword()
                    .map(|token| token.text().to_owned()),
                concern.def_keyword().map(|token| token.text().to_owned()),
                concern
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                concern
                    .body()
                    .as_ref()
                    .map(AstNode::syntax)
                    .and_then(opening),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("concern".to_owned()),
            Some("def".to_owned()),
            Some("C".to_owned()),
            Some("{".to_owned()),
        )],
        "line 9, and none of the three usages"
    );
}

/// `ViewTest.sysml`, read for its view definitions:
///
/// ```text
///   line 27:  view def V { ... }           V
///   line 34:    view v: V[0..*] { ... }    a ViewUsage, in V's body
///   line 46:  view v : V { ... }           a ViewUsage
/// ```
///
/// `ViewDefinition = OccurrenceDefinitionPrefix 'view' 'def' DefinitionDeclaration
/// ViewDefinitionBody` (`SysML` 8.2.2.26.1): no `Definition` node. The file writes one,
/// whose body holds a viewpoint usage, a `render` and a view usage, beside two usages of
/// the same keyword that write no `def` (`ViewUsage`, 8.2.2.26.2), one nested in its body.
///
/// No corpus file writes a prefix on a view definition, so this case cannot tell a
/// `prefix()` that answers nothing from one that answers an empty prefix. The sweep can:
/// it asserts the prefix node is there on every view definition in every tree.
#[test]
fn the_view_definition_of_view_test_reads_its_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(VIEW_TEST)
        .descendants()
        .filter_map(sv2_ast::ViewDefinition::cast)
        .map(|view| {
            (
                view.view_keyword().map(|token| token.text().to_owned()),
                view.def_keyword().map(|token| token.text().to_owned()),
                view.declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                view.body().as_ref().map(AstNode::syntax).and_then(opening),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("view".to_owned()),
            Some("def".to_owned()),
            Some("V".to_owned()),
            Some("{".to_owned()),
        )],
        "line 27, and neither usage"
    );
}

/// `ViewTest.sysml`, read for its viewpoint definitions:
///
/// ```text
///   line 19:  viewpoint def VP { frame c; }   VP
///   line 28:    viewpoint vp: VP { ... }      a ViewpointUsage, in V's body
/// ```
///
/// `ViewpointDefinition = OccurrenceDefinitionPrefix 'viewpoint' 'def'
/// DefinitionDeclaration RequirementBody` (`SysML` 8.2.2.26.3): no `Definition` node. The
/// file writes one, whose body frames a concern, a `RequirementBody` item and no
/// definition body's (`FramedConcernMember`, 8.2.2.21.1), beside a usage of the same
/// keyword that writes no `def` (`ViewpointUsage`, 8.2.2.26.3).
///
/// No corpus file writes a prefix on a viewpoint definition, so this case cannot tell a
/// `prefix()` that answers nothing from one that answers an empty prefix. The sweep can:
/// it asserts the prefix node is there on every viewpoint definition in every tree.
#[test]
fn the_viewpoint_definition_of_view_test_reads_its_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(VIEW_TEST)
        .descendants()
        .filter_map(sv2_ast::ViewpointDefinition::cast)
        .map(|viewpoint| {
            (
                viewpoint
                    .viewpoint_keyword()
                    .map(|token| token.text().to_owned()),
                viewpoint.def_keyword().map(|token| token.text().to_owned()),
                viewpoint
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                viewpoint
                    .body()
                    .as_ref()
                    .map(AstNode::syntax)
                    .and_then(opening),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            Some("viewpoint".to_owned()),
            Some("def".to_owned()),
            Some("VP".to_owned()),
            Some("{".to_owned()),
        )],
        "line 19, and not the usage on line 28"
    );
}

const CONSTRAINT_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/ConstraintTest.sysml";

/// `ConstraintTest.sysml`, read for its constraint definitions:
///
/// ```text
///   line  6:  constraint def MassAnalysis { ... }    closes with a result expression
///   lines 24, 36, 50, 59:  assert constraint ...     constraint usages, under `assert`
///   line 42:  constraint def MassAnalysis2 { ... }   closes with a result expression
///   line 65:  constraint def MassAnalysis3 { ... }   no result expression
///   lines 70, 88:  constraint massAnalysis3 ... / constraint massLimitation ...
///                                                    ConstraintUsages
/// ```
///
/// `ConstraintDefinition = OccurrenceDefinitionPrefix 'constraint' 'def'
/// DefinitionDeclaration CalculationBody` (`SysML` 8.2.2.20): no `Definition` node. The file
/// writes three, with and without the result expression a `CalculationBody` may close
/// with (8.2.2.19), beside usages of the same keyword that write no `def`
/// (`ConstraintUsage`, 8.2.2.20), several under `assert`.
///
/// No corpus file writes a prefix on a constraint definition, so this case cannot tell a
/// `prefix()` that answers nothing from one that answers an empty prefix. The sweep can:
/// it asserts the prefix node is there on every constraint definition in every tree.
#[test]
fn the_constraint_definitions_of_constraint_test_read_their_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(CONSTRAINT_TEST)
        .descendants()
        .filter_map(sv2_ast::ConstraintDefinition::cast)
        .map(|constraint| {
            (
                constraint
                    .constraint_keyword()
                    .map(|token| token.text().to_owned()),
                constraint
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                constraint
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                constraint.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect();
    let def = |declaration: &str| {
        (
            Some("constraint".to_owned()),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            Some("{".to_owned()),
        )
    };
    assert_eq!(
        read,
        [
            def("MassAnalysis"),
            def("MassAnalysis2"),
            def("MassAnalysis3")
        ],
        "lines 6, 42 and 65, in source order, and none of the usages"
    );
}

/// A calculation definition's two keywords, its prefix's basic keyword, what its
/// declaration declares, and the first token of its body.
type CalculationDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

const CALCULATION_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/CalculationTest.sysml";

const FUEL_ECONOMY_ANALYSIS_10C: &str =
    "vendor/corpus/sysml/src/validation/10-Analysis and Trades/10c-Fuel Economy Analysis.sysml";

/// Every `CalculationDefinition` in the corpus file at `relative`, read.
fn calculation_definitions_of(relative: &str) -> Vec<CalculationDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::CalculationDefinition::cast)
        .map(|calc| {
            (
                calc.calc_keyword().map(|token| token.text().to_owned()),
                calc.def_keyword().map(|token| token.text().to_owned()),
                calc.prefix()
                    .and_then(|prefix| prefix.basic_prefix())
                    .map(|basic| basic.syntax().text().to_string()),
                calc.declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                calc.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `CalculationTest.sysml` and `10c-Fuel Economy Analysis.sysml`, read for their
/// calculation definitions:
///
/// ```text
///   CalculationTest   line 17:  calc def MassSum { ... }                 no prefix
///                     line 22:  calc ms: MassSum { ... }                 a CalculationUsage
///   10c               line 71:  abstract calc def NominalScenario { ... } abstract
///                     lines 75, 76, 80, 149, 155:  calc <name> ...       calculation usages
/// ```
///
/// `CalculationDefinition = OccurrenceDefinitionPrefix 'calc' 'def' DefinitionDeclaration
/// CalculationBody` (`SysML` 8.2.2.19): no `Definition` node. Each file writes the
/// definition beside usages of the same keyword that write no `def` (`CalculationUsage`,
/// 8.2.2.19), some of them parameters. The second is chosen because it is the one
/// corpus file that writes a prefix on a calculation definition (`grep -rnE
/// '\b(abstract|variation|individual)\s+calc\s+def\b|#\S+\s+calc\s+def' vendor/corpus`
/// finds only line 71), so `prefix()` has something to answer.
#[test]
fn the_calculation_definitions_of_two_files_read_their_keywords_prefix_declaration_and_body() {
    let def = |basic: Option<&str>, declaration: &str| {
        (
            Some("calc".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            Some(declaration.to_owned()),
            Some("{".to_owned()),
        )
    };
    assert_eq!(
        calculation_definitions_of(CALCULATION_TEST),
        [def(None, "MassSum")],
        "line 17, and not the usage on line 22"
    );
    assert_eq!(
        calculation_definitions_of(FUEL_ECONOMY_ANALYSIS_10C),
        [def(Some("abstract"), "NominalScenario")],
        "line 71, and none of the five usages"
    );
}

/// An action definition's two keywords, its prefix's basic keyword, whether its prefix
/// writes `individual`, what its declaration declares, and the first token of its body.
type ActionDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    Option<String>,
    Option<String>,
);

const VARIABILITY_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/VariabilityTest.sysml";

/// Every `ActionDefinition` in the corpus file at `relative`, read.
fn action_definitions_of(relative: &str) -> Vec<ActionDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::ActionDefinition::cast)
        .map(|action| {
            let prefix = action.prefix();
            (
                action.action_keyword().map(|token| token.text().to_owned()),
                action.def_keyword().map(|token| token.text().to_owned()),
                prefix
                    .as_ref()
                    .and_then(sv2_ast::OccurrenceDefinitionPrefix::basic_prefix)
                    .map(|basic| basic.syntax().text().to_string()),
                prefix
                    .as_ref()
                    .is_some_and(sv2_ast::OccurrenceDefinitionPrefix::is_individual),
                action
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                action.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `IndividualTest.sysml` and `VariabilityTest.sysml`, read for their action definitions:
///
/// ```text
///   IndividualTest   line 29:  individual action def AP1 { ... }         individual
///                    line 30:    individual action a : AP1;              an ActionUsage
///                    line 33:  action def A { ... }                      no prefix
///                    line 34:    action a : A;                           an ActionUsage
///                    line 36:  individual action def IA2 :> A { ... }    individual
///                    line 37:    individual action :>> a : IA2;          an ActionUsage
///   VariabilityTest  line 23:  variation action def A { ... }            variation
///                    lines 24, 25:  variant action a1; variant action a2; variants
/// ```
///
/// `ActionDefinition = OccurrenceDefinitionPrefix 'action' 'def' DefinitionDeclaration
/// ActionBody` (`SysML` 8.2.2.17.1): no `Definition` node. Every definition here holds,
/// in its body, a usage of the same keyword that writes no `def` (`ActionUsage`,
/// 8.2.2.17.2), most with the same prefix word. Three of the corpus's four prefixed action
/// definitions are here (`grep -rnE
/// '\b(abstract|variation|individual)\s+action\s+def\b|#\S+\s+action\s+def' vendor/corpus`
/// finds lines 29 and 36, line 23, and `AnalysisIndividualExample.sysml` line 77), and
/// `IndividualTest` puts an unprefixed one between two `individual` ones, so `prefix()` must
/// tell `individual` from `variation` from nothing.
#[test]
fn the_action_definitions_of_two_files_read_their_keywords_prefix_declaration_and_body() {
    let def = |basic: Option<&str>, individual: bool, declaration: &str| {
        (
            Some("action".to_owned()),
            Some("def".to_owned()),
            basic.map(str::to_owned),
            individual,
            Some(declaration.to_owned()),
            Some("{".to_owned()),
        )
    };
    assert_eq!(
        action_definitions_of(INDIVIDUAL_TEST),
        [
            def(None, true, "AP1"),
            def(None, false, "A"),
            def(None, true, "IA2 :> A"),
        ],
        "lines 29, 33 and 36, in source order, and none of the usages in their bodies"
    );
    assert_eq!(
        action_definitions_of(VARIABILITY_TEST),
        [def(Some("variation"), false, "A")],
        "line 23, and neither variant usage"
    );
}

const ANALYSIS_INDIVIDUAL_EXAMPLE: &str =
    "vendor/corpus/sysml/src/examples/Individuals Examples/AnalysisIndividualExample.sysml";

const ANALYSIS_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/AnalysisTest.sysml";

/// Every `AnalysisCaseDefinition` in the corpus file at `relative`, read as
/// [`action_definitions_of`] reads an action definition: both keywords, the prefix's basic
/// keyword, whether it writes `individual`, the declaration, and the body's first token.
fn analysis_case_definitions_of(relative: &str) -> Vec<ActionDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::AnalysisCaseDefinition::cast)
        .map(|analysis| {
            let prefix = analysis.prefix();
            (
                analysis
                    .analysis_keyword()
                    .map(|token| token.text().to_owned()),
                analysis.def_keyword().map(|token| token.text().to_owned()),
                prefix
                    .as_ref()
                    .and_then(sv2_ast::OccurrenceDefinitionPrefix::basic_prefix)
                    .map(|basic| basic.syntax().text().to_string()),
                prefix
                    .as_ref()
                    .is_some_and(sv2_ast::OccurrenceDefinitionPrefix::is_individual),
                analysis
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                analysis.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `AnalysisIndividualExample.sysml` and `AnalysisTest.sysml`, read for their analysis
/// case definitions:
///
/// ```text
///   AnalysisIndividualExample
///     line 56:  analysis def FuelEconomyAnalysis { ... }                        no prefix
///     line 76:  individual analysis def FuelEconomyAnalysis_1 :> FuelEconomyAnalysis;
///     line 79:  individual analysis fuelEconomyAnalysis_1 : ... { ... }          a usage
///   AnalysisTest
///     line 13:  analysis def AnalysisCase { ... }                               no prefix
///     line 23:  analysis def AnalysisPlan { ... }                               no prefix
///     lines 30, 34:  analysis <name> : ... { ... }                              usages
/// ```
///
/// `AnalysisCaseDefinition = OccurrenceDefinitionPrefix 'analysis' 'def'
/// DefinitionDeclaration CaseBody` (`SysML` 8.2.2.23): no `Definition` node, and a
/// `CaseBody` that is `;` or a braced body. Each file writes the definitions beside usages
/// of the same keyword that write no `def` (`AnalysisCaseUsage`, 8.2.2.23). The first is
/// chosen because line 76 is the corpus's one prefixed analysis case definition (`grep
/// -rnE '\b(abstract|variation|individual)\s+analysis\s+def\b|#\S+\s+analysis\s+def'
/// vendor/corpus` finds only it), its one with a subclassification and a `;` body, and it
/// sits between an unprefixed definition and an `individual` usage.
#[test]
fn the_analysis_case_definitions_of_two_files_read_their_keywords_prefix_declaration_and_body() {
    let def = |individual: bool, declaration: &str, opens: &str| {
        (
            Some("analysis".to_owned()),
            Some("def".to_owned()),
            None,
            individual,
            Some(declaration.to_owned()),
            Some(opens.to_owned()),
        )
    };
    assert_eq!(
        analysis_case_definitions_of(ANALYSIS_INDIVIDUAL_EXAMPLE),
        [
            def(false, "FuelEconomyAnalysis", "{"),
            def(true, "FuelEconomyAnalysis_1 :> FuelEconomyAnalysis", ";"),
        ],
        "lines 56 and 76, in source order, and not the usage on line 79"
    );
    assert_eq!(
        analysis_case_definitions_of(ANALYSIS_TEST),
        [
            def(false, "AnalysisCase", "{"),
            def(false, "AnalysisPlan", "{"),
        ],
        "lines 13 and 23, and neither usage"
    );
}

const VERIFICATION_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/VerificationTest.sysml";

const VERIFICATION_METADATA_EXAMPLE: &str =
    "vendor/corpus/sysml/src/examples/Metadata Examples/VerificationMetadataExample.sysml";

/// Every `VerificationCaseDefinition` in the corpus file at `relative`, read as
/// [`action_definitions_of`] reads an action definition: both keywords, the prefix's basic
/// keyword, whether it writes `individual`, the declaration, and the body's first token.
fn verification_case_definitions_of(relative: &str) -> Vec<ActionDefinitionRead> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::VerificationCaseDefinition::cast)
        .map(|verification| {
            let prefix = verification.prefix();
            (
                verification
                    .verification_keyword()
                    .map(|token| token.text().to_owned()),
                verification
                    .def_keyword()
                    .map(|token| token.text().to_owned()),
                prefix
                    .as_ref()
                    .and_then(sv2_ast::OccurrenceDefinitionPrefix::basic_prefix)
                    .map(|basic| basic.syntax().text().to_string()),
                prefix
                    .as_ref()
                    .is_some_and(sv2_ast::OccurrenceDefinitionPrefix::is_individual),
                verification
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                verification.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `VerificationTest.sysml` and `VerificationMetadataExample.sysml`, read for their
/// verification case definitions:
///
/// ```text
///   VerificationTest
///     line 15:  verification def VerificationCase { ... }
///     line 24:  verification def VerificationPlan { ... }
///     line 31:    verification verificationCase : VerificationCase;     a usage
///     line 35:    verification verificationPlan : VerificationPlan { ... } a usage
///   VerificationMetadataExample
///     line 5:   verification def MassTest;
///     line 6:   verification massTests:MassTest { ... }                 a usage
/// ```
///
/// `VerificationCaseDefinition = OccurrenceDefinitionPrefix 'verification' 'def'
/// DefinitionDeclaration CaseBody` (`SysML` 8.2.2.24): no `Definition` node, and a
/// `CaseBody` that is `;` or a braced body. Each file writes the definitions beside usages
/// of the same keyword that write no `def` (`VerificationCaseUsage`, 8.2.2.24). The second
/// is chosen for its `;` body, the first for its two braced ones. No corpus file writes a
/// prefix on a verification case definition (`grep -rnE
/// '\b(abstract|variation|individual)\s+verification\s+def\b|#\S+\s+verification\s+def'
/// vendor/corpus` finds none), so every prefix here is empty.
#[test]
fn the_verification_case_definitions_of_two_files_read_their_keywords_declaration_and_body() {
    let def = |declaration: &str, opens: &str| {
        (
            Some("verification".to_owned()),
            Some("def".to_owned()),
            None,
            false,
            Some(declaration.to_owned()),
            Some(opens.to_owned()),
        )
    };
    assert_eq!(
        verification_case_definitions_of(VERIFICATION_TEST),
        [def("VerificationCase", "{"), def("VerificationPlan", "{")],
        "lines 15 and 24, in source order, and neither usage"
    );
    assert_eq!(
        verification_case_definitions_of(VERIFICATION_METADATA_EXAMPLE),
        [def("MassTest", ";")],
        "line 5, and not the usage on line 6"
    );
}

/// A use case definition's three keywords, what its declaration declares, and the first
/// token of its body.
type UseCaseDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

const USE_CASE_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/UseCaseTest.sysml";

const USE_CASE_DEFINITION_EXAMPLE: &str =
    "vendor/corpus/sysml/src/training/35. Use Cases/Use Case Definition Example.sysml";

/// Every `UseCaseDefinition` in the corpus file at `relative`, read.
fn use_case_definitions_of(relative: &str) -> Vec<UseCaseDefinitionRead> {
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::UseCaseDefinition::cast)
        .map(|use_case| {
            (
                token(use_case.use_keyword()),
                token(use_case.case_keyword()),
                token(use_case.def_keyword()),
                use_case
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                use_case.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `UseCaseTest.sysml` and `Use Case Definition Example.sysml`, read for their use case
/// definitions:
///
/// ```text
///   UseCaseTest
///     line  6:  use case def UseSystem { ... }
///     line 14:    include use case uc1 : UC1;           an IncludeUseCaseUsage
///     line 15:    include use case uc2 { ... }          an IncludeUseCaseUsage
///     line 21:  use case def UC1;
///     lines 25, 30, 35, 38:  use case <name> ...       use case usages
///   Use Case Definition Example
///     lines 8, 23, 29:  use case def '<name>' { ... }  unrestricted names
/// ```
///
/// `UseCaseDefinition = OccurrenceDefinitionPrefix 'use' 'case' 'def' DefinitionDeclaration
/// CaseBody` (`SysML` 8.2.2.25): no `Definition` node, and the one definition in the family
/// whose kind is two keywords. The first file is chosen because it writes `use case` eight
/// times and `def` after it only twice: four times as a `UseCaseUsage` (8.2.2.25) and twice
/// inside an `include` (`IncludeUseCaseUsage`, 8.2.2.25), and its two definitions close
/// one with a body and one with `;`. The second writes its names quoted, so the
/// declaration is read as written, quotes and all. No corpus file prefixes a use case
/// definition (`grep -rnE '\b(abstract|variation|individual)\s+use\s+case\s+def\b'
/// vendor/corpus` finds none).
#[test]
fn the_use_case_definitions_of_two_files_read_their_three_keywords_declaration_and_body() {
    let def = |declaration: &str, opens: &str| {
        (
            Some("use".to_owned()),
            Some("case".to_owned()),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            Some(opens.to_owned()),
        )
    };
    assert_eq!(
        use_case_definitions_of(USE_CASE_TEST),
        [def("UseSystem", "{"), def("UC1", ";")],
        "lines 6 and 21, in source order, and none of the six usages"
    );
    assert_eq!(
        use_case_definitions_of(USE_CASE_DEFINITION_EXAMPLE),
        [
            def("'Provide Transportation'", "{"),
            def("'Enter Vehicle'", "{"),
            def("'Exit Vehicle'", "{"),
        ],
        "lines 8, 23 and 29, in source order"
    );
}

/// An enumeration definition's extension keywords, its two keywords, what its declaration
/// declares, and the first token of its body.
type EnumerationDefinitionRead = (
    Vec<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

const ENUMERATION_TEST: &str =
    "vendor/corpus/sysml/src/examples/Simple Tests/EnumerationTest.sysml";

const METADATA_TEST_FILE: &str = "vendor/corpus/sysml/src/examples/Simple Tests/MetadataTest.sysml";

/// Every `EnumerationDefinition` beneath `root`, read.
fn enumeration_definitions_in(root: &SyntaxNode) -> Vec<EnumerationDefinitionRead> {
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::EnumerationDefinition::cast)
        .map(|enumeration| {
            (
                enumeration
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                token(enumeration.enum_keyword()),
                token(enumeration.def_keyword()),
                enumeration
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                enumeration.body().as_ref().and_then(opening),
            )
        })
        .collect()
}

/// An `enum def` read as [`enumeration_definitions_in`] reads it.
fn enumeration(keywords: &[&str], declaration: &str, opens: &str) -> EnumerationDefinitionRead {
    (
        keywords.iter().map(|&keyword| keyword.to_owned()).collect(),
        Some("enum".to_owned()),
        Some("def".to_owned()),
        Some(declaration.to_owned()),
        Some(opens.to_owned()),
    )
}

/// `EnumerationTest.sysml` and `MetadataTest.sysml`, read for their enumeration
/// definitions:
///
/// ```text
///   EnumerationTest
///     line  7:  enum def ColorKind :> Color { ... }
///     lines 15, 18, 21:  enum red { ... }, ...      enumeration usages in its body
///     lines 26, 27:  enum color : ColorKind; ...    enumeration usages
///     line 30:  enum def E1 { a; b; c; ... }
///     line 38:  enum def E2;
///     line 47:  enum def SizeChoice :> Size { ... }
///     line 52:  enum size: SizeChoice = 60.0;       an enumeration usage
///   MetadataTest
///     line  6:  #Security enum def ClassificationLevel :> ScalarValues::Natural { ... }
///     line  9:    #Security enum secret : ClassificationLevel = 2;   a usage in its body
/// ```
///
/// `EnumerationDefinition = DefinitionExtensionKeyword* 'enum' 'def' DefinitionDeclaration
/// EnumerationBody` (`SysML` 8.2.2.8): no prefix node, and a body that is `;` or braced.
/// The first file writes four definitions among six `enum` usages that write no `def`
/// (`EnumerationUsage`, 8.2.2.8), one closed by `;`. The second is the one corpus file that
/// writes an extension keyword on an enumeration definition (`grep -rnE '#\S+\s+enum\s+def'`
/// over the pinned corpus finds only line 6), and writes the same `#Security` on a usage in
/// its body, which is not the definition's.
#[test]
fn the_enumeration_definitions_of_two_files_read_their_keywords_declaration_and_body() {
    assert_eq!(
        enumeration_definitions_in(&tree_of(ENUMERATION_TEST)),
        [
            enumeration(&[], "ColorKind :> Color", "{"),
            enumeration(&[], "E1", "{"),
            enumeration(&[], "E2", ";"),
            enumeration(&[], "SizeChoice :> Size", "{"),
        ],
        "lines 7, 30, 38 and 47, in source order, and none of the six usages"
    );
    assert_eq!(
        enumeration_definitions_in(&tree_of(METADATA_TEST_FILE)),
        [enumeration(
            &["#Security"],
            "ClassificationLevel :> ScalarValues::Natural",
            "{"
        )],
        "line 6 with its one extension keyword, and not the `#Security` usage on line 9"
    );
}

/// Two extension keywords, which no corpus file writes on an enumeration definition (the
/// grep above finds one keyword at most), so the corpus cannot tell `extension_keywords()`
/// from one that stops at the first or reverses them.
///
/// `DefinitionExtensionKeyword*` (`SysML` 8.2.2.8): any number, in the order written, each
/// a `PrefixMetadataMember` (`DefinitionExtensionKeyword`, 8.2.2.6.1), which is `'#'
/// PrefixMetadataUsage` (8.2.2.27). The text is hand-written for exactly that distinction;
/// the expectation is the clause's.
#[test]
fn an_enumeration_definition_reads_two_extension_keywords_in_the_order_written() {
    let root = trees::tree(
        "package P {\n\t#M #N enum def A;\n}\n",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        enumeration_definitions_in(&root),
        [enumeration(&["#M", "#N"], "A", ";")]
    );
}

/// A dependency read: its annotations, its declaration, its identification, `from`, its
/// clients, `to`, its suppliers, and the first token of its body.
type DependencyRead = (
    Vec<String>,
    Option<String>,
    Option<String>,
    bool,
    Vec<String>,
    bool,
    Vec<String>,
    Option<String>,
);

const DEPENDENCIES_KERML: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Dependencies.kerml";

const DEPENDENCY_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/DependencyTest.sysml";

const SIMPLE_VEHICLE_MODEL_ANNEX_A: &str = "vendor/corpus/sysml/src/examples/Vehicle Example/\
                                            SysML v2 Spec Annex A SimpleVehicleModel.sysml";

/// Every `Dependency` in the corpus file at `relative`, read.
fn dependencies_of(relative: &str) -> Vec<DependencyRead> {
    let text = |node: SyntaxNode| node.text().to_string();
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::Dependency::cast)
        .map(|dependency| {
            (
                dependency.prefix_annotations().map(text).collect(),
                dependency.declaration().map(text),
                dependency
                    .identification()
                    .map(|identification| text(identification.syntax().clone())),
                dependency.from_keyword().is_some(),
                dependency
                    .clients()
                    .map(|name| text(name.syntax().clone()))
                    .collect(),
                dependency.to_keyword().is_some(),
                dependency
                    .suppliers()
                    .map(|name| text(name.syntax().clone()))
                    .collect(),
                dependency.body().and_then(|body| opening(body.syntax())),
            )
        })
        .collect()
}

/// `Dependencies.kerml` and `DependencyTest.sysml`, which write the same three dependencies
/// on the same lines, read once in each language:
///
/// ```text
///   line 11:  dependency Use from 'Application Layer' to 'Service Layer';
///   line 12:  dependency from 'Service Layer' to 'Data Layer';
///   line 18:  dependency z to x, y { feature e; }       (KerML; SysML closes with `;`)
/// ```
///
/// `KerML` 8.2.3.2 writes the identification, `from`, the client list, `to` and the
/// supplier list inline, so a `.kerml` dependency owns them. `SysML` 8.2.2.3 names them a
/// `DependencyDeclaration`, so a `.sysml` dependency owns that and none of the parts
/// (ADR-0015). The pair is chosen because it is the same text: what differs between the
/// two reads is the tree and nothing else. Line 12 writes `from` with no name before it,
/// which builds an empty identification; line 18 writes two suppliers and, in `KerML`, a
/// braced body.
#[test]
fn the_same_three_dependencies_read_as_kerml_own_their_parts_and_as_sysml_own_a_declaration() {
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let kerml = |identification: Option<&str>, clients: &[&str], suppliers: &[&str], opens| {
        (
            Vec::new(),
            None,
            identification.map(str::to_owned),
            identification.is_some(),
            names(clients),
            true,
            names(suppliers),
            Some(String::from(opens)),
        )
    };
    assert_eq!(
        dependencies_of(DEPENDENCIES_KERML),
        [
            kerml(
                Some("Use"),
                &["'Application Layer'"],
                &["'Service Layer'"],
                ";"
            ),
            kerml(Some(""), &["'Service Layer'"], &["'Data Layer'"], ";"),
            kerml(None, &["z"], &["x", "y"], "{"),
        ],
        "lines 11, 12 and 18, each owning its parts"
    );
    let sysml = |declaration: &str| {
        (
            Vec::new(),
            Some(declaration.to_owned()),
            None,
            false,
            Vec::new(),
            false,
            Vec::new(),
            Some(";".to_owned()),
        )
    };
    assert_eq!(
        dependencies_of(DEPENDENCY_TEST),
        [
            sysml("Use from 'Application Layer' to 'Service Layer'"),
            sysml("from 'Service Layer' to 'Data Layer'"),
            sysml("z to x, y"),
        ],
        "the same lines, each owning a declaration and none of its parts"
    );
}

/// `SysML v2 Spec Annex A SimpleVehicleModel.sysml`, read for its two dependencies:
///
/// ```text
///   line 863:  dependency from vehicleSpecification to marketSurvey;
///   line 937:  #refinement dependency engine4Cyl to VehicleConfiguration_b::...::engine;
/// ```
///
/// `( ownedRelationship += PrefixMetadataAnnotation )*` (`SysML` 8.2.2.3): line 937 is one
/// of the two corpus dependencies that write an annotation, both this line in the file's
/// two copies (`grep -rnE '#\S+\s+dependency\b'` over the pinned corpus), and line 863
/// writes none, so `prefix_annotations()` must tell them apart.
#[test]
fn the_dependencies_of_the_simple_vehicle_model_read_their_annotations() {
    let read: Vec<(Vec<String>, Option<String>)> = dependencies_of(SIMPLE_VEHICLE_MODEL_ANNEX_A)
        .into_iter()
        .map(|(annotations, declaration, ..)| (annotations, declaration))
        .collect();
    assert_eq!(
        read,
        [
            (
                Vec::new(),
                Some("from vehicleSpecification to marketSurvey".to_owned())
            ),
            (
                vec!["#refinement".to_owned()],
                Some(
                    "engine4Cyl to VehicleConfiguration_b::PartsTree::vehicle_b::engine".to_owned()
                )
            ),
        ],
        "line 863 with no annotation, then line 937 with `#refinement`"
    );
}

/// Two clients and two suppliers in `KerML`, which no tree in the repository writes: the
/// one `KerML` dependency with a comma writes it among the suppliers (`dependency z to x,
/// y`), so the corpus cannot tell `clients()` from one that ends the client list after its
/// first name.
///
/// `client += [QualifiedName] ( ',' client += [QualifiedName] )* 'to' supplier +=
/// [QualifiedName] ( ',' supplier += [QualifiedName] )*` (`KerML` 8.2.3.2): both lists are
/// comma-separated. The text is hand-written for exactly that distinction; the expectation
/// is the clause's.
#[test]
fn a_kerml_dependency_reads_two_clients_and_two_suppliers() {
    let root = trees::tree(
        "package P {\n\tdependency a, b to c, d;\n}\n",
        sv2_syntax::Language::KerMl,
    );
    let read: Vec<(Vec<String>, Vec<String>)> = root
        .descendants()
        .filter_map(sv2_ast::Dependency::cast)
        .map(|dependency| {
            let text = |name: sv2_ast::QualifiedName| name.syntax().text().to_string();
            (
                dependency.clients().map(text).collect(),
                dependency.suppliers().map(text).collect(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(
            vec!["a".to_owned(), "b".to_owned()],
            vec!["c".to_owned(), "d".to_owned()]
        )]
    );
}

const STATE_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/StateTest.sysml";

const STATE_DECOMPOSITION_1: &str =
    "vendor/corpus/sysml/src/training/24. States/State Decomposition-1.sysml";

/// A state definition's two keywords, what its declaration declares, and the first token of
/// its body.
type StateDefinitionRead = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// Every `StateDefinition` in the corpus file at `relative`, read.
fn state_definitions_of(relative: &str) -> Vec<StateDefinitionRead> {
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::StateDefinition::cast)
        .map(|state| {
            (
                token(state.state_keyword()),
                token(state.def_keyword()),
                state
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                state.body().as_ref().and_then(opening),
            )
        })
        .collect()
}

/// `StateTest.sysml` and `State Decomposition-1.sysml`, read for their state definitions:
///
/// ```text
///   StateTest
///     line 11:  state def S { ... }               state usages inside, at lines 15-42
///     lines 48, 58:  state s0 { ... }, state s parallel { ... }   state usages
///   State Decomposition-1
///     line  7:  state def VehicleStates;
///     line  9:  state vehicleStates : VehicleStates { ... }       a usage, and four
///                                                                 nested inside it
/// ```
///
/// `StateDefinition = OccurrenceDefinitionPrefix 'state' 'def' DefinitionDeclaration
/// StateDefBody` (`SysML` 8.2.2.18.1): no `Definition` node, and a body that is `;` or
/// braced. Each file writes its one definition among state usages that write no `def`
/// (`StateUsage`, 8.2.2.18.2), at several depths, one of them `parallel`. The first is
/// chosen for its braced body full of usages; the second for its `;` body beside a usage
/// typed by it. No corpus file prefixes a state definition or writes `parallel` on one
/// (`grep -rnE '\bstate\s+def\b.*\bparallel\b'` over the pinned corpus finds none).
#[test]
fn the_state_definitions_of_two_files_read_their_keywords_declaration_and_body() {
    let def = |declaration: &str, opens: &str| {
        (
            Some("state".to_owned()),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            Some(opens.to_owned()),
        )
    };
    assert_eq!(
        state_definitions_of(STATE_TEST),
        [def("S", "{")],
        "line 11, and none of the usages"
    );
    assert_eq!(
        state_definitions_of(STATE_DECOMPOSITION_1),
        [def("VehicleStates", ";")],
        "line 7, and none of the five usages"
    );
}

const INTERFACE_TEST: &str = "vendor/corpus/sysml/src/examples/Simple Tests/InterfaceTest.sysml";

/// `InterfaceTest.sysml`, read for its interface definitions:
///
/// ```text
///   line  6:  interface def I1 { end port p1: P1; ... }   ends written `end port`
///   line 11:  interface def I2 { end p1: P1; ... }        ends written `end` alone
///   line 23:    interface i1 : I1 connect x.p1 to y.p2;   an InterfaceUsage, in A's body
///   line 24:    abstract interface i = i1;                an InterfaceUsage, prefixed
/// ```
///
/// `InterfaceDefinition = OccurrenceDefinitionPrefix 'interface' 'def'
/// DefinitionDeclaration InterfaceBody` (`SysML` 8.2.2.14.1): no `Definition` node. The
/// file writes two, whose bodies hold the two ways an interface end is written
/// (8.2.2.14.1), beside two usages of the same keyword that write no `def`
/// (`InterfaceUsage`, 8.2.2.14.2), one of them prefixed with `abstract`.
///
/// No corpus file writes a prefix on an interface definition, so this case cannot tell a
/// `prefix()` that answers nothing from one that answers an empty prefix. The sweep can:
/// it asserts the prefix node is there on every interface definition in every tree.
#[test]
fn the_interface_definitions_of_interface_test_read_their_keywords_declaration_and_body() {
    let read: Vec<RequirementShapedRead> = tree_of(INTERFACE_TEST)
        .descendants()
        .filter_map(sv2_ast::InterfaceDefinition::cast)
        .map(|interface| {
            (
                interface
                    .interface_keyword()
                    .map(|token| token.text().to_owned()),
                interface.def_keyword().map(|token| token.text().to_owned()),
                interface
                    .declaration()
                    .map(|declaration| declaration.syntax().text().to_string()),
                interface.body().as_ref().and_then(opening),
            )
        })
        .collect();
    let def = |declaration: &str| {
        (
            Some("interface".to_owned()),
            Some("def".to_owned()),
            Some(declaration.to_owned()),
            Some("{".to_owned()),
        )
    };
    assert_eq!(
        read,
        [def("I1"), def("I2")],
        "lines 6 and 11, and neither usage"
    );
}

/// A metadata definition read: its `abstract`, its extension keywords, its two keywords,
/// what its definition's declaration declares, and the first token of its definition's
/// body.
type MetadataDefinitionRead = (
    Option<String>,
    Vec<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

const METADATA_EXAMPLE_1: &str =
    "vendor/corpus/sysml/src/training/39. Metadata/Metadata Example-1.sysml";

/// Every `MetadataDefinition` beneath `root`, read, the declaration and the body through
/// the typed `Definition` the view hands back.
fn metadata_definitions_in(root: &SyntaxNode) -> Vec<MetadataDefinitionRead> {
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::MetadataDefinition::cast)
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
                definition
                    .as_ref()
                    .and_then(sv2_ast::Definition::declaration)
                    .map(|declaration| declaration.syntax().text().to_string()),
                definition
                    .as_ref()
                    .and_then(sv2_ast::Definition::body)
                    .as_ref()
                    .and_then(opening),
            )
        })
        .collect()
}

/// A `metadata def` read as [`metadata_definitions_in`] reads it.
fn metadata(
    abstract_keyword: Option<&str>,
    keywords: &[&str],
    declaration: &str,
    opens: &str,
) -> MetadataDefinitionRead {
    (
        abstract_keyword.map(str::to_owned),
        keywords.iter().map(|&keyword| keyword.to_owned()).collect(),
        Some("metadata".to_owned()),
        Some("def".to_owned()),
        Some(declaration.to_owned()),
        Some(opens.to_owned()),
    )
}

/// `14c-Language Extensions.sysml` and `Metadata Example-1.sysml`, read for their metadata
/// definitions:
///
/// ```text
///   14c-Language Extensions
///     line  86:  metadata def StatusHolder { ... }
///     lines 90-122:  metadata def <situation> SituationMetadata :> SemanticMetadata { ... }
///                    and seven more, each with a short name and a specialization
///     line 127:  abstract metadata def ControllingMeasureMetadata :> SemanticMetadata { ... }
///     lines 131, 135:  metadata def <prevention> PreventionMetadata ... { ... }, <mitigation>
///     line 154:  @StatusHolder { ... }                 a metadata usage
///   Metadata Example-1
///     line 3:  metadata def SafetyFeature;
///     line 4:  metadata def SecurityFeature { ... }
///     lines 9, 14:  metadata SafetyFeature about ...;  metadata usages, no `def`
/// ```
///
/// `MetadataDefinition = ( isAbstract ?= 'abstract' )? DefinitionExtensionKeyword*
/// 'metadata' 'def' Definition` (`SysML` 8.2.2.27). The first file is the one corpus file
/// that writes `abstract` on a metadata definition (`grep -rnE
/// 'abstract\s+metadata\s+def'` over the pinned corpus finds only line 127), beside eleven
/// that do not, and a usage written with `@`. The second writes a body that is `;` and one
/// that is braced, and two usages written with the word `metadata` and no `def`
/// (`MetadataUsage`, 8.2.2.27), which are not definitions.
#[test]
fn the_metadata_definitions_of_two_files_read_their_keywords_and_definition() {
    let situation = |declaration: &str| metadata(None, &[], declaration, "{");
    assert_eq!(
        metadata_definitions_in(&tree_of(LANGUAGE_EXTENSIONS_14C)),
        [
            situation("StatusHolder"),
            situation("<situation> SituationMetadata :> SemanticMetadata"),
            situation("<cause> CauseMetadata :> SituationMetadata"),
            situation("<failure> FailureModeMetadata :> SituationMetadata"),
            situation("<effect> EffectMetadata :> SituationMetadata"),
            situation("<fmea> FMEAItemMetadata :> SituationMetadata"),
            situation("<causation> CausationMetadata :> SemanticMetadata"),
            situation("<fmeaspec> FMEARequirementMetadata :> SemanticMetadata"),
            situation("<violation> ViolationMetadata :> SemanticMetadata"),
            metadata(
                Some("abstract"),
                &[],
                "ControllingMeasureMetadata :> SemanticMetadata",
                "{"
            ),
            situation("<prevention> PreventionMetadata :> ControllingMeasureMetadata"),
            situation("<mitigation> MitigationMetadata :> ControllingMeasureMetadata"),
        ],
        "lines 86 to 135, in source order, line 127 the one abstract, and not the usage"
    );
    assert_eq!(
        metadata_definitions_in(&tree_of(METADATA_EXAMPLE_1)),
        [
            metadata(None, &[], "SafetyFeature", ";"),
            metadata(None, &[], "SecurityFeature", "{"),
        ],
        "lines 3 and 4, and neither of the two usages"
    );
}

/// `abstract` and two extension keywords together, which no corpus file writes on a
/// metadata definition (`grep -rnE '#\S+\s+metadata\s+def'` over the pinned corpus finds
/// none), so the corpus cannot tell `extension_keywords()` from one that answers nothing,
/// stops at the first or reverses them, nor show `abstract` beside them.
///
/// `( isAbstract ?= 'abstract' )? DefinitionExtensionKeyword*` (`SysML` 8.2.2.27): the
/// `abstract` first, then any number of keywords in the order written, each a
/// `PrefixMetadataMember` (`DefinitionExtensionKeyword`, 8.2.2.6.1), which is `'#'
/// PrefixMetadataUsage` (8.2.2.27). The text is hand-written for exactly that distinction;
/// the expectation is the clause's.
#[test]
fn a_metadata_definition_reads_abstract_and_two_extension_keywords_in_the_order_written() {
    let root = trees::tree(
        "package P {\n\tabstract #M #N metadata def A :> B;\n}\n",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        metadata_definitions_in(&root),
        [metadata(Some("abstract"), &["#M", "#N"], "A :> B", ";")]
    );
}

/// The same words in `KerML` build no metadata definition. `KerML` has no
/// `MetadataDefinition` and does not reserve `def` (`KerML` 8.2.2.6), so `metadata def :
/// T;` is a `MetadataFeature` named `def`, by `MetadataFeatureDeclaration = (
/// Identification ( ':' | 'typed' 'by' ) )? OwnedFeatureTyping` (8.2.5.12). Hand-written,
/// because no `.kerml` file in the corpus writes `metadata def`.
#[test]
fn metadata_def_in_kerml_is_a_metadata_feature_named_def_and_no_definition() {
    let parse = trees::parsed(
        "package P {\n\tmetadata def : T;\n}\n",
        sv2_syntax::Language::KerMl,
    );
    let root = parse.syntax();
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    assert_eq!(metadata_definitions_in(&root), []);
    assert_eq!(
        root.descendants()
            .filter(|node| node.kind() == SyntaxKind::MetadataFeature)
            .count(),
        1,
        "the one metadata feature, named `def`"
    );
}

/// A metadata definition whose body holds another, the inner one `abstract` and with an
/// extension keyword, the outer one with neither. No corpus tree tells the outer view's
/// own `abstract` and extension keywords from the ones written in its body: reading
/// descendants instead of the node's own children survived the whole sweep, for both.
///
/// A metadata definition's `Definition` has a `DefinitionBody`, whose items include
/// definitions (`DefinitionBodyItem`, `SysML` 8.2.2.6.1), so a metadata definition may be
/// written inside one; its `abstract` and `#N` are its own by 8.2.2.27, not the outer
/// one's. Hand-written for exactly that distinction; the expectation is the clauses'.
#[test]
fn a_metadata_definition_does_not_answer_for_the_abstract_or_keywords_of_one_in_its_body() {
    let root = trees::tree(
        "package P {\n\tmetadata def M {\n\t\tabstract #N metadata def Inner;\n\t}\n}\n",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        metadata_definitions_in(&root),
        [
            metadata(None, &[], "M", "{"),
            metadata(Some("abstract"), &["#N"], "Inner", ";"),
        ],
        "M is neither abstract nor keyworded; Inner is both"
    );
}

/// An extended definition read: its basic prefix and its extension keywords as text, its
/// `def`, what its definition's declaration declares, and the first token of its
/// definition's body.
type ExtendedDefinitionRead = (
    Option<String>,
    Vec<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

const USER_KEYWORD_EXAMPLE: &str =
    "vendor/corpus/sysml/src/training/41. Language Extension/User Keyword Example.sysml";

const AHF_NORWAY_TOPICS: &str =
    "vendor/corpus/sysml/src/examples/Arrowhead Framework Example/AHFNorwayTopics.sysml";

/// Every `ExtendedDefinition` beneath `root`, read, the declaration and the body through
/// the typed `Definition` the view hands back.
fn extended_definitions_in(root: &SyntaxNode) -> Vec<ExtendedDefinitionRead> {
    root.descendants()
        .filter_map(sv2_ast::ExtendedDefinition::cast)
        .map(|extended| {
            let definition = extended.definition();
            (
                extended
                    .basic_prefix()
                    .map(|prefix| prefix.syntax().text().to_string()),
                extended
                    .extension_keywords()
                    .map(|keyword| keyword.text().to_string())
                    .collect(),
                extended.def_keyword().map(|token| token.text().to_owned()),
                definition
                    .as_ref()
                    .and_then(sv2_ast::Definition::declaration)
                    .map(|declaration| declaration.syntax().text().to_string()),
                definition
                    .as_ref()
                    .and_then(sv2_ast::Definition::body)
                    .as_ref()
                    .and_then(opening),
            )
        })
        .collect()
}

/// A `#… def` read as [`extended_definitions_in`] reads it.
fn extended(
    basic_prefix: Option<&str>,
    keywords: &[&str],
    declaration: &str,
    opens: &str,
) -> ExtendedDefinitionRead {
    (
        basic_prefix.map(str::to_owned),
        keywords.iter().map(|&keyword| keyword.to_owned()).collect(),
        Some("def".to_owned()),
        Some(declaration.to_owned()),
        Some(opens.to_owned()),
    )
}

/// `User Keyword Example.sysml` and `AHFNorwayTopics.sysml`, read for their extended
/// definitions:
///
/// ```text
///   User Keyword Example
///     line  6:  part def Device { ... }                    a PartDefinition
///     line 12:  #scenario def DeviceFailure { ... }        an ExtendedDefinition
///     lines 16-28:  #cause 'battery old' { ... }, #causation connect ..., #situation,
///                   #failure                               keyworded usages, no `def`
///   AHFNorwayTopics
///     line 11:  #service def APISService { ... }           an ExtendedDefinition
///     line 19:  #servicedd port def APIS_DD :> APISService { ... }
///                                                          a PortDefinition
/// ```
///
/// `ExtendedDefinition : Definition = BasicDefinitionPrefix? DefinitionExtensionKeyword+
/// 'def' Definition` (`SysML` 8.2.2.27): "A user-defined keyword for semantic metadata may
/// also be used to declare a definition or usage without using any language-defined
/// keyword" (7.27.4). Line 12 of the first is the clause's own shape. The keyworded usages
/// beneath it write no `def`, so they are usages and not definitions, and the
/// `#servicedd port def` of
/// the second writes the language-defined keyword `port`, whose `#servicedd` is a
/// `PortDefinition`'s prefix metadata (8.2.2.6.1); neither is an extended definition.
#[test]
fn the_extended_definitions_of_two_files_read_their_keywords_and_definition() {
    assert_eq!(
        extended_definitions_in(&tree_of(USER_KEYWORD_EXAMPLE)),
        [extended(None, &["#scenario"], "DeviceFailure", "{")],
        "line 12, and none of the keyworded usages in its body"
    );
    assert_eq!(
        extended_definitions_in(&tree_of(AHF_NORWAY_TOPICS)),
        [extended(None, &["#service"], "APISService", "{")],
        "line 11, and not the port definition"
    );
}

/// Each basic prefix, and two extension keywords, which no corpus file writes on an
/// extended definition (the two corpus instances each write one keyword and no prefix), so
/// the corpus cannot tell `basic_prefix()` from one that answers nothing, nor
/// `extension_keywords()` from one that stops at the first or reverses them.
///
/// `BasicDefinitionPrefix? DefinitionExtensionKeyword+` (`SysML` 8.2.2.27): the prefix
/// first, `abstract` or `variation` (`BasicDefinitionPrefix`, 8.2.2.6.1), then one or more
/// keywords in the order written, each a `PrefixMetadataMember` (8.2.2.6.1), which is `'#'
/// PrefixMetadataUsage` (8.2.2.27). Hand-written for exactly that distinction; the
/// expectation is the clauses'.
#[test]
fn an_extended_definition_reads_either_basic_prefix_and_keywords_in_the_order_written() {
    let parse = trees::parsed(
        "package P {\n\tabstract #X #Y def A :> B;\n\tvariation #Z def V;\n}\n",
        sv2_syntax::Language::SysMl,
    );
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    assert_eq!(
        extended_definitions_in(&parse.syntax()),
        [
            extended(Some("abstract"), &["#X", "#Y"], "A :> B", ";"),
            extended(Some("variation"), &["#Z"], "V", ";"),
        ]
    );
}

/// An extended definition whose body holds another, the inner one with a basic prefix and
/// a keyword of its own. No corpus tree nests one, so none tells the outer view's own
/// prefix and keywords from the ones written in its body.
///
/// An extended definition's `Definition` has a `DefinitionBody`, whose items include
/// definitions (`DefinitionBodyItem`, `SysML` 8.2.2.6.1), so an extended definition may be
/// written inside one; its `variation` and `#Y` are its own by 8.2.2.27, not the outer
/// one's. Hand-written for exactly that distinction; the expectation is the clauses'.
#[test]
fn an_extended_definition_does_not_answer_for_the_prefix_or_keywords_of_one_in_its_body() {
    let root = trees::tree(
        "package P {\n\t#X def M {\n\t\tvariation #Y def Inner;\n\t}\n}\n",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        extended_definitions_in(&root),
        [
            extended(None, &["#X"], "M", "{"),
            extended(Some("variation"), &["#Y"], "Inner", ";"),
        ],
        "M has no prefix and only `#X`; Inner has `variation` and only `#Y`"
    );
}

/// Every `UnaryOperatorExpression` in the pinned file `relative`, in preorder: its
/// operator's kind, its operand as written, and whether it has its result member.
fn unaries_in(relative: &str) -> Vec<(SyntaxKind, String, bool)> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::UnaryOperatorExpression::cast)
        .map(|expression| {
            (
                expression
                    .operator()
                    .map_or(SyntaxKind::Error, |operator| operator.kind()),
                expression
                    .operand()
                    .map(|operand| operand.text().to_string())
                    .unwrap_or_default(),
                expression.result().is_some(),
            )
        })
        .collect()
}

const FILTERING_KERML: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Filtering.kerml";

const VIEWS_EXAMPLE: &str = "vendor/corpus/sysml/src/training/42. Views/Views Example.sysml";

/// The unary operator expressions of three files, one each, read off the text:
///
/// ```text
///   Expressions.kerml   line 12:  grp = -x + x * y * y + a ** 3 ^ 4;
///   Filtering.kerml     line 44:  filter (Element::name == "System" and not Type::isAbstract) or
///   Views Example.sysml line 30:  expose vehicle::**[not (@Safety)];
/// ```
///
/// `UnaryOperatorExpression = UnaryOperator ArgumentMember EmptyResultMember`,
/// `UnaryOperator = '+' | '-' | '~' | 'not'` (`KerML` 8.2.5.8.1). Unary binds tighter than
/// every binary operator (`docs/operator-precedence.toml`), so line 12's `-` takes `x`
/// alone; `not` likewise takes `Type::isAbstract` alone, and the parenthesized
/// `(@Safety)` whole. Chosen because they are the corpus's two spellings, `-` and `not`;
/// neither `+` nor `~` is written as a unary operator anywhere in it. Each operand is an
/// expression owning its own `EmptyResultMember`, which `result` must not answer.
#[test]
fn the_unary_expressions_of_the_corpus_read_their_operator_and_operand() {
    assert_eq!(
        (
            unaries_in(EXPRESSIONS_KERML),
            unaries_in(FILTERING_KERML),
            unaries_in(VIEWS_EXAMPLE),
        ),
        (
            vec![(SyntaxKind::Minus, "x".to_owned(), true)],
            vec![(SyntaxKind::KwNot, "Type::isAbstract".to_owned(), true)],
            vec![(SyntaxKind::KwNot, "(@Safety)".to_owned(), true)],
        )
    );
}

/// A classification expression read: its operand as written (`None` when there is none),
/// its operator's kind, its type member's kind and text, and whether it has its result.
type ClassificationRead = (Option<String>, SyntaxKind, SyntaxKind, String, bool);

/// Every `ClassificationExpression` under `root`, in preorder, read.
fn classifications_in(root: &SyntaxNode) -> Vec<ClassificationRead> {
    let text = |node: &SyntaxNode| node.text().to_string();
    root.descendants()
        .filter_map(sv2_ast::ClassificationExpression::cast)
        .map(|expression| {
            let member = expression.type_member();
            (
                expression.operand().as_ref().map(text),
                expression
                    .operator()
                    .map_or(SyntaxKind::Error, |operator| operator.kind()),
                member.as_ref().map_or(SyntaxKind::Error, SyntaxNode::kind),
                member.as_ref().map(text).unwrap_or_default(),
                expression.result().is_some(),
            )
        })
        .collect()
}

const CLASSIFICATIONS_KERML: &str =
    "vendor/corpus/kerml/src/examples/Simple Tests/Classifications.kerml";

/// `Classifications.kerml` and `Filtering.kerml`, read for their classification
/// expressions:
///
/// ```text
///   Classifications.kerml line  4:  y = x istype T or x hastype z;
///                         line  6:  a = x as T;
///   Filtering.kerml       line 26:  filter (as Annotations::ApprovalAnnotation).approved and
///                         line 27:         (as Annotations::ApprovalAnnotation).level > 1;
///                         line 34:  private import DesignModel::**[@Structure]
///                         line 35:      [(as Annotations::ApprovalAnnotation).approved and
///                         line 36:       (as Annotations::ApprovalAnnotation).level > 1];
/// ```
///
/// `ClassificationExpression = ArgumentMember? (ClassificationTestOperator
/// TypeReferenceMember | CastOperator TypeResultMember) EmptyResultMember` (`KerML`
/// 8.2.5.8.1). The first file writes the three infix spellings with a left operand, each
/// binding tighter than `or` (`docs/operator-precedence.toml`), so each takes `x` alone;
/// its line 7 `meta` is a `MetaclassificationExpression`, which this view does not cast.
/// The second writes the forms with no left operand, `as` four times and `@` once, each
/// test owning a `TypeReferenceMember` and each cast a `TypeResultMember`.
#[test]
fn the_classification_expressions_of_the_corpus_read_operand_operator_and_type() {
    let test = |operand: Option<&str>, operator: SyntaxKind, name: &str| {
        (
            operand.map(str::to_owned),
            operator,
            SyntaxKind::TypeReferenceMember,
            name.to_owned(),
            true,
        )
    };
    let cast = |operand: Option<&str>, name: &str| {
        (
            operand.map(str::to_owned),
            SyntaxKind::KwAs,
            SyntaxKind::TypeResultMember,
            name.to_owned(),
            true,
        )
    };
    let approval = "Annotations::ApprovalAnnotation";
    assert_eq!(
        (
            classifications_in(&tree_of(CLASSIFICATIONS_KERML)),
            classifications_in(&tree_of(FILTERING_KERML)),
        ),
        (
            vec![
                test(Some("x"), SyntaxKind::KwIstype, "T"),
                test(Some("x"), SyntaxKind::KwHastype, "z"),
                cast(Some("x"), "T"),
            ],
            vec![
                cast(None, approval),
                cast(None, approval),
                test(None, SyntaxKind::At, "Structure"),
                cast(None, approval),
                cast(None, approval),
            ],
        )
    );
}

/// A classification nested in another's left operand, hand-written because no tree in the
/// repository nests one (pinned by `tests/corpus_counts.rs`):
///
/// ```text
/// attribute x = a hastype B istype C;
/// ```
///
/// The classification operators share tier 8 and group to the left
/// (`docs/operator-precedence.toml`), so this is `(a hastype B) istype C`. The inner
/// expression's `ArgumentMember` and `TypeReferenceMember` stand inside the outer one's
/// left operand, before the outer one's own type member in preorder, so an accessor
/// searching below the outer node rather than among its children would answer the inner
/// one's. Each answers its own, the outer first.
#[test]
fn a_classification_nested_in_a_left_operand_lends_the_outer_nothing() {
    let parse = trees::parsed(
        "package P { attribute x = a hastype B istype C; }",
        sv2_syntax::Language::SysMl,
    );
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let test = |operand: &str, operator: SyntaxKind, name: &str| {
        (
            Some(operand.to_owned()),
            operator,
            SyntaxKind::TypeReferenceMember,
            name.to_owned(),
            true,
        )
    };
    assert_eq!(
        classifications_in(&parse.syntax()),
        [
            test("a hastype B", SyntaxKind::KwIstype, "C"),
            test("a", SyntaxKind::KwHastype, "B"),
        ]
    );
}

const METADATA_TEST_KERML: &str =
    "vendor/corpus/kerml/src/examples/Simple Tests/MetadataTest.kerml";

/// Every `MetaclassificationExpression` in the pinned file `relative`, in preorder: its
/// operand, its operator's kind, its type member's kind and text, and whether it has its
/// result.
fn metaclassifications_in(relative: &str) -> Vec<(String, SyntaxKind, SyntaxKind, String, bool)> {
    let text =
        |node: Option<SyntaxNode>| node.map(|node| node.text().to_string()).unwrap_or_default();
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::MetaclassificationExpression::cast)
        .map(|expression| {
            let member = expression.type_member();
            (
                text(expression.operand()),
                expression
                    .operator()
                    .map_or(SyntaxKind::Error, |operator| operator.kind()),
                member.as_ref().map_or(SyntaxKind::Error, SyntaxNode::kind),
                text(member),
                expression.result().is_some(),
            )
        })
        .collect()
}

/// `Classifications.kerml` and `MetadataTest.kerml`, read for their metaclassification
/// expressions:
///
/// ```text
///   Classifications.kerml line  7:  b = x meta KerML::Feature;
///   MetadataTest.kerml    line 50:      SS meta KerML::Type else CC meta KerML::Class;
/// ```
///
/// `MetaclassificationExpression = MetadataArgumentMember (MetaclassificationTestOperator
/// TypeReferenceMember | MetaCastOperator TypeResultMember) EmptyResultMember` (`KerML`
/// 8.2.5.8.1). Each is a `meta` cast, so each owns a `TypeResultMember`, and its left
/// operand is the name written before `meta`; line 50's two are the branches of one
/// conditional, then branch first. The corpus writes no `@@`; the malformed case's second
/// line is the only one.
#[test]
fn the_metaclassification_expressions_of_the_corpus_read_operand_operator_and_type() {
    let cast = |operand: &str, name: &str| {
        (
            operand.to_owned(),
            SyntaxKind::KwMeta,
            SyntaxKind::TypeResultMember,
            name.to_owned(),
            true,
        )
    };
    assert_eq!(
        (
            metaclassifications_in(CLASSIFICATIONS_KERML),
            metaclassifications_in(METADATA_TEST_KERML),
        ),
        (
            vec![cast("x", "KerML::Feature")],
            vec![cast("SS", "KerML::Type"), cast("CC", "KerML::Class")],
        )
    );
}

const TRADE_OFF: &str = "vendor/corpus/sysml/src/validation/10-Analysis and Trades/\
                         10b-Trade-off Among Alternative Configurations.sysml";

/// Every `ExtentExpression` in the pinned file `relative`, in preorder: its operator's
/// kind and its type member as written.
fn extents_in(relative: &str) -> Vec<(SyntaxKind, String)> {
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::ExtentExpression::cast)
        .map(|expression| {
            (
                expression
                    .operator()
                    .map_or(SyntaxKind::Error, |operator| operator.kind()),
                expression
                    .type_member()
                    .map(|member| member.text().to_string())
                    .unwrap_or_default(),
            )
        })
        .collect()
}

/// The corpus's two extent expressions, one in each language:
///
/// ```text
///   Classifications.kerml   line  5:  z = (all T)#(3);
///   10b-Trade-off ... .sysml line 76:  subject : Engine[1..*] = all engineChoice;
/// ```
///
/// `ExtentExpression = 'all' TypeReferenceMember` (`KerML` 8.2.5.8.1): the operator, then
/// the type named after it, and no result member.
#[test]
fn the_extent_expressions_of_the_corpus_read_their_type() {
    assert_eq!(
        (extents_in(CLASSIFICATIONS_KERML), extents_in(TRADE_OFF)),
        (
            vec![(SyntaxKind::KwAll, "T".to_owned())],
            vec![(SyntaxKind::KwAll, "engineChoice".to_owned())],
        )
    );
}

const COMMENTS_KERML: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Comments.kerml";

const CLASSES_KERML: &str = "vendor/corpus/kerml/src/examples/Simple Tests/Classes.kerml";

/// Every `Identification` in the pinned file `relative` that writes anything, in
/// preorder: its short name and name as written, `None` where absent, and whether its `<`
/// and `>` are there.
fn identifications_in(relative: &str) -> Vec<(Option<String>, Option<String>, bool, bool)> {
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    tree_of(relative)
        .descendants()
        .filter_map(sv2_ast::Identification::cast)
        .filter(|identification| !identification.syntax().text_range().is_empty())
        .map(|identification| {
            (
                text(identification.short_name()),
                text(identification.name()),
                identification.lt_token().is_some(),
                identification.gt_token().is_some(),
            )
        })
        .collect()
}

/// `Comments.kerml`, read for every identification that writes anything:
///
/// ```text
///   line  3:  package Comments {
///   line 32:  comment cmt /* Named Comment */
///   line 33:  comment cmt_cmt about cmt /* Other Comment about Comment */
///   line 35:  class C {
///   line 42:  class A {
///   line 43:      doc <a> /* Documentation comment on A*/
/// ```
///
/// `Identification = ( '<' NAME '>' )? NAME?` (`KerML` 8.2.3.1). Five write a name alone;
/// line 43's `doc <a>` is the corpus's one identification with a short name and no name,
/// which is why this file was chosen. The other comments and docs write no identification,
/// so theirs are empty and not read; `about cmt` and `about Comments` are references, not
/// identifications.
#[test]
fn the_identifications_of_comments_kerml_read_their_short_name_and_name() {
    let name = |name: &str| (None, Some(name.to_owned()), false, false);
    assert_eq!(
        identifications_in(COMMENTS_KERML),
        [
            name("Comments"),
            name("cmt"),
            name("cmt_cmt"),
            name("C"),
            name("A"),
            (Some("a".to_owned()), None, true, true),
        ]
    );
}

/// `Classes.kerml` lines 5 and 11, read for the identifications that write a short name:
///
/// ```text
///   line  5:  public class <'1'> A {
///   line 11:  abstract class <'2'> B {
/// ```
///
/// Both short names are `UnrestrictedName`s (`KerML` 8.2.2.3), returned with their quotes,
/// each followed by a `BasicName` as the declared name. The file writes no other `<`.
#[test]
fn the_short_names_of_classes_kerml_are_unrestricted_names() {
    let both =
        |short: &str, name: &str| (Some(short.to_owned()), Some(name.to_owned()), true, true);
    assert_eq!(
        identifications_in(CLASSES_KERML)
            .into_iter()
            .filter(|(_, _, lt, _)| *lt)
            .collect::<Vec<_>>(),
        [both("'1'", "A"), both("'2'", "B")]
    );
}

/// A short name written with whitespace inside its brackets, hand-written because no tree
/// in the repository writes one (pinned by `tests/corpus_counts.rs`):
///
/// ```text
/// package < a > A;
/// ```
///
/// White space may separate any two tokens (`KerML` 8.2.2.1), and the parser keeps it
/// inside the `Identification`, between `<`, `a` and `>`. The short name is still the NAME
/// after `<`, not the token after it, so an accessor that counted trivia as tokens would
/// answer a space, or nothing.
#[test]
fn a_short_name_with_spaces_inside_its_brackets_is_still_the_short_name() {
    let parse = trees::parsed("package < a > A;", sv2_syntax::Language::SysMl);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let text = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<_> = parse
        .syntax()
        .descendants()
        .filter_map(sv2_ast::Identification::cast)
        .map(|identification| {
            (
                text(identification.short_name()),
                text(identification.name()),
                identification.lt_token().is_some(),
                identification.gt_token().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [(Some("a".to_owned()), Some("A".to_owned()), true, true)]
    );
}

/// `Classes.kerml`, read for its package declarations:
///
/// ```text
///   line  1:  package Classes {
///   line 22:          package P { }
/// ```
///
/// `PackageDeclaration = 'package' Identification` (`KerML` 8.2.5.13): the keyword, then
/// the identification, here a name alone. Line 22's package is nested in a class body, so
/// each declaration answers its own name, the outer first.
#[test]
fn the_package_declarations_of_classes_kerml_read_keyword_and_name() {
    let read: Vec<_> = tree_of(CLASSES_KERML)
        .descendants()
        .filter_map(sv2_ast::PackageDeclaration::cast)
        .map(|declaration| {
            (
                declaration
                    .package_keyword()
                    .map(|keyword| (keyword.kind(), keyword.text().to_owned())),
                declaration
                    .identification()
                    .and_then(|identification| identification.name())
                    .map(|name| name.text().to_owned()),
            )
        })
        .collect();
    let package = |name: &str| {
        (
            Some((SyntaxKind::KwPackage, "package".to_owned())),
            Some(name.to_owned()),
        )
    };
    assert_eq!(read, [package("Classes"), package("P")]);
}

/// `12a-Dependency.sysml`, read for its package bodies:
///
/// ```text
///   line  1:  package '12a-Dependency' {
///   line  3:      package 'Application Layer';
///   line  4:      package 'Service Layer';
///   line  5:      package 'Data Layer';
///   lines 7-14:   two dependencies, three attributes, one dependency
///   line 16:  }
/// ```
///
/// `PackageBody = ';' | '{' PackageBodyElement* '}'` (`SysML` 8.2.2.5.1). The outer body
/// is the braced form, closed, holding the nine elements of lines 3-14, each owned
/// through a `PackageMember`; the three inner bodies are the `;` form, holding nothing.
/// Chosen because it writes both forms in sixteen lines.
#[test]
fn the_package_bodies_of_12a_dependency_read_both_forms() {
    let read: Vec<_> = tree_of(DEPENDENCY_12A)
        .descendants()
        .filter_map(sv2_ast::PackageBody::cast)
        .map(|body| {
            (
                body.semicolon_token().is_some(),
                body.l_brace_token().is_some(),
                body.r_brace_token().is_some(),
                body.members()
                    .map(|member| member.kind())
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let semicolon = (true, false, false, Vec::new());
    assert_eq!(
        read,
        [
            (false, true, true, vec![SyntaxKind::PackageMember; 9]),
            semicolon.clone(),
            semicolon.clone(),
            semicolon,
        ]
    );
}

/// What a filter-package case compares of each `FilterPackage`: its `KerML` declaration
/// and its `SysML` `FilterPackageImport` as text, and its members as text with each run of
/// whitespace closed up to one space, since a member may span lines.
type FilterPackageSummary = (Option<String>, Option<String>, Vec<String>);

/// Every `FilterPackage` in `root`, in document order, read through its view.
fn filter_packages(root: &SyntaxNode) -> Vec<FilterPackageSummary> {
    root.descendants()
        .filter_map(sv2_ast::FilterPackage::cast)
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
                    .map(|member| {
                        member
                            .text()
                            .to_string()
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect(),
            )
        })
        .collect()
}

/// `Filtering Example-2.sysml` writes two filtered imports, one per package:
///
/// ```text
///   line 28:  public import vehicle::**[@Safety];
///   line 33:  public import vehicle::**[@Safety and (as Safety).isMandatory];
/// ```
///
/// ```text
/// FilterPackage : Package = ownedRelationship += FilterPackageImport
///                           ( ownedRelationship += FilterPackageMember )+
/// FilterPackageImport : Import = ImportDeclaration { visibility = 'public' }
/// FilterPackageMember : ElementFilterMembership = '[' ownedRelatedElement += OwnedExpression ']'
/// ```
///
/// (`SysML` 8.2.2.5.1, `FilterPackageImport` by deviation, `follow_spec`). So each filter
/// package's import is a `FilterPackageImport` holding `vehicle::**`, it has no
/// declaration of its own, and it holds one member per bracket.
#[test]
fn each_filtered_import_of_filtering_example_2_is_a_filter_package_import_and_its_members() {
    let root = tree_of("vendor/corpus/sysml/src/training/40. Filtering/Filtering Example-2.sysml");
    let filtered = |members: &str| {
        (
            None,
            Some("vehicle::**".to_owned()),
            vec![members.to_owned()],
        )
    };
    assert_eq!(
        filter_packages(&root),
        [
            filtered("[@Safety]"),
            filtered("[@Safety and (as Safety).isMandatory]"),
        ],
        "two filter packages, each a `FilterPackageImport` of `vehicle::**` and one member"
    );
}

/// `Filtering.kerml` writes one filtered import, at line 34, with two conditions over
/// three lines:
///
/// ```text
///   private import DesignModel::**[@Structure]
///       [(as Annotations::ApprovalAnnotation).approved and
///        (as Annotations::ApprovalAnnotation).level > 1];
/// ```
///
/// ```text
/// FilterPackage : Package = ownedRelationship += ImportDeclaration
///                           ( ownedRelationship += FilterPackageMember )+
/// ```
///
/// (`KerML` 8.2.3.4.2). `KerML` writes no `FilterPackageImport`, so the declaration is the
/// filter package's own and `filter_package_import()` is `None`. It is the only filter in
/// the corpus with two members, and the only one with trivia between them.
#[test]
fn the_filtered_import_of_filtering_kerml_holds_its_declaration_and_two_members() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Filtering.kerml");
    assert_eq!(
        filter_packages(&root),
        [(
            Some("DesignModel::**".to_owned()),
            None,
            vec![
                "[@Structure]".to_owned(),
                "[(as Annotations::ApprovalAnnotation).approved and \
                 (as Annotations::ApprovalAnnotation).level > 1]"
                    .to_owned(),
            ],
        )],
        "one filter package: `DesignModel::**`, then its two bracketed conditions in order"
    );
}

/// A filter package inside another's condition, written by hand because no tree in the
/// repository writes one (pinned by `tests/corpus_counts.rs`).
///
/// `public import A::**[x.{ public import B::**[@T]; y }];` In `SysML` the condition is a
/// `CollectExpression` (`KerML` 8.2.5.8.2), whose body is read as a `CalculationBody`
/// (deviation `ExpressionBody`), and its items reach `Import` through `CalculationBodyItem`,
/// `ActionBodyItem` and `NonBehaviorBodyItem` (8.2.2.19, 8.2.2.17.1). So the inner import
/// is a whole filtered import of its own, and the outer filter package holds one member,
/// the whole bracket, while the inner holds `[@T]`. `members()` reading descendants
/// would hand the outer one the inner's member too.
#[test]
fn a_filter_package_inside_a_condition_is_not_a_member_of_the_outer_one() {
    let root = trees::tree(
        "package P { public import A::**[x.{ public import B::**[@T]; y }]; }",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        filter_packages(&root),
        [
            (
                None,
                Some("A::**".to_owned()),
                vec!["[x.{ public import B::**[@T]; y }]".to_owned()],
            ),
            (None, Some("B::**".to_owned()), vec!["[@T]".to_owned()]),
        ],
        "the outer filter package holds its one bracket; the inner holds its own"
    );
}

/// What a feature case compares of each `Feature`: its prefix, keyword, metadata member,
/// declaration, value part and body, each as text and empty where absent.
type FeatureSummary = (String, String, String, String, String, String);

/// The `Feature`s in `root` whose declaration is written as one of `names`, in document
/// order, read through the view.
fn features_named(root: &SyntaxNode, names: &[&str]) -> Vec<FeatureSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string()).unwrap_or_default();
    root.descendants()
        .filter_map(sv2_ast::Feature::cast)
        .filter(|feature| {
            feature
                .declaration()
                .is_some_and(|declaration| names.contains(&declaration.text().to_string().as_str()))
        })
        .map(|feature| {
            (
                text(feature.prefix()),
                feature
                    .feature_keyword()
                    .map(|keyword| keyword.text().to_owned())
                    .unwrap_or_default(),
                text(feature.prefix_metadata_member()),
                text(feature.declaration()),
                text(feature.value_part()),
                text(feature.body()),
            )
        })
        .collect()
}

/// `MetadataTest.kerml` writes both forms of `Feature`'s first alternative, side by side,
/// and a feature with a braced body:
///
/// ```text
///   line 33:  private #Classified #Security feature z1;
///   line 34:  abstract #Classified z2;
///   line 36:  feature z {
///   line 37:      #Security #Classified metadata Classified { ... }
///   line 40:  }
/// ```
///
/// ```text
/// Feature = ( FeaturePrefix ( 'feature' | PrefixMetadataMember ) FeatureDeclaration?
///           | ( EndFeaturePrefix | BasicFeaturePrefix ) FeatureDeclaration
///           ) ValuePart? TypeBody
/// FeaturePrefix = ( EndFeaturePrefix OwnedCrossFeatureMember? | BasicFeaturePrefix )
///                 PrefixMetadataMember*
/// ```
///
/// (`KerML` 8.2.4.3.1; `private` is the membership's `MemberPrefix`, 8.2.3.4.1, and not
/// the feature's). `z1` writes its keyword, so both `#`s are the prefix's. `z2` writes no
/// keyword, and the second alternative's prefix takes no `#`, so `#Classified` is the one
/// in the keyword's place and the prefix is `abstract` alone. `z`'s body holds metadata
/// with `#`s of its own, none of them `z`'s.
#[test]
fn the_features_of_metadata_test_carry_their_keyword_or_a_metadata_member_in_its_place() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/MetadataTest.kerml");
    let read = features_named(&root, &["z1", "z2", "z"]);
    let row = |prefix: &str, keyword: &str, metadata: &str, name: &str| {
        (
            prefix.to_owned(),
            keyword.to_owned(),
            metadata.to_owned(),
            name.to_owned(),
            String::new(),
        )
    };
    let without_body: Vec<_> = read
        .iter()
        .map(|(prefix, keyword, metadata, name, value, _)| {
            (
                prefix.clone(),
                keyword.clone(),
                metadata.clone(),
                name.clone(),
                value.clone(),
            )
        })
        .collect();
    assert_eq!(
        without_body,
        [
            row("#Classified #Security", "feature", "", "z1"),
            row("abstract", "", "#Classified", "z2"),
            row("", "feature", "", "z"),
        ],
        "z1 has its keyword and two prefix `#`s; z2 a `#` in the keyword's place; z neither"
    );
    let bodies: Vec<(bool, bool)> = read
        .iter()
        .map(|row| (row.5 == ";", row.5.starts_with('{') && row.5.ends_with('}')))
        .collect();
    assert_eq!(
        bodies,
        [(true, false), (true, false), (false, true)],
        "z1 and z2 end with `;`; z's body is its braces"
    );
}

/// `ProductSelection_N_ary.kerml` writes six end features declared `cart:
/// ShoppingCart[1]`, four of them with cross features, whose declarations stand between
/// the `end` and the `feature`:
///
/// ```text
///   line  9:  end [0..1] feature cart: ShoppingCart[1];
///   line 16:  end inCart[0..1] feature cart: ShoppingCart[1];
///   line 23:  end feature cart: ShoppingCart[1] { member feature inCart[0..1]; }
///   line 67:  end [0..1] feature cart: ShoppingCart[1];
///   line 73:  end inCart1 [0..1] feature cart: ShoppingCart[1];
///   line 79:  end feature cart: ShoppingCart[1] { member feature inCart1[0..1]; }
/// ```
///
/// `FeaturePrefix = ( EndFeaturePrefix OwnedCrossFeatureMember? | ... )` and
/// `OwnedCrossFeature = BasicFeaturePrefix FeatureDeclaration` (`KerML` 8.2.4.3.1). So
/// `[0..1]`, `inCart[0..1]` and `inCart1 [0..1]` are cross features inside the prefix,
/// each a declaration of its own, and the feature's declaration is the one after its
/// keyword. Lines 23 and 79 write the cross feature as a body member instead, so their
/// prefix is the `end` alone and the `inCart` declaration is inside the body.
#[test]
fn an_end_feature_declares_what_follows_its_keyword_not_its_cross_feature() {
    let root = tree_of(
        "vendor/corpus/kerml/src/examples/Association Examples/ProductSelection_N_ary.kerml",
    );
    let read: Vec<(String, String, String, String, String, Option<char>)> =
        features_named(&root, &["cart: ShoppingCart[1]"])
            .into_iter()
            .map(|(prefix, keyword, metadata, name, value, body)| {
                (prefix, keyword, metadata, name, value, body.chars().next())
            })
            .collect();
    let row = |prefix: &str, body: char| {
        (
            prefix.to_owned(),
            "feature".to_owned(),
            String::new(),
            "cart: ShoppingCart[1]".to_owned(),
            String::new(),
            Some(body),
        )
    };
    assert_eq!(
        read,
        [
            row("end [0..1]", ';'),
            row("end inCart[0..1]", ';'),
            row("end", '{'),
            row("end [0..1]", ';'),
            row("end inCart1 [0..1]", ';'),
            row("end", '{'),
        ],
        "a cross feature is the prefix's; the declaration is `cart: ShoppingCart[1]`"
    );
}

/// `Features.kerml` writes the value part in three features of one classifier:
///
/// ```text
///   line 57:  derived var feature vin[1] = identifier;
///   line 61:  var feature w = v.vin;
///   line 63:  feature x = vin;
/// ```
///
/// `ValuePart = FeatureValue`, `FeatureValue = ( '=' | ... ) OwnedExpression` (`SysML`
/// 8.2.2.6.2, which `KerML`'s `Feature` writes as `ValuePart?`, 8.2.4.3.1): after the
/// declaration and before the body.
#[test]
fn the_features_of_features_kerml_carry_their_value_between_declaration_and_body() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Features.kerml");
    let row = |prefix: &str, name: &str, value: &str| {
        (
            prefix.to_owned(),
            "feature".to_owned(),
            String::new(),
            name.to_owned(),
            value.to_owned(),
            ";".to_owned(),
        )
    };
    assert_eq!(
        features_named(&root, &["vin[1]", "w", "x"]),
        [
            row("derived var", "vin[1]", "= identifier"),
            row("var", "w", "= v.vin"),
            row("", "x", "= vin"),
        ],
        "each value is `= <expression>`, between the declaration and the `;`"
    );
}

/// Two steps written by hand, because no tree in the repository writes a step with a value
/// part or one whose prefix holds a cross feature (both pinned by `tests/corpus_counts.rs`):
///
/// ```text
///   end x[1] step s : B;
///   step t : B = x.{in y; y};
/// ```
///
/// `Step = FeaturePrefix 'step' FeatureDeclaration ValuePart? TypeBody` (`KerML`
/// 8.2.5.6.2), and `FeaturePrefix = EndFeaturePrefix OwnedCrossFeatureMember? | ...`
/// (8.2.4.3.1). So `s`'s prefix is `end x[1]`, holding a cross feature whose declaration
/// `x[1]` is the prefix's, not the step's. `t`'s value is a `CollectExpression` (8.2.5.8.2)
/// whose `ExpressionBody` (8.2.5.8.3) owns the feature `in y;`, which ends in a `TypeBody`
/// of its own (8.2.4.3.1): the step's body is the `;` after the value, not that one.
#[test]
fn a_step_answers_its_own_declaration_value_and_body_not_those_nested_in_them() {
    let root = trees::tree(
        "behavior P { end x[1] step s : B; step t : B = x.{in y; y}; }",
        sv2_syntax::Language::KerMl,
    );
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string()).unwrap_or_default();
    let read: Vec<(String, String, String, String, String)> = root
        .descendants()
        .filter_map(sv2_ast::Step::cast)
        .map(|step| {
            (
                text(step.prefix()),
                step.step_keyword()
                    .map(|keyword| keyword.text().to_owned())
                    .unwrap_or_default(),
                text(step.declaration()),
                text(step.value_part()),
                text(step.body()),
            )
        })
        .collect();
    let row = |prefix: &str, name: &str, value: &str| {
        (
            prefix.to_owned(),
            "step".to_owned(),
            name.to_owned(),
            value.to_owned(),
            ";".to_owned(),
        )
    };
    assert_eq!(
        read,
        [
            row("end x[1]", "s : B", ""),
            row("", "t : B", "= x.{in y; y}"),
        ],
        "each step's declaration, value and body are its own"
    );
    // `in y;` ends in a `;` body too, so text cannot tell the two bodies apart. The
    // clause puts the TypeBody last, so the step's body is the step's last child.
    for step in root.descendants().filter_map(sv2_ast::Step::cast) {
        assert_eq!(
            step.body(),
            step.syntax().last_child(),
            "the body is the step's own, at {:?}",
            step.syntax().text_range()
        );
    }
}

/// `TakePicture.kerml` writes its two steps in the plainest form:
///
/// ```text
///   line 11:  step step1: Focus[1];
///   line 12:  step step2: Shoot[1];
/// ```
///
/// `Step = FeaturePrefix 'step' FeatureDeclaration ValuePart? TypeBody` (`KerML`
/// 8.2.5.6.2): an empty prefix, the keyword, the declaration, no value and a `;`.
#[test]
fn the_steps_of_take_picture_are_a_keyword_a_declaration_and_a_semicolon() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Behavior Examples/TakePicture.kerml");
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string());
    let read: Vec<[Option<String>; 5]> = root
        .descendants()
        .filter_map(sv2_ast::Step::cast)
        .map(|step| {
            [
                text(step.prefix()),
                step.step_keyword().map(|keyword| keyword.text().to_owned()),
                text(step.declaration()),
                text(step.value_part()),
                text(step.body()),
            ]
        })
        .collect();
    let row = |name: &str| {
        [
            Some(String::new()),
            Some("step".to_owned()),
            Some(name.to_owned()),
            None,
            Some(";".to_owned()),
        ]
    };
    assert_eq!(
        read,
        [row("step1: Focus[1]"), row("step2: Shoot[1]")],
        "two steps, each `step <declaration>;`"
    );
}

/// What a connector's accessors answer, as text, with the declaration's kind beside its
/// text. Each text is trimmed: where the trivia between two slots is attached is the
/// parser's choice, and the clause says nothing about it.
type ConnectorSummary = [Option<String>; 6];

/// Every connector under `root`, in preorder, as a [`ConnectorSummary`].
fn connectors(root: &SyntaxNode) -> Vec<ConnectorSummary> {
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string().trim().to_owned());
    root.descendants()
        .filter_map(sv2_ast::Connector::cast)
        .map(|connector| {
            [
                text(connector.prefix()),
                connector
                    .connector_keyword()
                    .map(|keyword| keyword.text().to_owned()),
                connector
                    .declaration()
                    .map(|declaration| format!("{:?}", declaration.kind())),
                text(connector.declaration()),
                text(connector.value_part()),
                text(connector.body()),
            ]
        })
        .collect()
}

/// One expected [`ConnectorSummary`]; `declaration` is the kind and the text, or `None`.
fn connector_row(
    prefix: &str,
    declaration: Option<(&str, &str)>,
    value: Option<&str>,
    body: &str,
) -> ConnectorSummary {
    [
        Some(prefix.to_owned()),
        Some("connector".to_owned()),
        declaration.map(|(kind, _)| kind.to_owned()),
        declaration.map(|(_, text)| text.to_owned()),
        value.map(str::to_owned),
        Some(body.to_owned()),
    ]
}

/// `Connectors.kerml` writes a connector in each of the first alternative's shapes and in
/// the binary form, with and without a name:
///
/// ```text
///   line 7:   connector c1 from a to b;
///   line 8:   abstract connector c2 = c1;
///   line 9:   connector = c2 {
///   line 10:      end feature references a;
///   line 11:      end feature references b;
///   line 12:  }
///   line 34:  connector :> a.c1 from a.a to a.b;
/// ```
///
/// `Connector = FeaturePrefix 'connector' ( FeatureDeclaration? ValuePart? |
/// ConnectorDeclaration ) TypeBody`, and `BinaryConnectorDeclaration = (
/// FeatureDeclaration? 'from' | ... )? ConnectorEndMember 'to' ConnectorEndMember`
/// (`KerML` 8.2.5.5.1). So `c1` and line 34's are binary declarations, the `from`
/// included; `c2` is a bare `FeatureDeclaration` and a value; line 9's connector has no
/// declaration, only a value and a braced body.
#[test]
fn the_connectors_of_connectors_kerml_answer_each_declaration_form() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Connectors.kerml");
    let binary = "BinaryConnectorDeclaration";
    assert_eq!(
        connectors(&root),
        [
            connector_row("", Some((binary, "c1 from a to b")), None, ";"),
            connector_row(
                "abstract",
                Some(("FeatureDeclaration", "c2")),
                Some("= c1"),
                ";"
            ),
            connector_row(
                "",
                None,
                Some("= c2"),
                "{\n\t\t\tend feature references a;\n\t\t\tend feature references b;\n\t\t}"
            ),
            connector_row("", Some((binary, ":> a.c1 from a.a to a.b")), None, ";"),
        ],
        "four connectors: two binary, one declared with a value, one with a value alone"
    );
}

/// `ProductSelection_N_ary.kerml` writes the n-ary form twice, the second time with a
/// multiplicity on each end:
///
/// ```text
///   line 122:  connector ps1 : ProductSelection (myCart, products, myAccount);
///   line 124:  connector ps2 : ProductSelection ([1] myCart, [0..1] products, [1] myAccount);
/// ```
///
/// `NaryConnectorDeclaration = FeatureDeclaration? '(' ConnectorEndMember ','
/// ConnectorEndMember ( ',' ConnectorEndMember )* ')'` (`KerML` 8.2.5.5.1): the
/// declaration runs from the name to the `)`, and no value is written.
#[test]
fn the_connectors_of_product_selection_n_ary_are_n_ary_declarations() {
    let root = tree_of(
        "vendor/corpus/kerml/src/examples/Association Examples/ProductSelection_N_ary.kerml",
    );
    let nary = "NaryConnectorDeclaration";
    assert_eq!(
        connectors(&root),
        [
            connector_row(
                "",
                Some((nary, "ps1 : ProductSelection (myCart, products, myAccount)")),
                None,
                ";"
            ),
            connector_row(
                "",
                Some((
                    nary,
                    "ps2 : ProductSelection ([1] myCart, [0..1] products, [1] myAccount)"
                )),
                None,
                ";"
            ),
        ],
        "two n-ary connectors, each `connector <declaration>;`"
    );
}

/// Two connectors written by hand, because no tree in the repository writes a connector
/// whose prefix holds a cross feature, or one whose value owns a body of its own (both
/// pinned by `tests/corpus_counts.rs`):
///
/// ```text
///   end x[1] connector c : C;
///   connector d : C = x.{in y; y};
/// ```
///
/// `FeaturePrefix = EndFeaturePrefix OwnedCrossFeatureMember? | ...` (`KerML` 8.2.4.3.1),
/// so `c`'s prefix is `end x[1]`, whose declaration `x[1]` is the prefix's. `d`'s value is
/// a `CollectExpression` (8.2.5.8.2) whose `ExpressionBody` (8.2.5.8.3) owns the feature
/// `in y;`, ending in a `TypeBody` of its own: the connector's body is the `;` after the
/// value. Neither writes `from`, `to` or a `(` before its `=`, so both are the first
/// alternative (8.2.5.5.1).
#[test]
fn a_connector_answers_its_own_declaration_value_and_body_not_those_nested_in_them() {
    let root = trees::tree(
        "class P { end x[1] connector c : C; connector d : C = x.{in y; y}; }",
        sv2_syntax::Language::KerMl,
    );
    let feature = "FeatureDeclaration";
    assert_eq!(
        connectors(&root),
        [
            connector_row("end x[1]", Some((feature, "c : C")), None, ";"),
            connector_row("", Some((feature, "d : C")), Some("= x.{in y; y}"), ";"),
        ],
        "each connector's declaration, value and body are its own"
    );
    // `in y;` ends in a `;` body too, so text cannot tell the two bodies apart. The
    // clause puts the TypeBody last, so the connector's body is its last child.
    for connector in root.descendants().filter_map(sv2_ast::Connector::cast) {
        assert_eq!(
            connector.body(),
            connector.syntax().last_child(),
            "the body is the connector's own, at {:?}",
            connector.syntax().text_range()
        );
    }
}

/// Every succession under `root`, in preorder: prefix, keyword, declaration and body, each
/// as trimmed text (where the trivia between two slots is attached is the parser's choice).
fn successions(root: &SyntaxNode) -> Vec<[Option<String>; 4]> {
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string().trim().to_owned());
    root.descendants()
        .filter_map(sv2_ast::Succession::cast)
        .map(|succession| {
            [
                text(succession.prefix()),
                succession
                    .succession_keyword()
                    .map(|keyword| keyword.text().to_owned()),
                text(succession.declaration()),
                text(succession.body()),
            ]
        })
        .collect()
}

/// One expected row of [`successions`], with an empty prefix.
fn succession_row(declaration: &str, body: &str) -> [Option<String>; 4] {
    [
        Some(String::new()),
        Some("succession".to_owned()),
        Some(declaration.to_owned()),
        Some(body.to_owned()),
    ]
}

/// `Connectors.kerml` writes a succession in each of the declaration's shapes:
///
/// ```text
///   line 22:  succession a then b;
///   line 23:  succession s first a then b;
///   line 24:  succession {
///   line 25:      end feature references a;
///   line 26:      end feature references b;
///   line 27:  }
///   line 28:  succession s1 : AS first a then b;
/// ```
///
/// `Succession = FeaturePrefix 'succession' SuccessionDeclaration TypeBody`, and
/// `SuccessionDeclaration` is a `FeatureDeclaration` with optional `first ... then ...`
/// ends, or an optional `all` and optional ends (`KerML` 8.2.5.5.3). So line 24's
/// declaration is written as nothing at all, and its ends are end features in the body.
#[test]
fn the_successions_of_connectors_kerml_answer_each_declaration_shape() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Connectors.kerml");
    assert_eq!(
        successions(&root),
        [
            succession_row("a then b", ";"),
            succession_row("s first a then b", ";"),
            succession_row(
                "",
                "{\n\t\t\tend feature references a;\n\t\t\tend feature references b;\n\t\t}"
            ),
            succession_row("s1 : AS first a then b", ";"),
        ],
        "four successions: ends alone, named, empty with a braced body, named and typed"
    );
}

/// `TakePicture.kerml` orders each step before a state of the camera:
///
/// ```text
///   line 16:  succession step1 then camera.focusedState;
///   line 17:  succession step2 then camera.shotState;
/// ```
///
/// The second alternative of `SuccessionDeclaration` with its `first` omitted (`KerML`
/// 8.2.5.5.3): the declaration is the two ends and the `then` between them, and the
/// target end is a feature chain. Line 14, `succession flow exposure[1] of Exposure from
/// step1.xrsl to step2.xsf;`, is a `SuccessionFlow` (8.2.5.9.2), another kind, so it is
/// not among them.
#[test]
fn the_successions_of_take_picture_order_a_step_before_a_state() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Behavior Examples/TakePicture.kerml");
    assert_eq!(
        successions(&root),
        [
            succession_row("step1 then camera.focusedState", ";"),
            succession_row("step2 then camera.shotState", ";"),
        ],
        "two successions, each `succession <end> then <end>;`"
    );
}

/// Every binding connector under `root`, in preorder: prefix, keyword, declaration and
/// body, each as trimmed text (where the trivia between two slots is attached is the
/// parser's choice).
fn binding_connectors(root: &SyntaxNode) -> Vec<[Option<String>; 4]> {
    let text = |node: Option<SyntaxNode>| node.map(|n| n.text().to_string().trim().to_owned());
    root.descendants()
        .filter_map(sv2_ast::BindingConnector::cast)
        .map(|binding| {
            [
                text(binding.prefix()),
                binding
                    .binding_keyword()
                    .map(|keyword| keyword.text().to_owned()),
                text(binding.declaration()),
                text(binding.body()),
            ]
        })
        .collect()
}

/// One expected row of [`binding_connectors`], with an empty prefix.
fn binding_row(declaration: &str, body: &str) -> [Option<String>; 4] {
    [
        Some(String::new()),
        Some("binding".to_owned()),
        Some(declaration.to_owned()),
        Some(body.to_owned()),
    ]
}

/// `Connectors.kerml` writes a binding connector in each of the declaration's shapes:
///
/// ```text
///   line 14:  binding a = b;
///   line 15:  binding ab of a = b;
///   line 16:  binding {
///   line 17:      end feature references a;
///   line 18:      end feature references b;
///   line 19:  }
///   line 20:  binding ab1 : AS of a = b;
/// ```
///
/// `BindingConnector = FeaturePrefix 'binding' BindingConnectorDeclaration TypeBody`, and
/// `BindingConnectorDeclaration` is a `FeatureDeclaration` with optional `of ... = ...`
/// ends, or an optional `all` and optional ends (`KerML` 8.2.5.5.2). So line 16's
/// declaration is written as nothing at all, and its ends are end features in the body.
#[test]
fn the_binding_connectors_of_connectors_kerml_answer_each_declaration_shape() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Connectors.kerml");
    assert_eq!(
        binding_connectors(&root),
        [
            binding_row("a = b", ";"),
            binding_row("ab of a = b", ";"),
            binding_row(
                "",
                "{\n\t\t\tend feature references a;\n\t\t\tend feature references b;\n\t\t}"
            ),
            binding_row("ab1 : AS of a = b", ";"),
        ],
        "four binding connectors: ends alone, named, empty with a braced body, named and typed"
    );
}

/// `Features.kerml` binds two features to others, in text that reads like a feature
/// value:
///
/// ```text
///   line 60:  binding vin = v.vin;
///   line 64:  binding x = vin;
/// ```
///
/// A binding connector writes no `ValuePart` (`KerML` 8.2.5.5.2): its `=` stands between
/// two connector ends in the declaration's second alternative, with `of` omitted
/// (7.4.6.3). So the declaration runs from the first end to the last, and the `= v.vin`
/// is not a value.
#[test]
fn the_binding_connectors_of_features_kerml_bind_two_ends() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Features.kerml");
    assert_eq!(
        binding_connectors(&root),
        [binding_row("vin = v.vin", ";"), binding_row("x = vin", ";")],
        "two binding connectors, each `binding <end> = <end>;`"
    );
}

/// What a comment's accessors answer, as text: `comment`, the identification, `about`,
/// the annotations joined by `, `, `locale`, the locale and the body.
type CommentSummary = [Option<String>; 7];

/// Every comment under `root` whose text satisfies `pick`, in preorder.
fn comments_where(root: &SyntaxNode, pick: impl Fn(&str) -> bool) -> Vec<CommentSummary> {
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::Comment::cast)
        .filter(|comment| pick(&comment.syntax().text().to_string()))
        .map(|comment| {
            let annotations: Vec<String> = comment
                .annotations()
                .map(|annotation| annotation.text().to_string())
                .collect();
            [
                token(comment.comment_keyword()),
                comment
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                token(comment.about_keyword()),
                Some(annotations.join(", ")),
                token(comment.locale_keyword()),
                token(comment.locale()),
                token(comment.body()),
            ]
        })
        .collect()
}

/// One expected [`CommentSummary`]. `header` is the identification and the annotations,
/// or `None` for a comment with no `comment` keyword.
fn comment_row(
    header: Option<(&str, &[&str])>,
    locale: Option<&str>,
    body: &str,
) -> CommentSummary {
    let about = header.is_some_and(|(_, about)| !about.is_empty());
    [
        header.map(|_| "comment".to_owned()),
        header.map(|(name, _)| name.to_owned()),
        about.then(|| "about".to_owned()),
        Some(
            header
                .map(|(_, about)| about.join(", "))
                .unwrap_or_default(),
        ),
        locale.map(|_| "locale".to_owned()),
        locale.map(str::to_owned),
        Some(body.to_owned()),
    ]
}

/// `Comments.kerml` writes every form of a comment's header:
///
/// ```text
///   line 25:  locale "en_US" /* ... */
///   line 31:  /* comment inside a package */
///   line 32:  comment cmt /* Named Comment */
///   line 33:  comment cmt_cmt about cmt /* Other Comment about Comment */
///   line 37:  comment /* Comment in Class C */
///   line 38:  comment about Comments /* Comment about Package */
///   line 44:  comment about a locale "en_US" /* Comment about documenation with ID 'a' */
/// ```
///
/// `Comment = ( 'comment' Identification ( 'about' Annotation ( ',' Annotation )* )? )? (
/// 'locale' STRING_VALUE )? REGULAR_COMMENT` (`SysML` 8.2.2.4.2, `KerML` 8.2.3.3.2). A
/// header with no name still has its `Identification`, empty; `locale` follows the whole
/// header; and a bare `/* ... */` in a body is a comment with only its body.
#[test]
fn the_comments_of_comments_kerml_answer_each_header_form() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Comments.kerml");
    let picked = comments_where(&root, |text| {
        text.starts_with("comment")
            || text.starts_with("locale")
            || text == "/* comment inside a package */"
    });
    assert_eq!(
        picked,
        [
            comment_row(
                None,
                Some("\"en_US\""),
                "/*\n * AAAA\n * BBBB\n *    CCC DDD    \n */"
            ),
            comment_row(None, None, "/* comment inside a package */"),
            comment_row(Some(("cmt", &[])), None, "/* Named Comment */"),
            comment_row(
                Some(("cmt_cmt", &["cmt"])),
                None,
                "/* Other Comment about Comment */"
            ),
            comment_row(Some(("", &[])), None, "/* Comment in Class C */"),
            comment_row(
                Some(("", &["Comments"])),
                None,
                "/* Comment about Package */"
            ),
            comment_row(
                Some(("", &["a"])),
                Some("\"en_US\""),
                "/* Comment about documenation with ID 'a' */"
            ),
        ],
        "seven comments, each answering the parts its text writes"
    );
}

/// A comment about two elements, written by hand because no tree in the repository writes
/// `about` with more than one annotation (pinned by `tests/corpus_counts.rs`):
///
/// ```text
///   comment c about A, B::C locale "fr" /* x */
/// ```
///
/// `'about' Annotation ( ',' Annotation )*` (`SysML` 8.2.2.4.2), each `Annotation` a
/// `QualifiedName` (8.2.2.4.1): two annotations, in the order written.
#[test]
fn a_comment_about_two_elements_answers_both_in_order() {
    let root = trees::tree(
        "package P { comment c about A, B::C locale \"fr\" /* x */ }",
        sv2_syntax::Language::SysMl,
    );
    assert_eq!(
        comments_where(&root, |_| true),
        [comment_row(
            Some(("c", &["A", "B::C"])),
            Some("\"fr\""),
            "/* x */"
        )],
        "both annotations, `A` first"
    );
}

/// Every documentation comment under `root`, in preorder: `doc`, the identification,
/// `locale`, the locale and the body, as text.
fn documentation_comments(root: &SyntaxNode) -> Vec<[Option<String>; 5]> {
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::Documentation::cast)
        .map(|documentation| {
            [
                token(documentation.doc_keyword()),
                documentation
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                token(documentation.locale_keyword()),
                token(documentation.locale()),
                token(documentation.body()),
            ]
        })
        .collect()
}

/// One expected row of [`documentation_comments`].
fn documentation_row(name: &str, locale: Option<&str>, body: &str) -> [Option<String>; 5] {
    [
        Some("doc".to_owned()),
        Some(name.to_owned()),
        locale.map(|_| "locale".to_owned()),
        locale.map(str::to_owned),
        Some(body.to_owned()),
    ]
}

/// `Comments.kerml` writes two documentation comments, one with a locale and one with a
/// short name:
///
/// ```text
///   line 36:  doc locale "en_US"/* Documentation on Class C */
///   line 43:  doc <a> /* Documentation comment on A*/
/// ```
///
/// `Documentation = 'doc' Identification ( 'locale' STRING_VALUE )? REGULAR_COMMENT`
/// (`SysML` 8.2.2.4.2, `KerML` 8.2.3.3.2), and `Identification = ( '<' NAME '>' )? NAME?`
/// (8.2.2.2): the first names nothing, so its identification is empty, and the second's is
/// the short name `<a>`. No space is needed between the locale and the body.
#[test]
fn the_documentation_of_comments_kerml_answers_locale_and_short_name() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/Comments.kerml");
    assert_eq!(
        documentation_comments(&root),
        [
            documentation_row("", Some("\"en_US\""), "/* Documentation on Class C */"),
            documentation_row("<a>", None, "/* Documentation comment on A*/"),
        ],
        "two documentation comments"
    );
}

/// `CommentTest.sysml` writes the same two forms in `SysML`, where the tree is the same:
///
/// ```text
///   line 32:  doc locale "en_US" /* Documentation about Package */
///   line 38:  doc /* Documentation in Part Def */
/// ```
#[test]
fn the_documentation_of_comment_test_sysml_has_the_kerml_shape() {
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/CommentTest.sysml");
    assert_eq!(
        documentation_comments(&root),
        [
            documentation_row("", Some("\"en_US\""), "/* Documentation about Package */"),
            documentation_row("", None, "/* Documentation in Part Def */"),
        ],
        "two documentation comments, one with a locale"
    );
}

/// Every textual representation under `root`, in preorder: `rep`, the identification,
/// `language`, the language name and the body, as text.
fn textual_representations(root: &SyntaxNode) -> Vec<[Option<String>; 5]> {
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::TextualRepresentation::cast)
        .map(|representation| {
            [
                token(representation.rep_keyword()),
                representation
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                token(representation.language_keyword()),
                token(representation.language()),
                token(representation.body()),
            ]
        })
        .collect()
}

/// One expected row of [`textual_representations`]: `name` is `None` when no `rep`
/// header is written.
fn representation_row(name: Option<&str>, language: &str, body: &str) -> [Option<String>; 5] {
    [
        name.map(|_| "rep".to_owned()),
        name.map(str::to_owned),
        Some("language".to_owned()),
        Some(language.to_owned()),
        Some(body.to_owned()),
    ]
}

/// The body both corpus files write for `setX`, with its tab-and-space continuation.
const SET_X_BODY: &str = "/* c.x = newX;\n\t         * WriteLine(\"Set new x\");\n\t         */";

/// `TextualRepresentation.kerml` writes one representation with a `rep` header and one
/// without:
///
/// ```text
///   line 7:   rep inOCL language "ocl"   /* self.x > 0.0 */   (next line)
///   line 13:  language "alf"             /* c.x = newX; ... */ (lines 14-16)
/// ```
///
/// `TextualRepresentation = ( 'rep' Identification )? 'language' STRING_VALUE
/// REGULAR_COMMENT` (`KerML` 8.2.3.3.3): the first names `inOCL`, the second has neither
/// `rep` nor an identification, and the body may span lines.
#[test]
fn the_representations_of_textual_representation_kerml_answer_with_and_without_rep() {
    let root = tree_of("vendor/corpus/kerml/src/examples/Simple Tests/TextualRepresentation.kerml");
    assert_eq!(
        textual_representations(&root),
        [
            representation_row(Some("inOCL"), "\"ocl\"", "/* self.x > 0.0 */"),
            representation_row(None, "\"alf\"", SET_X_BODY),
        ],
        "two textual representations"
    );
}

/// `TextualRepresentationTest.sysml` writes the same two in `SysML` (8.2.2.4.3), the first
/// in an assert constraint, the second in an action definition, and the tree is the same:
///
/// ```text
///   line 7:   rep inOCL language "ocl"   /* self.x > 0.0 */   (next line)
///   line 16:  language "alf"             /* c.x = newX; ... */ (lines 17-19)
/// ```
#[test]
fn the_representations_of_textual_representation_test_sysml_have_the_kerml_shape() {
    let root =
        tree_of("vendor/corpus/sysml/src/examples/Simple Tests/TextualRepresentationTest.sysml");
    assert_eq!(
        textual_representations(&root),
        [
            representation_row(Some("inOCL"), "\"ocl\"", "/* self.x > 0.0 */"),
            representation_row(None, "\"alf\"", SET_X_BODY),
        ],
        "two textual representations"
    );
}

/// Every basic definition prefix under `root`, in preorder: its `abstract` and its
/// `variation`, as text.
fn basic_definition_prefixes(root: &SyntaxNode) -> Vec<[Option<String>; 2]> {
    let token = |token: Option<SyntaxToken>| token.map(|t| t.text().to_owned());
    root.descendants()
        .filter_map(sv2_ast::BasicDefinitionPrefix::cast)
        .map(|prefix| {
            [
                token(prefix.abstract_keyword()),
                token(prefix.variation_keyword()),
            ]
        })
        .collect()
}

/// `VariabilityTest.sysml` writes `variation` seven times, twice on a definition:
///
/// ```text
///   line 8:   variation part def V :> P {
///   line 23:  variation action def A {
/// ```
///
/// and five times on a usage (`variation part v`, `variation use case uc1`, `variation
/// analysis a1`, `variation verification v1`, `variation requirement r`). Only the first
/// two are `BasicDefinitionPrefix = isAbstract ?= 'abstract' | isVariation ?=
/// 'variation'` (`SysML` 8.2.2.6.1); a usage's `variation` is `BasicUsagePrefix`'s
/// (8.2.2.6.2), a different production. So exactly two prefixes, each `variation`.
#[test]
fn the_basic_definition_prefixes_of_variability_test_sysml_are_the_two_definitions() {
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/VariabilityTest.sysml");
    assert_eq!(
        basic_definition_prefixes(&root),
        [
            [None, Some("variation".to_owned())],
            [None, Some("variation".to_owned())],
        ],
        "two `variation` definitions; the usages' `variation` is not this production"
    );
}

/// `ConnectionTest.sysml` writes the other alternative, twice:
///
/// ```text
///   line 31:  abstract connection def C {
///   line 57:  abstract flow def F;
/// ```
#[test]
fn the_basic_definition_prefixes_of_connection_test_sysml_are_abstract() {
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/ConnectionTest.sysml");
    assert_eq!(
        basic_definition_prefixes(&root),
        [
            [Some("abstract".to_owned()), None],
            [Some("abstract".to_owned()), None],
        ],
        "two `abstract` definitions"
    );
}

/// Every empty multiplicity membership under `root`, in preorder: the kind of node that
/// holds it, and the declaration of the definition it belongs to, as text. The owner is
/// read from the ancestors, never the range: the membership is zero width.
fn empty_multiplicity_members(root: &SyntaxNode) -> Vec<(Option<SyntaxKind>, Option<String>)> {
    root.descendants()
        .filter_map(sv2_ast::EmptyMultiplicityMember::cast)
        .map(|member| {
            let holder = member.syntax().parent();
            // A prefix's definition is the prefix's parent; an individual definition holds
            // the membership itself.
            let definition = holder.as_ref().and_then(|holder| {
                if holder.kind() == SyntaxKind::OccurrenceDefinitionPrefix {
                    holder.parent()
                } else {
                    Some(holder.clone())
                }
            });
            let declaration = definition
                .and_then(|definition| definition.children().find_map(sv2_ast::Definition::cast))
                .and_then(|definition| definition.declaration())
                .map(|declaration| declaration.syntax().text().to_string());
            (holder.map(|holder| holder.kind()), declaration)
        })
        .collect()
}

/// Whether each membership holds its one `EmptyMultiplicity`, and that it writes nothing.
fn every_member_holds_an_empty_multiplicity(root: &SyntaxNode) -> bool {
    root.descendants()
        .filter_map(sv2_ast::EmptyMultiplicityMember::cast)
        .all(|member| {
            member
                .empty_multiplicity()
                .is_some_and(|multiplicity| multiplicity.text_range().is_empty())
        })
}

/// `Individuals and Roles-1.sysml` writes `individual` three times:
///
/// ```text
///   line  6:  individual part def Vehicle_1 :> Vehicle {
///   line 11:  individual part def Wheel_1 :> Wheel;
///   line 13:  individual part vehicle_1 : Vehicle_1 {
/// ```
///
/// `OccurrenceDefinitionPrefix = BasicDefinitionPrefix? ( isIndividual ?= 'individual'
/// ownedRelationship += EmptyMultiplicityMember )? DefinitionExtensionKeyword*` (`SysML`
/// 8.2.2.9.1): each definition's prefix owns one membership. The usage's `individual` is
/// `OccurrenceUsagePrefix`'s (8.2.2.9.2), which owns no multiplicity, so there are two.
#[test]
fn the_empty_multiplicities_of_individuals_and_roles_are_the_two_part_definitions() {
    let root =
        tree_of("vendor/corpus/sysml/src/training/28. Individuals/Individuals and Roles-1.sysml");
    assert_eq!(
        empty_multiplicity_members(&root),
        [
            (
                Some(SyntaxKind::OccurrenceDefinitionPrefix),
                Some("Vehicle_1 :> Vehicle".to_owned())
            ),
            (
                Some(SyntaxKind::OccurrenceDefinitionPrefix),
                Some("Wheel_1 :> Wheel".to_owned())
            ),
        ],
        "one membership per individual part definition, none for the usage"
    );
    assert!(
        every_member_holds_an_empty_multiplicity(&root),
        "each membership holds its one empty multiplicity (`EmptyMultiplicity = {{ }}`)"
    );
}

/// `Verification Case Usage Example.sysml` writes the other holder, three bare
/// `individual def`s, and three `individual` usages:
///
/// ```text
///   line 30:  individual def TestSystem :> MassVerificationSystem;
///   line 32:  individual def TestVehicle1 :> Vehicle;
///   line 33:  individual def TestVehicle2 :> Vehicle;
/// ```
///
/// `IndividualDefinition = BasicDefinitionPrefix? isIndividual ?= 'individual'
/// DefinitionExtensionKeyword* 'def' Definition ownedRelationship +=
/// EmptyMultiplicityMember` (8.2.2.9.1): the definition holds the membership itself. The
/// usages (lines 35, 38, 46) own none (8.2.2.9.2).
#[test]
fn the_empty_multiplicities_of_the_verification_case_example_are_its_individual_defs() {
    let root = tree_of(
        "vendor/corpus/sysml/src/training/34. Verification/Verification Case Usage Example.sysml",
    );
    let individual = Some(SyntaxKind::IndividualDefinition);
    assert_eq!(
        empty_multiplicity_members(&root),
        [
            (
                individual,
                Some("TestSystem :> MassVerificationSystem".to_owned())
            ),
            (individual, Some("TestVehicle1 :> Vehicle".to_owned())),
            (individual, Some("TestVehicle2 :> Vehicle".to_owned())),
        ],
        "one membership per individual definition, none for the usages"
    );
    assert!(
        every_member_holds_an_empty_multiplicity(&root),
        "each membership holds its one empty multiplicity (`EmptyMultiplicity = {{ }}`)"
    );
}

/// `Generalization Example.sysml` declares six part definitions, three of them with a
/// specialization, in both spellings and once across two lines:
///
/// ```text
///   line  3:  abstract part def Vehicle;
///   line  5:  part def HumanDrivenVehicle specializes Vehicle {
///   line  9:  part def PoweredVehicle :> Vehicle {
///   line 13:  part def HumanDrivenPoweredVehicle :>
///   line 14:          HumanDrivenVehicle, PoweredVehicle;
///   line 16:  part def Engine;
///   line 17:  part def Person;
/// ```
///
/// `DefinitionDeclaration = Identification SubclassificationPart?` (`SysML` 8.2.2.6.1),
/// `SubclassificationPart = SPECIALIZES OwnedSubclassification ( ',' OwnedSubclassification
/// )*` (8.2.2.6.5) and `SPECIALIZES = ':>' | 'specializes'` (`KerML` 8.2.2.7). The part
/// runs from its SPECIALIZES to its last name, the line break included.
#[test]
fn the_declarations_of_generalization_example_answer_name_and_specialization() {
    let root =
        tree_of("vendor/corpus/sysml/src/training/03. Generalization/Generalization Example.sysml");
    let read: Vec<(Option<String>, Option<String>)> = root
        .descendants()
        .filter_map(sv2_ast::DefinitionDeclaration::cast)
        .map(|declaration| {
            (
                declaration
                    .identification()
                    .map(|identification| identification.syntax().text().to_string()),
                declaration
                    .subclassification_part()
                    .map(|part| part.text().to_string()),
            )
        })
        .collect();
    let row = |name: &str, part: Option<&str>| (Some(name.to_owned()), part.map(str::to_owned));
    assert_eq!(
        read,
        [
            row("Vehicle", None),
            row("HumanDrivenVehicle", Some("specializes Vehicle")),
            row("PoweredVehicle", Some(":> Vehicle")),
            row(
                "HumanDrivenPoweredVehicle",
                Some(":> \n\t\tHumanDrivenVehicle, PoweredVehicle")
            ),
            row("Engine", None),
            row("Person", None),
        ],
        "six declarations, three specializing"
    );
}

/// `8-Requirements.sysml` declares two requirement definitions, one in each alternative
/// of the body:
///
/// ```text
///   line 68:  requirement def <'1'> MassLimitationRequirement {
///               /* The optional requirement ID ... */            a comment
///               // The requirement text is given ...             trivia, not an item
///               doc /* The actual mass shall be ... */           a documentation
///               attribute massActual: MassValue;
///               attribute massReqd: MassValue;
///               require constraint { ... }                       a requirement constraint
///             }
///   line 88:  requirement def <'2'> ReliabilityRequirement;
/// ```
///
/// `RequirementBody : Type = ';' | '{' RequirementBodyItem* '}'` (`SysML` 8.2.2.21.1).
/// A `/* */` comment is a `Comment` element (`Comment = ( 'comment' Identification ... )?
/// REGULAR_COMMENT`, 8.2.2.4.1) and so an item, and `require` opens a
/// `RequirementConstraintMember`, which `RequirementBodyItem` names; the `//` line is a
/// note, trivia (`KerML` 8.2.2.3), and no item at all. So the braced body holds five
/// items between its braces, and the other holds its `;` alone.
#[test]
fn the_requirement_definitions_of_8_requirements_write_both_body_alternatives() {
    let root = tree_of("vendor/corpus/sysml/src/validation/08-Requirements/8-Requirements.sysml");
    let bodies: Vec<sv2_ast::RequirementBody> = root
        .descendants()
        .filter_map(sv2_ast::RequirementDefinition::cast)
        .filter_map(|definition| definition.body())
        .collect();
    let kinds = |body: &sv2_ast::RequirementBody| {
        [
            body.semicolon_token().map(|token| token.kind()),
            body.l_brace_token().map(|token| token.kind()),
            body.r_brace_token().map(|token| token.kind()),
        ]
    };
    assert_eq!(
        bodies.iter().map(kinds).collect::<Vec<_>>(),
        [
            [None, Some(SyntaxKind::LBrace), Some(SyntaxKind::RBrace)],
            [Some(SyntaxKind::Semicolon), None, None],
        ],
        "two requirement definitions, braced then `;`"
    );
    let starts = [
        "/*\n\t\t\t * The optional requirement ID",
        "doc /* The actual mass shall be",
        "attribute massActual: MassValue;",
        "attribute massReqd: MassValue;",
        "require constraint {",
    ];
    let items: Vec<String> = bodies
        .first()
        .map(|body| body.items().map(|item| item.text().to_string()).collect())
        .unwrap_or_default();
    assert_eq!(items.len(), starts.len(), "five items: {items:#?}");
    for (item, start) in items.iter().zip(starts) {
        assert!(
            item.starts_with(start),
            "an item of the braced body begins `{start}`, not {item:?}"
        );
    }
    assert_eq!(
        bodies.get(1).map(|body| body.items().count()),
        Some(0),
        "the `;` body holds no item"
    );
}

/// Each view definition's body, in order: its `;`, `{` and `}` kinds, then each item's
/// text without trailing whitespace.
fn view_definition_bodies(root: &SyntaxNode) -> Vec<([Option<SyntaxKind>; 3], Vec<String>)> {
    root.descendants()
        .filter_map(sv2_ast::ViewDefinition::cast)
        .filter_map(|definition| definition.body())
        .map(|body| {
            (
                [
                    body.semicolon_token().map(|token| token.kind()),
                    body.l_brace_token().map(|token| token.kind()),
                    body.r_brace_token().map(|token| token.kind()),
                ],
                body.items()
                    .map(|item| item.text().to_string().trim_end().to_owned())
                    .collect(),
            )
        })
        .collect()
}

/// `11b-Safety and Security Feature Views.sysml` declares two view definitions, both
/// braced, and between them they write three of `ViewDefinitionBodyItem`'s alternatives:
///
/// ```text
///   line 35:  view def SafetyFeatureView {
///               /* Parts that contribute to safety. */              a comment
///               filter @Safety;                                     an element filter
///               render asTreeDiagram;                               a view rendering
///             }
///   line 41:  view def SafetyOrSecurityFeatureView {
///               /* Parts that contribute to safety OR security. */  a comment
///               filter @Safety | @Security;                         an element filter
///             }
/// ```
///
/// `ViewDefinitionBody : ViewDefinition = ';' | '{' ViewDefinitionBodyItem* '}'` and
/// `ViewDefinitionBodyItem = DefinitionBodyItem | ElementFilterMember |
/// ViewRenderingMember` (`SysML` 8.2.2.26.1). A `/* */` comment is a `Comment` element
/// (8.2.2.4.1), so an item; `filter` opens an `ElementFilterMember` and `render` a
/// `ViewRenderingMember`, each a membership of its own.
#[test]
fn the_view_definitions_of_11b_hold_comments_filters_and_a_rendering() {
    let root = tree_of(
        "vendor/corpus/sysml/src/validation/11-View and Viewpoint/\
         11b-Safety and Security Feature Views.sysml",
    );
    let read = view_definition_bodies(&root);
    let braced = [None, Some(SyntaxKind::LBrace), Some(SyntaxKind::RBrace)];
    let items = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect();
    assert_eq!(
        read,
        [
            (
                braced,
                items(&[
                    "/* Parts that contribute to safety. */",
                    "filter @Safety;",
                    "render asTreeDiagram;",
                ])
            ),
            (
                braced,
                items(&[
                    "/* Parts that contribute to safety OR security. */",
                    "filter @Safety | @Security;",
                ])
            ),
        ],
        "two braced view definition bodies, three items then two"
    );
    let membership_kinds: Vec<SyntaxKind> = root
        .descendants()
        .filter_map(sv2_ast::ViewDefinitionBody::cast)
        .flat_map(|body| {
            body.items()
                .skip(1)
                .map(|item| item.kind())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        membership_kinds,
        [
            SyntaxKind::ElementFilterMember,
            SyntaxKind::ViewRenderingMember,
            SyntaxKind::ElementFilterMember,
        ],
        "after each comment, the filter and rendering memberships 8.2.2.26.1 names"
    );
}

/// `ConnectionTest.sysml` writes three successions as usages, one in each form the
/// production admits:
///
/// ```text
///   line 26:  first a then b;                       no `succession`, no declaration
///   line 27:  succession s first a then b;          a declaration naming `s`
///   line 28:  succession s1 : AB first a then b;    a declaration naming and typing `s1`
/// ```
///
/// `SuccessionAsUsage = UsagePrefix ( 'succession' UsageDeclaration )? 'first'
/// ConnectorEndMember 'then' ConnectorEndMember UsageBody` (`SysML` 8.2.2.13.3): the
/// `succession` keyword and the declaration come together or not at all, and "if the
/// declaration part is empty, then the keyword succession may be omitted" (7.13.5).
#[test]
fn the_successions_of_connection_test_write_each_form_of_the_declaration() {
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/ConnectionTest.sysml");
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<[Option<String>; 7]> = root
        .descendants()
        .filter_map(sv2_ast::SuccessionAsUsage::cast)
        .map(|succession| {
            [
                token(succession.succession_keyword()),
                text(succession.declaration()),
                token(succession.first_keyword()),
                text(succession.source_end()),
                token(succession.then_keyword()),
                text(succession.target_end()),
                text(succession.body()),
            ]
        })
        .collect();
    let row = |keyword: Option<&str>, declaration: Option<&str>| {
        [
            keyword.map(str::to_owned),
            declaration.map(str::to_owned),
            Some("first".to_owned()),
            Some("a".to_owned()),
            Some("then".to_owned()),
            Some("b".to_owned()),
            Some(";".to_owned()),
        ]
    };
    assert_eq!(
        read,
        [
            row(None, None),
            row(Some("succession"), Some("s")),
            row(Some("succession"), Some("s1 : AB")),
        ],
        "three successions, `a` then `b`, declared in each of the three forms"
    );
}

/// A succession whose prefix carries a declaration of its own: `end c succession s first a
/// then b;`.
///
/// `UsagePrefix = UnextendedUsagePrefix UsageExtensionKeyword*`, `EndUsagePrefix = 'end'
/// OwnedCrossFeatureMember?` and `OwnedCrossFeature = BasicUsagePrefix UsageDeclaration`
/// (`SysML` 8.2.2.6.2): an end prefix with a cross feature writes a `UsageDeclaration`
/// inside the prefix, before the succession's own. So the succession's declaration is
/// `s`, and `c` is the cross feature's.
///
/// Hand-written because no pinned file writes an end prefix on a succession, and without
/// it `declaration()` reading descendants rather than children survived the whole sweep,
/// answering `c`.
#[test]
fn a_succession_declaration_is_not_the_one_in_its_end_prefix() {
    let root = trees::tree(
        "connection def C {\n\tend c succession s first a then b;\n}\n",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(sv2_ast::SuccessionAsUsage::cast)
        .map(|succession| {
            [
                succession.prefix().map(|prefix| prefix.text().to_string()),
                succession
                    .declaration()
                    .map(|declaration| declaration.text().to_string()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [[Some("end c".to_owned()), Some("s".to_owned())]],
        "the prefix is `end c`, and the declaration is the succession's own `s`"
    );
}

/// `ConnectionTest.sysml` writes three bindings as usages, one in each form the
/// production admits:
///
/// ```text
///   line 22:  bind a = b;                     no `binding`, no declaration
///   line 23:  binding ab bind a = b;          a declaration naming `ab`
///   line 24:  binding ab1 : AB bind a = b;    a declaration naming and typing `ab1`
/// ```
///
/// `BindingConnectorAsUsage = UsagePrefix ( 'binding' UsageDeclaration )? 'bind'
/// ConnectorEndMember '=' ConnectorEndMember UsageBody` (`SysML` 8.2.2.13.2): the
/// `binding` keyword and the declaration come together or not at all, and "if the
/// declaration part is empty, then the keyword binding may be omitted" (7.13.3).
#[test]
fn the_bindings_of_connection_test_write_each_form_of_the_declaration() {
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/ConnectionTest.sysml");
    let text = |node: Option<SyntaxNode>| node.map(|node| node.text().to_string());
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<[Option<String>; 7]> = root
        .descendants()
        .filter_map(sv2_ast::BindingConnectorAsUsage::cast)
        .map(|binding| {
            [
                token(binding.binding_keyword()),
                text(binding.declaration()),
                token(binding.bind_keyword()),
                text(binding.source_end()),
                token(binding.eq_token()),
                text(binding.target_end()),
                text(binding.body()),
            ]
        })
        .collect();
    let row = |keyword: Option<&str>, declaration: Option<&str>| {
        [
            keyword.map(str::to_owned),
            declaration.map(str::to_owned),
            Some("bind".to_owned()),
            Some("a".to_owned()),
            Some("=".to_owned()),
            Some("b".to_owned()),
            Some(";".to_owned()),
        ]
    };
    assert_eq!(
        read,
        [
            row(None, None),
            row(Some("binding"), Some("ab")),
            row(Some("binding"), Some("ab1 : AB")),
        ],
        "three bindings, `a` = `b`, declared in each of the three forms"
    );
}

/// A binding whose prefix carries a declaration of its own: `end c binding s bind a =
/// b;`.
///
/// `UsagePrefix = UnextendedUsagePrefix UsageExtensionKeyword*`, `EndUsagePrefix = 'end'
/// OwnedCrossFeatureMember?` and `OwnedCrossFeature = BasicUsagePrefix UsageDeclaration`
/// (`SysML` 8.2.2.6.2): an end prefix with a cross feature writes a `UsageDeclaration`
/// inside the prefix, before the binding's own. So the binding's declaration is `s`, and
/// `c` is the cross feature's.
///
/// Hand-written because no pinned file writes a prefix on a binding usage at all, so
/// without it `declaration()` reading descendants rather than children would survive the
/// whole sweep, answering `c`.
#[test]
fn a_binding_declaration_is_not_the_one_in_its_end_prefix() {
    let root = trees::tree(
        "connection def C {\n\tend c binding s bind a = b;\n}\n",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(sv2_ast::BindingConnectorAsUsage::cast)
        .map(|binding| {
            [
                binding.prefix().map(|prefix| prefix.text().to_string()),
                binding
                    .declaration()
                    .map(|declaration| declaration.text().to_string()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [[Some("end c".to_owned()), Some("s".to_owned())]],
        "the prefix is `end c`, and the declaration is the binding's own `s`"
    );
}

/// A binding with no declaration whose body holds a declared binding: `bind a = b {
/// binding x bind c = d; }`.
///
/// `UsageBody = DefinitionBody` and a `DefinitionBody` holds usage members (`SysML`
/// 8.2.2.6.1, 8.2.2.6.2), so a binding's body may hold a binding of its own; the outer
/// one writes no `binding`, so its keyword and declaration are absent, and the inner
/// one's are `binding` and `x`.
///
/// Hand-written because no pinned file nests a binding in a binding's body, and without
/// it the view's own-token helper reading descendant tokens rather than children survived
/// the whole sweep, answering the inner `binding` for the outer.
#[test]
fn a_binding_keyword_is_not_the_one_in_its_body() {
    let root = trees::tree(
        "part def P {\n\tbind a = b {\n\t\tbinding x bind c = d;\n\t}\n}\n",
        sv2_syntax::Language::SysMl,
    );
    let read: Vec<[Option<String>; 2]> = root
        .descendants()
        .filter_map(sv2_ast::BindingConnectorAsUsage::cast)
        .map(|binding| {
            [
                binding
                    .binding_keyword()
                    .map(|keyword| keyword.text().to_owned()),
                binding
                    .declaration()
                    .map(|declaration| declaration.text().to_string()),
            ]
        })
        .collect();
    assert_eq!(
        read,
        [
            [None, None],
            [Some("binding".to_owned()), Some("x".to_owned())]
        ],
        "the outer binding writes no `binding`; the inner one writes `binding x`"
    );
}

/// `Action Definition Example.sysml` writes three action definitions, each with a braced
/// `ActionBody` (`SysML` 8.2.2.17.1, `ActionBody = ';' | '{' ActionBodyItem* '}'`):
///
/// ```text
///   line 6:   action def Focus { in scene : Scene; out image : Image; }
///   line 7:   action def Shoot { in image: Image; out picture : Picture; }
///   line 9:   action def TakePicture { in scene : Scene; out picture : Picture;
///                 bind focus.scene = scene;
///                 action focus: Focus { ... }
///                 flow from focus.image to shoot.image;
///                 action shoot: Shoot { ... }
///                 bind shoot.picture = picture; }
/// ```
///
/// Which membership each item is follows from the clauses. A directed parameter is a
/// `DefaultReferenceUsage` and a binding a `BindingConnectorAsUsage`, both
/// `NonOccurrenceUsageElement`s, so `NonOccurrenceUsageMember`s (8.2.2.6.3). An action
/// usage is a `BehaviorUsageElement`, reached through `ActionBodyItem`'s
/// `ActionBehaviorMember = BehaviorUsageMember | ActionNodeMember` (8.2.2.17.1). A flow is
/// a `StructureUsageElement`, so a `StructureUsageMember` (8.2.2.6.3).
#[test]
fn the_action_bodies_of_the_action_definition_example_hold_their_items() {
    use sv2_syntax::SyntaxKind::{
        BehaviorUsageMember, NonOccurrenceUsageMember, StructureUsageMember,
    };
    let root = tree_of(
        "vendor/corpus/sysml/src/training/14. Action Definitions/Action Definition Example.sysml",
    );
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<([Option<String>; 3], Vec<SyntaxKind>)> = root
        .descendants()
        .filter_map(sv2_ast::ActionDefinition::cast)
        .filter_map(|definition| definition.body())
        .map(|body| {
            (
                [
                    token(body.semicolon_token()),
                    token(body.l_brace_token()),
                    token(body.r_brace_token()),
                ],
                body.items().map(|item| item.kind()).collect(),
            )
        })
        .collect();
    let braces = || [None, Some("{".to_owned()), Some("}".to_owned())];
    assert_eq!(
        read,
        [
            (
                braces(),
                vec![NonOccurrenceUsageMember, NonOccurrenceUsageMember]
            ),
            (
                braces(),
                vec![NonOccurrenceUsageMember, NonOccurrenceUsageMember]
            ),
            (
                braces(),
                vec![
                    NonOccurrenceUsageMember,
                    NonOccurrenceUsageMember,
                    NonOccurrenceUsageMember,
                    BehaviorUsageMember,
                    StructureUsageMember,
                    BehaviorUsageMember,
                    NonOccurrenceUsageMember,
                ]
            ),
        ],
        "three braced bodies: two parameters each, then TakePicture's seven items"
    );
}

/// A calculation body read: its `;`, `{` and `}`, its part's first item, and the kind of
/// its part's last item.
type CalculationBodyRead = ([Option<String>; 3], Option<String>, Option<SyntaxKind>);

/// `Calculation Definitions.sysml` writes four calculation definitions, each with a
/// braced `CalculationBody` ending in a `return`:
///
/// ```text
///   line 5:   calc def Power { in whlpwr : PowerValue; ... return : PowerValue = ...; }
///   line 12:  calc def Acceleration { in tp: PowerValue; ... return : ... ; }
///   line 16:  calc def Velocity { in dt : TimeValue; ... return : SpeedValue = ...; }
///   line 20:  calc def Position { in dt : TimeValue; ... return : LengthValue = ...; }
/// ```
///
/// `CalculationBody = ';' | '{' CalculationBodyPart '}'` and `CalculationBodyPart =
/// CalculationBodyItem* ResultExpressionMember?`, with `CalculationBodyItem =
/// ActionBodyItem | ReturnParameterMember` (`SysML` 8.2.2.19). Each body is braced, its
/// part opens on its first `in` parameter, and its last item is the `return`, a
/// `ReturnParameterMember`; none writes a result expression after it.
#[test]
fn the_calculation_bodies_of_calculation_definitions_end_in_a_return() {
    let root =
        tree_of("vendor/corpus/sysml/src/training/30. Calculations/Calculation Definitions.sysml");
    let token = |token: Option<SyntaxToken>| token.map(|token| token.text().to_owned());
    let read: Vec<CalculationBodyRead> = root
        .descendants()
        .filter_map(sv2_ast::CalculationDefinition::cast)
        .filter_map(|definition| definition.body())
        .map(|body| {
            let part = body.body_part();
            (
                [
                    token(body.semicolon_token()),
                    token(body.l_brace_token()),
                    token(body.r_brace_token()),
                ],
                part.as_ref()
                    .and_then(|part| part.children().next())
                    .map(|first| first.text().to_string()),
                part.and_then(|part| part.children().last())
                    .map(|last| last.kind()),
            )
        })
        .collect();
    let row = |first: &str| {
        (
            [None, Some("{".to_owned()), Some("}".to_owned())],
            Some(first.to_owned()),
            Some(SyntaxKind::ReturnParameterMember),
        )
    };
    assert_eq!(
        read,
        [
            row("in whlpwr : PowerValue;"),
            row("in tp: PowerValue;"),
            row("in dt : TimeValue;"),
            row("in dt : TimeValue;"),
        ],
        "four braced bodies, each opening on an `in` parameter and ending in a `return`"
    );
}

/// `AnalysisTest.sysml` writes two analysis definitions with braced case bodies, one
/// ending in a result expression and one ending in an item:
///
/// ```text
///   line 13:  analysis def AnalysisCase { subject v : V;  objective obj : ... { ... }
///                                         v.m }
///   line 23:  analysis def AnalysisPlan { subject v : V;  objective { ... }
///                                         analysis analysisCase : AnalysisCase { ... } }
/// ```
///
/// `CaseBody = ';' | '{' CaseBodyItem* ResultExpressionMember? '}'` and `CaseBodyItem =
/// ActionBodyItem | SubjectMember | ActorMember | ObjectiveMember` (`SysML` 8.2.2.22).
/// The subject and objective are their own members; an analysis case usage is a
/// `BehaviorUsageElement` (8.2.2.6.3), reached through `ActionBodyItem`'s
/// `ActionBehaviorMember = BehaviorUsageMember | ActionNodeMember` (8.2.2.17.1). `v.m`
/// is the first body's result expression and not one of its items; the second body has
/// none, and its nested usage's `return mass;` is that usage's, not the definition's.
#[test]
fn the_case_bodies_of_analysis_test_tell_items_from_the_result_expression() {
    use sv2_syntax::SyntaxKind::{BehaviorUsageMember, ObjectiveMember, SubjectMember};
    let root = tree_of("vendor/corpus/sysml/src/examples/Simple Tests/AnalysisTest.sysml");
    let read: Vec<(Vec<SyntaxKind>, Option<String>, bool)> = root
        .descendants()
        .filter_map(sv2_ast::AnalysisCaseDefinition::cast)
        .filter_map(|definition| definition.body())
        .map(|body| {
            (
                body.items().map(|item| item.kind()).collect(),
                body.result_expression_member()
                    .map(|result| result.text().to_string()),
                body.l_brace_token().is_some() && body.r_brace_token().is_some(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                vec![SubjectMember, ObjectiveMember],
                Some("v.m".to_owned()),
                true
            ),
            (
                vec![SubjectMember, ObjectiveMember, BehaviorUsageMember],
                None,
                true
            ),
        ],
        "a subject and an objective, then `v.m` as the result; then a subject, an objective \
         and a nested analysis, with no result"
    );
}
