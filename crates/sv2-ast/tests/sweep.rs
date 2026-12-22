// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! Every accessor, over every tree this repository holds (ADR-0025).
//!
//! The rejection corpus is malformed by construction, so the hardest inputs for this
//! layer arrive free and grow as the corpora grow.

mod simple_definitions;
mod trees;

use sv2_ast::{
    ActionBody, AliasMember, AstNode, BasicDefinitionPrefix, BinaryOperatorExpression,
    BindingConnector, BindingConnectorAsUsage, CalculationBody, CaseBody, ClassificationExpression,
    Comment, ConditionalBinaryOperatorExpression, ConditionalExpression, ConjugatedPortDefinition,
    ConjugatedPortDefinitionMember, Connector, Definition, DefinitionDeclaration, DefinitionPrefix,
    Dependency, Documentation, ElementFilterMember, EmptyMultiplicityMember, EnumerationDefinition,
    ExtendedDefinition, ExtentExpression, Feature, FilterPackage, Identification, Import,
    ImportDeclaration, LibraryPackage, MemberPrefix, MembershipImport,
    MetaclassificationExpression, MetadataDefinition, NamespaceFeatureMember, NamespaceImport,
    NonFeatureMember, OccurrenceDefinitionPrefix, OwnedAnnotation, Package, PackageBody,
    PackageDeclaration, PackageMember, QualifiedName, RelationshipBody, RequirementBody,
    RootNamespace, Step, Succession, SuccessionAsUsage, TextualRepresentation,
    UnaryOperatorExpression, UseCaseDefinition, ViewDefinitionBody, VisibilityIndicator,
};
use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

/// The direct children of `node` that are of `kind`.
fn children_of_kind(node: &SyntaxNode, kind: SyntaxKind) -> Vec<SyntaxNode> {
    node.children()
        .filter(|child| child.kind() == kind)
        .collect()
}

/// What every accessor must satisfy at every node, whatever the tree.
fn assert_node_invariants(node: &SyntaxNode) {
    for child in node.children() {
        assert!(
            node.text_range().contains_range(child.text_range()),
            "child {:?} at {:?} is outside its parent {:?} at {:?}",
            child.kind(),
            child.text_range(),
            node.kind(),
            node.text_range()
        );
    }
}

/// What `RootNamespace` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::RootNamespace`, and
///     returns `None` otherwise, and the node survives the round trip;
/// (b) the differential assertion: `members()` yields the node's direct children,
///     **exactly** — same members, same order, no more and no fewer. Equality, not
///     containment: a subset check passes an accessor that yields nothing, one that
///     reverses the order, and one that silently filters a kind out, which are the
///     defects most likely to be introduced by a later edit.
/// (c) calling the accessor twice returns the same answer.
fn assert_root_namespace_accessor(node: &SyntaxNode) {
    let is_root_namespace = node.kind() == SyntaxKind::RootNamespace;
    let cast = RootNamespace::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_root_namespace,
        "RootNamespace::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(root_namespace) = cast else {
        return;
    };

    // (a) round trip: the accessor hands back the very node it was cast from. This is the
    // one contract `AstNode` itself states, and nothing else asserts it.
    assert_eq!(
        root_namespace.syntax(),
        node,
        "RootNamespace::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) differential: re-derive the children by walking the tree directly, then demand
    // that `members()` equal them. Equality is the honest assertion here because
    // `members()` claims every direct child -- recovery `Error` nodes included (ADR-0002).
    // An accessor that filters a kind out must change this line and say why.
    let children_by_range: Vec<(SyntaxKind, sv2_syntax::TextRange)> = node
        .children()
        .map(|child| (child.kind(), child.text_range()))
        .collect();
    let first: Vec<(SyntaxKind, sv2_syntax::TextRange)> = root_namespace
        .members()
        .map(|member| (member.kind(), member.text_range()))
        .collect();
    assert_eq!(
        first,
        children_by_range,
        "members() is not exactly this node's direct children, in order, at {:?}",
        node.text_range()
    );

    // (c) idempotent: the same node answers the same way the second time.
    let second: Vec<(SyntaxKind, sv2_syntax::TextRange)> = root_namespace
        .members()
        .map(|member| (member.kind(), member.text_range()))
        .collect();
    assert_eq!(
        first, second,
        "members() disagreed with itself between two calls on the same node"
    );
}

/// What `Import` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::Import`, and the node
///     survives the round trip through `syntax()`;
/// (b) the production states `VisibilityIndicator`, `ImportDeclaration` and
///     `RelationshipBody` **once each** (`SysML` 8.2.2.5.1, `KerML` 8.2.3.4.2), so no
///     import anywhere in the repository may carry two of any of them. This is the claim
///     `Import::child` relies on when it takes the first match and calls it the only one;
///     asserted here over all 610 trees rather than re-checked on every call;
/// (c) the differential: each accessor equals the child re-derived by walking the tree
///     directly. Equality, not containment — and against the re-derivation rather than
///     against a remembered answer, so an accessor that started returning a grandchild,
///     or a child of the wrong kind, fails;
/// (d) `is_import_all` equals whether a direct token child is `KwAll` — a token, so it is
///     invisible to every node-level assertion above. What the corpus cannot settle is
///     whether a DESCENDANT `all` is wrongly claimed, because no pinned file writes one
///     below an import without writing one above it; that case is hand written, in
///     `tests/positive.rs`;
/// (e) calling each accessor twice returns the same answer.
/// The three node children an import may carry, each at most once.
///
/// The length check is the grammar's claim; the equality is the differential. They are
/// asserted together because the accessor's correctness depends on the claim: taking the
/// first of two would be a silent choice. `visibility()` is typed, so it compares through
/// its node; the other two are still raw, their kinds having no view yet.
fn assert_import_children(node: &SyntaxNode, import: &Import) {
    for (kind, accessor) in [
        (
            SyntaxKind::VisibilityIndicator,
            import.visibility().map(|v| v.syntax().clone()),
        ),
        (
            SyntaxKind::ImportDeclaration,
            import.declaration().map(|d| d.syntax().clone()),
        ),
        (
            SyntaxKind::RelationshipBody,
            import.body().map(|b| b.syntax().clone()),
        ),
    ] {
        let direct = children_of_kind(node, kind);
        assert!(
            direct.len() <= 1,
            "an import carries at most one {:?}, but this one has {} at {:?}",
            kind,
            direct.len(),
            node.text_range()
        );
        assert_eq!(
            accessor,
            direct.first().cloned(),
            "the {:?} accessor is not this node's {:?} child at {:?}",
            kind,
            kind,
            node.text_range()
        );
    }
}

fn assert_import_accessor(node: &SyntaxNode) {
    let is_import = node.kind() == SyntaxKind::Import;
    let cast = Import::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_import,
        "Import::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(import) = cast else {
        return;
    };

    // (a) round trip: the accessor hands back the very node it was cast from.
    assert_eq!(
        import.syntax(),
        node,
        "Import::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) and (c): the three node children, one of each at most.
    assert_import_children(node, &import);

    // (d) the token the node-level assertions cannot see.
    let all_written = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .any(|token| token.kind() == SyntaxKind::KwAll);
    assert_eq!(
        import.is_import_all(),
        all_written,
        "is_import_all disagreed with the presence of a KwAll token child at {:?}",
        node.text_range()
    );

    // (e) idempotent: the same node answers the same way the second time.
    let answers = || {
        (
            import.visibility().map(|v| v.syntax().clone()),
            import.declaration().map(|d| d.syntax().clone()),
            import.body().map(|b| b.syntax().clone()),
        )
    };
    assert_eq!(
        answers(),
        answers(),
        "an Import accessor disagreed with itself between two calls on the same node"
    );
}

/// `prefix()` and `element()` partition `node`'s direct children.
///
/// (b) the production is `MemberPrefix` then **one** element, so neither half may have
///     two members;
/// (c) each accessor equals its re-derived half, and then the arithmetic that ties the
///     two together: the counts must add up to every child, exactly once. Each equality
///     taken alone passes an accessor that returned the prefix for both, because
///     `element()` is defined as "not the prefix" and a defect can satisfy that vacuously;
/// (d) the prefix is a `MemberPrefix`, the element never is, and they are never the same
///     node.
fn assert_package_member_partition(node: &SyntaxNode, member: &PackageMember) {
    let prefixes = children_of_kind(node, SyntaxKind::MemberPrefix);
    let elements: Vec<SyntaxNode> = node
        .children()
        .filter(|child| child.kind() != SyntaxKind::MemberPrefix)
        .collect();
    assert!(
        prefixes.len() <= 1,
        "a package member carries at most one MemberPrefix, but this one has {} at {:?}",
        prefixes.len(),
        node.text_range()
    );
    assert!(
        elements.len() <= 1,
        "a package member owns at most one element, but this one has {} ({:?}) at {:?}",
        elements.len(),
        elements.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        node.text_range()
    );

    assert_eq!(
        member.prefix().map(|prefix| prefix.syntax().clone()),
        prefixes.first().cloned(),
        "prefix() is not this node's MemberPrefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        member.element(),
        elements.first().cloned(),
        "element() is not this node's non-prefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        usize::from(member.prefix().is_some()) + usize::from(member.element().is_some()),
        node.children().count(),
        "prefix() and element() must account for every direct child exactly once, at {:?}",
        node.text_range()
    );

    if let Some(prefix) = member.prefix() {
        assert_eq!(prefix.syntax().kind(), SyntaxKind::MemberPrefix);
        assert_ne!(
            Some(prefix.syntax()),
            member.element().as_ref(),
            "element() returned the prefix at {:?}",
            node.text_range()
        );
    }
    if let Some(element) = member.element() {
        assert_ne!(
            element.kind(),
            SyntaxKind::MemberPrefix,
            "element() returned a MemberPrefix at {:?}",
            node.text_range()
        );
    }
}

/// What `PackageMember` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::PackageMember`, and the
///     node survives the round trip through `syntax()`;
/// (b) the production is `MemberPrefix` then **one** element (`SysML` 8.2.2.5.1), so no
///     member anywhere may carry two prefixes or two elements. This is the claim
///     `PackageMember::child_where` relies on when it takes the first match;
/// (c) the differential, and the one that matters here: `prefix()` and `element()`
///     partition the direct children. `element()` is defined as "not the prefix", so the
///     assertion re-derives both halves independently and demands that together they
///     account for every child and never for the same one — an accessor that returned
///     the prefix as the element would satisfy each half alone;
/// (d) the prefix is a `MemberPrefix` and the element never is;
/// (e) calling each accessor twice returns the same answer.
fn assert_package_member_accessor(node: &SyntaxNode) {
    let is_member = node.kind() == SyntaxKind::PackageMember;
    let cast = PackageMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_member,
        "PackageMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "PackageMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d): the two accessors partition this node's children.
    assert_package_member_partition(node, &member);

    // (e) idempotent.
    assert_eq!(
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        "a PackageMember accessor disagreed with itself between two calls on the same node"
    );
}

/// The two name slots of `member`, checked against the positions the production states.
///
/// Re-derived from the TOKEN SEQUENCE rather than by repeating the accessor's walk, so
/// this is a differential and not a restatement:
///
/// - both slots, if filled, stand before the `for` keyword — everything after it belongs
///   to the target, and a name there is inside the `QualifiedName` node;
/// - a short name requires a `<` before it, because that is the only thing that opens the
///   slot;
/// - the two are never the same token;
/// - and the arithmetic: the number of name tokens standing before `for` equals how many
///   slots came back filled. This is the one that catches a name being silently dropped,
///   which neither "it is after the `<`" nor "they differ" can see.
fn assert_alias_member_names(node: &SyntaxNode, member: &AliasMember) {
    // Everything before `for`, taken as an iterator rather than sliced at a position:
    // slicing is a workspace lint (invariant 3), and `get(..n).unwrap_or(..)` would buy
    // the same result with a branch that can never run, which is its own defect.
    let before_for: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .take_while(|token| token.kind() != SyntaxKind::KwFor)
        .collect();
    let is_name = |token: &SyntaxToken| {
        matches!(
            token.kind(),
            SyntaxKind::BasicName | SyntaxKind::UnrestrictedName
        )
    };

    let names: Vec<&SyntaxToken> = before_for.iter().filter(|t| is_name(t)).collect();
    let filled = usize::from(member.short_name().is_some()) + usize::from(member.name().is_some());
    assert_eq!(
        names.len(),
        filled,
        "an alias has {} name token(s) before `for` but {filled} slot(s) came back filled, \
         at {:?} — a name is being dropped or invented",
        names.len(),
        node.text_range()
    );

    if let Some(short) = member.short_name() {
        let opener = before_for
            .iter()
            .position(|token| token.kind() == SyntaxKind::Lt);
        assert!(
            opener.is_some(),
            "a short name was reported with no `<` to open the slot, at {:?}",
            node.text_range()
        );
        let short_at = before_for
            .iter()
            .position(|token| token.text_range() == short.text_range());
        assert!(
            short_at > opener,
            "the short name must stand after the `<`, at {:?}",
            node.text_range()
        );
    }

    if let (Some(short), Some(name)) = (member.short_name(), member.name()) {
        assert_ne!(
            short.text_range(),
            name.text_range(),
            "the short name and the member name must be different tokens, at {:?}",
            node.text_range()
        );
    }
}

/// What `AliasMember` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::AliasMember`, and the
///     node survives the round trip through `syntax()`;
/// (b) `MemberPrefix`, `QualifiedName` and `RelationshipBody` are stated once each
///     (`SysML` 8.2.2.5.1), so no alias may carry two of any of them, and each accessor
///     equals the child re-derived by walking the tree;
/// (c) the two name slots hold what their positions say — `assert_alias_member_names`;
/// (d) calling each accessor twice returns the same answer.
/// The three node children an alias may carry, each at most once.
///
/// `target()` returns a typed `QualifiedName` since that kind got a view of its own, so
/// it is compared through its node; `body()` is still raw, `RelationshipBody` having no
/// view yet. That asymmetry is the delegation rule mid-migration, not an inconsistency.
fn assert_alias_member_children(node: &SyntaxNode, member: &AliasMember) {
    assert_eq!(
        member.prefix().map(|prefix| prefix.syntax().clone()),
        children_of_kind(node, SyntaxKind::MemberPrefix)
            .first()
            .cloned(),
        "prefix() is not this node's MemberPrefix child at {:?}",
        node.text_range()
    );
    for (kind, accessor) in [
        (
            SyntaxKind::QualifiedName,
            member.target().map(|target| target.syntax().clone()),
        ),
        (
            SyntaxKind::RelationshipBody,
            member.body().map(|b| b.syntax().clone()),
        ),
    ] {
        let direct = children_of_kind(node, kind);
        assert!(
            direct.len() <= 1,
            "an alias carries at most one {:?}, but this one has {} at {:?}",
            kind,
            direct.len(),
            node.text_range()
        );
        assert_eq!(
            accessor,
            direct.first().cloned(),
            "the {:?} accessor is not this node's {:?} child at {:?}",
            kind,
            kind,
            node.text_range()
        );
    }
}

fn assert_alias_member_accessor(node: &SyntaxNode) {
    let is_alias = node.kind() == SyntaxKind::AliasMember;
    let cast = AliasMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_alias,
        "AliasMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "AliasMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) one of each, and the differential against the re-derivation.
    assert_alias_member_children(node, &member);

    // (c) the token slots, which every node-level assertion above is blind to.
    assert_alias_member_names(node, &member);

    // (d) idempotent.
    assert_eq!(
        (
            member.short_name().map(|t| t.text_range()),
            member.name().map(|t| t.text_range())
        ),
        (
            member.short_name().map(|t| t.text_range()),
            member.name().map(|t| t.text_range())
        ),
        "an AliasMember accessor disagreed with itself between two calls on the same node"
    );
}

/// What `MemberPrefix` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::MemberPrefix`, and the
///     node survives the round trip through `syntax()`;
/// (b) the production is `( visibility = VisibilityIndicator )?` and nothing else, so a
///     prefix's children are **zero or one `VisibilityIndicator` and nothing of any other
///     kind**. This is the claim that makes the accessor total: there is no damaged tree
///     in which a prefix means something this one method cannot say;
/// (c) the differential: `visibility()` equals the child re-derived by walking the tree;
/// (d) a zero-width prefix has no visibility, and one with a visibility is not zero
///     width — the two readings of "empty" cannot come apart;
/// (e) calling the accessor twice returns the same answer.
fn assert_member_prefix_accessor(node: &SyntaxNode) {
    let is_prefix = node.kind() == SyntaxKind::MemberPrefix;
    let cast = MemberPrefix::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_prefix,
        "MemberPrefix::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(prefix) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        prefix.syntax(),
        node,
        "MemberPrefix::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) nothing but visibilities, and at most one.
    let visibilities = children_of_kind(node, SyntaxKind::VisibilityIndicator);
    assert!(
        visibilities.len() <= 1,
        "a member prefix carries at most one VisibilityIndicator, but this one has {} at {:?}",
        visibilities.len(),
        node.text_range()
    );
    assert_eq!(
        node.children().count(),
        visibilities.len(),
        "a member prefix holds nothing but its visibility, yet this one has other \
         children ({:?}) at {:?}",
        node.children().map(|c| c.kind()).collect::<Vec<_>>(),
        node.text_range()
    );

    // (c) the differential.
    assert_eq!(
        prefix.visibility().map(|v| v.syntax().clone()),
        visibilities.first().cloned(),
        "visibility() is not this node's VisibilityIndicator child at {:?}",
        node.text_range()
    );

    // (d) the two readings of "empty" agree. A prefix is zero width exactly when no
    // visibility was written for it, so neither reading can drift from the other.
    assert_eq!(
        node.text_range().len() == 0.into(),
        prefix.visibility().is_none(),
        "a prefix is zero width exactly when it has no visibility, at {:?}",
        node.text_range()
    );

    // (e) idempotent.
    assert_eq!(
        prefix.visibility().map(|v| v.syntax().clone()),
        prefix.visibility().map(|v| v.syntax().clone()),
        "visibility() disagreed with itself between two calls on the same node"
    );
}

/// What `ElementFilterMember` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::ElementFilterMember`,
///     and the node survives the round trip through `syntax()`;
/// (b) the production is `MemberPrefix 'filter' OwnedExpression ';'` (`SysML`
///     8.2.2.5.1, `KerML` 8.2.5.13): one prefix, one `filter` keyword, one condition.
///     So no filter member anywhere may carry two prefixes, two conditions, or two
///     keywords — the claim both accessors rely on when they take the first match;
/// (c) the differential: `prefix()` and `filter()` partition the node's children, and
///     together account for every one of them exactly once. Each equality taken alone
///     passes an accessor that returned the prefix for both, because `filter()` is
///     defined as "not the prefix" and a defect can satisfy that vacuously;
/// (d) the positional claim the node-level assertions are blind to: the prefix stands
///     BEFORE the `filter` keyword and the condition AFTER it. `filter()` finds the
///     condition by kind-exclusion, so nothing in it checks that the thing it found is
///     the expression the keyword introduces;
/// (e) calling each accessor twice returns the same answer.
fn assert_element_filter_member_accessor(node: &SyntaxNode) {
    let is_filter = node.kind() == SyntaxKind::ElementFilterMember;
    let cast = ElementFilterMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_filter,
        "ElementFilterMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "ElementFilterMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d): the two accessors partition this node's children.
    assert_element_filter_member_partition(node, &member);

    // (e) the keyword, and the two slots it separates.
    assert_element_filter_member_keyword(node, &member);

    // (f) idempotent.
    assert_eq!(
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.filter()
        ),
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.filter()
        ),
        "an ElementFilterMember accessor disagreed with itself between two calls"
    );
}

/// `prefix()` and `filter()` partition `node`'s direct children.
///
/// The same shape as `assert_package_member_partition`, and for the same reason:
/// `filter()` is defined as "not the prefix", so each equality taken alone passes an
/// accessor that returned the prefix for both. The arithmetic is what rules that out.
fn assert_element_filter_member_partition(node: &SyntaxNode, member: &ElementFilterMember) {
    let prefixes = children_of_kind(node, SyntaxKind::MemberPrefix);
    let conditions: Vec<SyntaxNode> = node
        .children()
        .filter(|child| child.kind() != SyntaxKind::MemberPrefix)
        .collect();
    assert!(
        prefixes.len() <= 1,
        "a filter member carries at most one MemberPrefix, but this one has {} at {:?}",
        prefixes.len(),
        node.text_range()
    );
    assert!(
        conditions.len() <= 1,
        "a filter member carries at most one condition, but this one has {} ({:?}) at {:?}",
        conditions.len(),
        conditions.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        node.text_range()
    );

    // (c) the differential, and then the arithmetic that ties the two halves together.
    assert_eq!(
        member.prefix().map(|prefix| prefix.syntax().clone()),
        prefixes.first().cloned(),
        "prefix() is not this node's MemberPrefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        member.filter(),
        conditions.first().cloned(),
        "filter() is not this node's non-prefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        usize::from(member.prefix().is_some()) + usize::from(member.filter().is_some()),
        node.children().count(),
        "prefix() and filter() must account for every direct child exactly once, at {:?}",
        node.text_range()
    );
    if let (Some(prefix), Some(condition)) = (member.prefix(), member.filter()) {
        assert_ne!(
            prefix.syntax(),
            &condition,
            "filter() returned the prefix at {:?}",
            node.text_range()
        );
        assert_ne!(
            condition.kind(),
            SyntaxKind::MemberPrefix,
            "filter() returned a MemberPrefix at {:?}",
            node.text_range()
        );
    }
}

/// The `filter` keyword, and the two slots it separates.
///
/// `filter` is a reserved word in both languages (`RESERVED_KERML` and `RESERVED_SYSML`
/// in `crates/sv2-syntax/src/generated/kinds.rs`), so the token is a `KwFilter` and never
/// a name. The positional claim is the one nothing in either accessor checks: `filter()`
/// finds the condition by excluding the prefix's kind, so no part of it knows that what
/// it found is the expression the keyword introduces.
fn assert_element_filter_member_keyword(node: &SyntaxNode, member: &ElementFilterMember) {
    let keywords: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| token.kind() == SyntaxKind::KwFilter)
        .collect();
    assert_eq!(
        keywords.len(),
        1,
        "the production states one `filter` keyword, but this node has {} at {:?}",
        keywords.len(),
        node.text_range()
    );
    // Taken as a loop rather than by index: indexing is a workspace lint (invariant 3),
    // and a fallback branch would be one that can never run, given the length assertion
    // immediately above. The assertion makes this exactly one iteration.
    for keyword in keywords.iter().map(SyntaxToken::text_range) {
        if let Some(prefix) = member.prefix() {
            assert!(
                prefix.syntax().text_range().end() <= keyword.start(),
                "the prefix stands before the `filter` keyword, at {:?}",
                node.text_range()
            );
        }
        if let Some(condition) = member.filter() {
            assert!(
                condition.text_range().start() >= keyword.end(),
                "the condition stands after the `filter` keyword, at {:?}",
                node.text_range()
            );
        }
    }
}

/// What `QualifiedName` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::QualifiedName`, and the
///     node survives the round trip through `syntax()`;
/// (b) the production is `( '$' '::' )? ( NAME '::' )* NAME` (`KerML` 8.2.3.4.1), which
///     holds **tokens only** — so this node has no child nodes anywhere in the
///     repository, and every token in it is a name, a `::` or the one `$`;
/// (c) the differential: `segments()` equals the name tokens re-derived by walking the
///     node's own tokens. Equality, not containment — a subset check passes an accessor
///     that yields nothing, one that reverses the order, and one that drops a segment;
/// (d) `name()` is the LAST of `segments()` and nothing else, and `is_global()` equals
///     the presence of a `Dollar` token child. The `Dollar` is what tells the qualifier
///     from a segment named `$`, which the corpus writes both of (`Scoping.kerml`);
/// (e) calling each accessor twice returns the same answer.
fn assert_qualified_name_accessor(node: &SyntaxNode) {
    let is_name = node.kind() == SyntaxKind::QualifiedName;
    let cast = QualifiedName::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_name,
        "QualifiedName::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(name) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        name.syntax(),
        node,
        "QualifiedName::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) tokens only, and only the three kinds the production states. Trivia is skipped
    // because `qualified_name` eats it before the node opens, so any that lands inside is
    // between segments and belongs to no slot.
    assert_eq!(
        node.children().count(),
        0,
        "a qualified name holds tokens only, yet this one has child nodes ({:?}) at {:?}",
        node.children()
            .map(|child| child.kind())
            .collect::<Vec<_>>(),
        node.text_range()
    );

    // (c) and (d): the segments, and the two accessors derived from them.
    assert_qualified_name_segments(node, &name);

    // (e) idempotent.
    assert_eq!(
        name.segments()
            .map(|token| token.text_range())
            .collect::<Vec<_>>(),
        name.segments()
            .map(|token| token.text_range())
            .collect::<Vec<_>>(),
        "segments() disagreed with itself between two calls on the same node"
    );
}

/// `segments()`, and the `name()` and `is_global()` that are read off it.
///
/// Re-derived from the TOKEN SEQUENCE rather than by repeating the accessor's own filter,
/// so this is a differential and not a restatement.
fn assert_qualified_name_segments(node: &SyntaxNode, name: &QualifiedName) {
    let written: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| {
            matches!(
                token.kind(),
                SyntaxKind::BasicName | SyntaxKind::UnrestrictedName
            )
        })
        .collect();
    let reported: Vec<SyntaxToken> = name.segments().collect();
    assert_eq!(
        reported
            .iter()
            .map(SyntaxToken::text_range)
            .collect::<Vec<_>>(),
        written
            .iter()
            .map(SyntaxToken::text_range)
            .collect::<Vec<_>>(),
        "segments() is not exactly this node's name tokens, in order, at {:?}",
        node.text_range()
    );

    // (d) `name()` is the last segment, and the qualifier is the `$` TOKEN rather than
    // anything about the text: a segment may itself be named `$`, written `'$'`, and
    // then it is an UnrestrictedName and not the qualifier (`Scoping.kerml` lines 32
    // and 35 write both).
    assert_eq!(
        name.name().map(|token| token.text_range()),
        written.last().map(SyntaxToken::text_range),
        "name() is not the last segment at {:?}",
        node.text_range()
    );
    let dollars = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| token.kind() == SyntaxKind::Dollar)
        .count();
    assert!(
        dollars <= 1,
        "the production states one `$` at most, but this name has {dollars} at {:?}",
        node.text_range()
    );
    assert_eq!(
        name.is_global(),
        dollars == 1,
        "is_global disagreed with the presence of a Dollar token child at {:?}",
        node.text_range()
    );

    // (e) idempotent.
    assert_eq!(
        name.segments()
            .map(|token| token.text_range())
            .collect::<Vec<_>>(),
        name.segments()
            .map(|token| token.text_range())
            .collect::<Vec<_>>(),
        "segments() disagreed with itself between two calls on the same node"
    );
}

/// What `VisibilityIndicator` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::VisibilityIndicator`,
///     and the node survives the round trip through `syntax()`;
/// (b) the production is `'public' | 'private' | 'protected'` (`KerML` 8.2.3.4.1), an
///     alternation of three terminals, so the node holds **one token and no child node**
///     — and the token is one of those three keywords and never anything else. That is
///     the claim that makes the accessor total;
/// (c) the differential: `keyword()` equals the token re-derived by walking the node's
///     own tokens;
/// (d) the node's width is the keyword's width. A zero-width indicator would mean the
///     parser took `visibility_indicator`'s error path, which nothing reaches — asserting
///     it here is what would notice if that changed.
fn assert_visibility_indicator_accessor(node: &SyntaxNode) {
    let is_indicator = node.kind() == SyntaxKind::VisibilityIndicator;
    let cast = VisibilityIndicator::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_indicator,
        "VisibilityIndicator::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(indicator) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        indicator.syntax(),
        node,
        "VisibilityIndicator::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d): the one token, and the two accessors read off it.
    assert_visibility_indicator_token(node, &indicator);
}

/// The one keyword token an indicator holds, and what the accessor makes of it.
///
/// Re-derived from the token sequence rather than by calling the accessor twice, so this
/// is a differential. The kind check is the alternation itself: three terminals, so a
/// token of any other kind here would mean the tree disagrees with the grammar.
fn assert_visibility_indicator_token(node: &SyntaxNode, indicator: &VisibilityIndicator) {
    assert_eq!(
        node.children().count(),
        0,
        "an indicator is one terminal, yet this one has child nodes ({:?}) at {:?}",
        node.children()
            .map(|child| child.kind())
            .collect::<Vec<_>>(),
        node.text_range()
    );
    let written: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !token.text().trim().is_empty())
        .collect();
    assert!(
        written.len() <= 1,
        "the production is one terminal, but this indicator holds {} ({:?}) at {:?}",
        written.len(),
        written.iter().map(SyntaxToken::kind).collect::<Vec<_>>(),
        node.text_range()
    );
    for token in &written {
        assert!(
            matches!(
                token.kind(),
                SyntaxKind::KwPublic | SyntaxKind::KwPrivate | SyntaxKind::KwProtected
            ),
            "an indicator holds one of the three visibility keywords, not {:?}, at {:?}",
            token.kind(),
            node.text_range()
        );
    }

    // (c) the differential.
    assert_eq!(
        indicator.keyword().map(|token| token.text_range()),
        written.first().map(SyntaxToken::text_range),
        "keyword() is not this node's own keyword token at {:?}",
        node.text_range()
    );

    // (d) the node is exactly as wide as the keyword it holds. An indicator with no
    // keyword would be zero width, which is the shape `visibility_indicator`'s
    // unreachable error path would produce.
    assert_eq!(
        indicator.keyword().is_some(),
        node.text_range().len() > 0.into(),
        "an indicator is non-empty exactly when it holds a keyword, at {:?}",
        node.text_range()
    );
}

/// What `ImportDeclaration` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::ImportDeclaration`, and
///     the node survives the round trip through `syntax()`;
/// (b) the production is `MembershipImport | NamespaceImport` (`KerML` 8.2.3.4.2,
///     `SysML` 8.2.2.5.1), and this parser builds a node for whichever matched — at a
///     checkpoint, in `imported`. So the declaration is a pure wrapper: **exactly one
///     child node, and no token of its own.** The separators and stars belong to the
///     alternative inside it, which is why no accessor here goes looking for them;
/// (c) the child is one of those two kinds and nothing else — the claim that makes
///     `imported()`'s raw return readable, because the kind is the discriminator;
/// (d) the differential: `imported()` equals that child, re-derived by walking the tree;
/// (e) calling the accessor twice returns the same answer.
fn assert_import_declaration_accessor(node: &SyntaxNode) {
    let is_declaration = node.kind() == SyntaxKind::ImportDeclaration;
    let cast = ImportDeclaration::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_declaration,
        "ImportDeclaration::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(declaration) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        declaration.syntax(),
        node,
        "ImportDeclaration::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) a pure wrapper: one child, and nothing else at all. The token half is the
    // assertion that keeps `imported()` honest — if a separator ever became a direct
    // token here, "the child is the whole content" would have stopped being true.
    let kids: Vec<SyntaxNode> = node.children().collect();
    assert_eq!(
        kids.len(),
        1,
        "a declaration wraps exactly one alternative, but this one has {} ({:?}) at {:?}",
        kids.len(),
        kids.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        node.text_range()
    );
    assert_eq!(
        node.children_with_tokens().count(),
        1,
        "a declaration holds no token of its own, yet this one has {:?} at {:?}",
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .map(|token| token.kind())
            .collect::<Vec<_>>(),
        node.text_range()
    );

    // (c) and (d): which alternative, and the differential.
    for child in &kids {
        assert!(
            matches!(
                child.kind(),
                SyntaxKind::MembershipImport | SyntaxKind::NamespaceImport
            ),
            "a declaration wraps one of the two import alternatives, not {:?}, at {:?}",
            child.kind(),
            node.text_range()
        );
    }
    assert_eq!(
        declaration.imported(),
        kids.first().cloned(),
        "imported() is not this node's one child at {:?}",
        node.text_range()
    );

    // (e) idempotent.
    assert_eq!(
        declaration.imported(),
        declaration.imported(),
        "imported() disagreed with itself between two calls on the same node"
    );
}

/// What `RelationshipBody` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::RelationshipBody`, and
///     the node survives the round trip through `syntax()`;
/// (b) the production is `';' | '{' ... '}'` (`SysML` 8.2.2.2, `KerML` 8.2.3.1), so the
///     only tokens it may hold directly are `;`, `{` and `}` — and never a `;` together
///     with a brace, because those are the two alternatives;
/// (c) the differential: `elements()` yields the node's direct children **exactly**,
///     unfiltered and in order. Equality, not containment, and unfiltered on purpose —
///     `SysML` admits only `OwnedAnnotation` while `KerML`'s `RelationshipOwnedElement`
///     also admits an element, and recovery contributes `Error` nodes (ADR-0002), so a
///     filtering accessor would silently drop two of the three;
/// (d) `terminator()` is the `;` or the `}`, by position: it is the LAST token of the
///     node, and `None` exactly when the body never closed. The three reachable shapes
///     are a `;`, a closed brace pair, and nothing at all — the last being the fourteen
///     zero-width bodies left by a relationship unterminated at end of input;
/// (e) calling each accessor twice returns the same answer.
fn assert_relationship_body_accessor(node: &SyntaxNode) {
    let is_body = node.kind() == SyntaxKind::RelationshipBody;
    let cast = RelationshipBody::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_body,
        "RelationshipBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(body) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        body.syntax(),
        node,
        "RelationshipBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d).
    assert_relationship_body_shape(node, &body);

    // (e) idempotent.
    assert_eq!(
        body.elements().map(|n| n.text_range()).collect::<Vec<_>>(),
        body.elements().map(|n| n.text_range()).collect::<Vec<_>>(),
        "elements() disagreed with itself between two calls on the same node"
    );
}

/// The tokens a relationship body may hold, its children, and which token closed it.
///
/// `elements()` is re-derived by walking the children directly rather than by repeating
/// the accessor's own call, so this is a differential and not a restatement.
fn assert_relationship_body_shape(node: &SyntaxNode, body: &RelationshipBody) {
    // (b) only the three punctuation tokens of the two alternatives, and never a `;`
    // beside a brace.
    let written: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !token.text().trim().is_empty())
        .collect();
    for token in &written {
        assert!(
            matches!(
                token.kind(),
                SyntaxKind::Semicolon | SyntaxKind::LBrace | SyntaxKind::RBrace
            ),
            "a relationship body holds only `;`, `{{` or `}}` directly, not {:?}, at {:?}",
            token.kind(),
            node.text_range()
        );
    }
    let has_semicolon = written
        .iter()
        .any(|token| token.kind() == SyntaxKind::Semicolon);
    let has_brace = written
        .iter()
        .any(|token| matches!(token.kind(), SyntaxKind::LBrace | SyntaxKind::RBrace));
    assert!(
        !(has_semicolon && has_brace),
        "`;` and braces are the two alternatives, so no body may hold both, at {:?}",
        node.text_range()
    );

    // (c) the differential, unfiltered and in order.
    let direct: Vec<SyntaxNode> = node.children().collect();
    assert_eq!(
        body.elements().map(|n| n.text_range()).collect::<Vec<_>>(),
        direct
            .iter()
            .map(SyntaxNode::text_range)
            .collect::<Vec<_>>(),
        "elements() is not exactly this node's direct children, in order, at {:?}",
        node.text_range()
    );

    // (d) the terminator is the node's last token, and it is one of the two closers.
    let closer = written
        .last()
        .filter(|token| matches!(token.kind(), SyntaxKind::Semicolon | SyntaxKind::RBrace))
        .cloned();
    assert_eq!(
        body.terminator().map(|token| token.text_range()),
        closer.as_ref().map(SyntaxToken::text_range),
        "terminator() is not the token that closed this body at {:?}",
        node.text_range()
    );
    if body.terminator().is_none() {
        assert!(
            !has_semicolon,
            "a body holding a `;` closed with it, at {:?}",
            node.text_range()
        );
    }
}

/// What `NamespaceFeatureMember` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is
///     `SyntaxKind::NamespaceFeatureMember`, and the node survives the round trip;
/// (b) the production is `MemberPrefix ownedRelatedElement += FeatureElement` (`KerML`
///     8.2.3.4.1) with **both slots mandatory**, so every one of these nodes holds
///     exactly one prefix and exactly one element — asserted as equality rather than as
///     "at most one", because that is what the measurement says and a weaker assertion
///     would let a missing element through. It also holds no token of its own;
/// (c) the differential: `prefix()` and `element()` partition the children, and together
///     account for every one of them exactly once. Each equality alone passes an accessor
///     that returned the prefix for both, `element()` being defined as "not the prefix";
/// (d) the prefix is a `MemberPrefix`, the element never is, and the element is never an
///     `Error` — `feature_element` ends in a total fallback to `feature()`, so the
///     dispatch cannot fail to produce one of `FeatureElement`'s alternatives;
/// (e) calling each accessor twice returns the same answer.
fn assert_namespace_feature_member_accessor(node: &SyntaxNode) {
    let is_member = node.kind() == SyntaxKind::NamespaceFeatureMember;
    let cast = NamespaceFeatureMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_member,
        "NamespaceFeatureMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "NamespaceFeatureMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d): the two mandatory slots, and what they may hold.
    assert_namespace_feature_member_slots(node, &member);

    // (e) idempotent.
    assert_eq!(
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        "a NamespaceFeatureMember accessor disagreed with itself between two calls"
    );
}

/// The two mandatory slots of a `NamespaceFeatureMember`, and what each may hold.
///
/// Both are re-derived by walking the children directly, so this is a differential. The
/// counts are asserted as equality rather than "at most one" because the production makes
/// both slots mandatory and the measurement agrees over all 133 instances — "at most one"
/// would let a missing element through.
fn assert_namespace_feature_member_slots(node: &SyntaxNode, member: &NamespaceFeatureMember) {
    let prefixes = children_of_kind(node, SyntaxKind::MemberPrefix);
    let elements: Vec<SyntaxNode> = node
        .children()
        .filter(|child| child.kind() != SyntaxKind::MemberPrefix)
        .collect();
    assert_eq!(
        prefixes.len(),
        1,
        "both slots are mandatory, so there is exactly one prefix, not {} at {:?}",
        prefixes.len(),
        node.text_range()
    );
    assert_eq!(
        elements.len(),
        1,
        "and exactly one element, not {} ({:?}) at {:?}",
        elements.len(),
        elements.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        node.text_range()
    );
    assert_eq!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|token| !token.text().trim().is_empty())
            .count(),
        0,
        "the production states no terminal of its own, yet this node holds one at {:?}",
        node.text_range()
    );

    // (c) the differential, then the arithmetic that ties the halves together.
    assert_eq!(
        member.prefix().map(|prefix| prefix.syntax().clone()),
        prefixes.first().cloned(),
        "prefix() is not this node's MemberPrefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        member.element(),
        elements.first().cloned(),
        "element() is not this node's non-prefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        usize::from(member.prefix().is_some()) + usize::from(member.element().is_some()),
        node.children().count(),
        "prefix() and element() must account for every direct child exactly once, at {:?}",
        node.text_range()
    );

    // (d) what the element may be.
    assert_namespace_feature_element_kind(node, member);
}

/// The element slot of a `NamespaceFeatureMember` is never the prefix and never an
/// `Error`.
///
/// The second half is a claim about the parser, not the grammar: `feature_element`
/// (`crates/sv2-syntax/src/parser/feature.rs`) dispatches on each alternative's reserved
/// word and ends in a total fallback to `feature()`, so the dispatch cannot fail to
/// produce one of `FeatureElement`'s ten alternatives. If that ever stopped being true,
/// this is where it would show.
fn assert_namespace_feature_element_kind(node: &SyntaxNode, member: &NamespaceFeatureMember) {
    let Some(element) = member.element() else {
        return;
    };
    assert_ne!(
        element.kind(),
        SyntaxKind::MemberPrefix,
        "element() returned a MemberPrefix at {:?}",
        node.text_range()
    );
    assert_ne!(
        element.kind(),
        SyntaxKind::Error,
        "feature_element's fallback means the element is always one of \
         FeatureElement's alternatives, never an Error, at {:?}",
        node.text_range()
    );
}

/// What `NonFeatureMember` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::NonFeatureMember`, and
///     the node survives the round trip;
/// (b) the production is `MemberPrefix ownedRelatedElement += MemberElement` (`KerML`
///     8.2.3.4.1) with **both slots mandatory**, so every one of these nodes holds exactly
///     one prefix and exactly one element, and no token of its own;
/// (c) the differential: `prefix()` and `element()` partition the children, and together
///     account for every one of them exactly once;
/// (d) the prefix is a `MemberPrefix`, the element never is, and the element is never an
///     `Error` -- `membership` is entered only when `at_kerml_non_feature_element` or
///     `at_annotating_member` holds, and reads the element by the same list, so a member
///     is never opened over an element it cannot read;
/// (e) calling each accessor twice returns the same answer.
fn assert_non_feature_member_accessor(node: &SyntaxNode) {
    let is_member = node.kind() == SyntaxKind::NonFeatureMember;
    let cast = NonFeatureMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_member,
        "NonFeatureMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "NonFeatureMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b), (c) and (d): the two mandatory slots, and what they may hold.
    assert_non_feature_member_slots(node, &member);

    // (e) idempotent.
    assert_eq!(
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        (
            member.prefix().map(|prefix| prefix.syntax().clone()),
            member.element()
        ),
        "a NonFeatureMember accessor disagreed with itself between two calls"
    );
}

/// The two mandatory slots of a `NonFeatureMember`, and what each may hold.
///
/// Re-derived by walking the children directly, so this is a differential. The counts are
/// equality rather than "at most one" because the production makes both slots mandatory
/// and the measurement agrees over all 608 instances.
fn assert_non_feature_member_slots(node: &SyntaxNode, member: &NonFeatureMember) {
    let prefixes = children_of_kind(node, SyntaxKind::MemberPrefix);
    let elements: Vec<SyntaxNode> = node
        .children()
        .filter(|child| child.kind() != SyntaxKind::MemberPrefix)
        .collect();
    assert_eq!(
        prefixes.len(),
        1,
        "both slots are mandatory, so there is exactly one prefix, not {} at {:?}",
        prefixes.len(),
        node.text_range()
    );
    assert_eq!(
        elements.len(),
        1,
        "and exactly one element, not {} ({:?}) at {:?}",
        elements.len(),
        elements.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        node.text_range()
    );
    assert_eq!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|token| !token.text().trim().is_empty())
            .count(),
        0,
        "the production states no terminal of its own, yet this node holds one at {:?}",
        node.text_range()
    );

    // The production writes the prefix first. Asserted because it is what makes
    // prefix() reading descendants rather than children an equivalent mutation: preorder
    // reaches this node's own MemberPrefix before any nested inside the element only
    // while it is the first child.
    assert_eq!(
        node.first_child(),
        prefixes.first().cloned(),
        "the MemberPrefix is not this node's first child at {:?}",
        node.text_range()
    );

    // (c) the differential, then the arithmetic that ties the halves together.
    assert_eq!(
        member.prefix().map(|prefix| prefix.syntax().clone()),
        prefixes.first().cloned(),
        "prefix() is not this node's MemberPrefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        member.element(),
        elements.first().cloned(),
        "element() is not this node's non-prefix child at {:?}",
        node.text_range()
    );
    assert_eq!(
        usize::from(member.prefix().is_some()) + usize::from(member.element().is_some()),
        node.children().count(),
        "prefix() and element() must account for every direct child exactly once, at {:?}",
        node.text_range()
    );

    // (d) what the element may be.
    assert_non_feature_element_kind(node, member);
}

/// The element slot of a `NonFeatureMember` is never the prefix and never an `Error`.
///
/// The second half is a claim about the parser, not the grammar: `body_element`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) enters `membership` only when
/// `at_kerml_non_feature_element` or `at_annotating_member` holds, and
/// `kerml_non_feature_element` reads the element by the same list, so a member is never
/// opened over an element it cannot read. If that ever stopped being true, this is where
/// it would show.
fn assert_non_feature_element_kind(node: &SyntaxNode, member: &NonFeatureMember) {
    let Some(element) = member.element() else {
        return;
    };
    assert!(
        !matches!(element.kind(), SyntaxKind::MemberPrefix | SyntaxKind::Error),
        "a member is opened only over an element membership can read, so this is \
         neither the prefix nor an Error: {:?} at {:?}",
        element.kind(),
        node.text_range()
    );
}

/// What `Package` must satisfy at every node, whatever the tree:
///
/// (a) `cast` succeeds exactly when `node.kind()` is `SyntaxKind::Package`, and the node
///     survives the round trip;
/// (b) the production is `( ownedRelationship += PrefixMetadataMember )*
///     PackageDeclaration PackageBody` (`SysML` 8.2.2.5.1, `KerML` 8.2.5.13), so every one
///     of these nodes holds exactly one declaration and exactly one body, any metadata
///     before them, and no token of its own;
/// (c) the differential: the children, in order, are exactly `prefix_metadata()`, then
///     `declaration()`, then `body()` — equality over the whole sequence, so an accessor
///     that dropped, reordered or duplicated a child fails;
/// (d) calling each accessor twice returns the same answer.
fn assert_package_accessor(node: &SyntaxNode) {
    let is_package = node.kind() == SyntaxKind::Package;
    let cast = Package::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_package,
        "Package::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(package) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        package.syntax(),
        node,
        "Package::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) and (c): the slots, re-derived from the children.
    assert_package_slots(node, &package);

    // (d) idempotent.
    assert_eq!(
        (
            package.prefix_metadata().collect::<Vec<_>>(),
            package
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            package.body().map(|body| body.syntax().clone())
        ),
        (
            package.prefix_metadata().collect::<Vec<_>>(),
            package
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            package.body().map(|body| body.syntax().clone())
        ),
        "a Package accessor disagreed with itself between two calls"
    );
}

/// The slots of a `Package`, re-derived by walking its children directly. All three are
/// raw: none of `PrefixMetadataMember`, `PackageDeclaration` and `PackageBody` has a view
/// yet.
fn assert_package_slots(node: &SyntaxNode, package: &Package) {
    let declarations = children_of_kind(node, SyntaxKind::PackageDeclaration);
    let bodies = children_of_kind(node, SyntaxKind::PackageBody);
    assert_eq!(
        (declarations.len(), bodies.len()),
        (1, 1),
        "the declaration and the body are mandatory, so one of each, at {:?}",
        node.text_range()
    );
    assert_eq!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|token| !token.text().trim().is_empty())
            .count(),
        0,
        "the production states no terminal of its own, yet this node holds one at {:?}",
        node.text_range()
    );

    // (c) the differential, as the full ordered sequence of children. The metadata is
    // every child before the declaration, so a child of any other kind there fails too.
    let metadata = children_of_kind(node, SyntaxKind::PrefixMetadataMember);
    let expected: Vec<SyntaxNode> = metadata
        .iter()
        .chain(&declarations)
        .chain(&bodies)
        .cloned()
        .collect();
    assert_eq!(
        node.children().collect::<Vec<_>>(),
        expected,
        "the children are not metadata, then the declaration, then the body, at {:?}",
        node.text_range()
    );
    assert_eq!(
        package
            .prefix_metadata()
            .chain(
                package
                    .declaration()
                    .map(|declaration| declaration.syntax().clone())
            )
            .chain(package.body().map(|body| body.syntax().clone()))
            .collect::<Vec<_>>(),
        expected,
        "prefix_metadata(), declaration() and body() are not this node's children, \
         in order, at {:?}",
        node.text_range()
    );

    // Neither a PrefixMetadataMember nor a PackageDeclaration can hold a package body:
    // their productions reach a typing and an identification, never a body. Asserted
    // because it is what makes body() reading descendants rather than children an
    // equivalent mutation: with the body last, preorder reaches it before anything
    // nested inside it only while nothing before it holds one.
    assert!(
        metadata.iter().chain(&declarations).all(|child| child
            .descendants()
            .all(|d| d.kind() != SyntaxKind::PackageBody)),
        "a package body inside a package's metadata or declaration, at {:?}",
        node.text_range()
    );
}

fn assert_library_package_accessor(node: &SyntaxNode) {
    let is_library_package = node.kind() == SyntaxKind::LibraryPackage;
    let cast = LibraryPackage::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_library_package,
        "LibraryPackage::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(library) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        library.syntax(),
        node,
        "LibraryPackage::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the keywords, and (c) the slots, re-derived from the children.
    assert_library_package_keywords(node, &library);
    assert_library_package_slots(node, &library);

    // (d) idempotent.
    assert_eq!(
        (
            library.is_standard(),
            library.prefix_metadata().collect::<Vec<_>>(),
            library
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            library.body().map(|body| body.syntax().clone())
        ),
        (
            library.is_standard(),
            library.prefix_metadata().collect::<Vec<_>>(),
            library
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            library.body().map(|body| body.syntax().clone())
        ),
        "a LibraryPackage accessor disagreed with itself between two calls"
    );
}

/// The two keywords of a `LibraryPackage`: its own tokens are `standard`, if written, then
/// `library`, and nothing else, all before its first child node. `library_package` is
/// entered only once `at_library_package` has seen `library`, so the `library` is always
/// there.
fn assert_library_package_keywords(node: &SyntaxNode, library: &LibraryPackage) {
    let mut keywords = Vec::new();
    for element in node.children_with_tokens() {
        match element {
            SyntaxElement::Node(_) => break,
            SyntaxElement::Token(token) if !token.text().trim().is_empty() => {
                keywords.push(token.kind());
            }
            SyntaxElement::Token(_) => {}
        }
    }
    let own = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !token.text().trim().is_empty())
        .count();
    assert_eq!(
        own,
        keywords.len(),
        "a terminal of this node's own after its first child, at {:?}",
        node.text_range()
    );
    let expected: &[SyntaxKind] = if library.is_standard() {
        &[SyntaxKind::KwStandard, SyntaxKind::KwLibrary]
    } else {
        &[SyntaxKind::KwLibrary]
    };
    assert_eq!(
        keywords,
        expected,
        "is_standard() disagrees with the keywords written, at {:?}",
        node.text_range()
    );
}

/// The slots of a `LibraryPackage`, re-derived by walking its children directly. All three
/// are raw: none of `PrefixMetadataMember`, `PackageDeclaration` and `PackageBody` has a
/// view yet.
fn assert_library_package_slots(node: &SyntaxNode, library: &LibraryPackage) {
    let declarations = children_of_kind(node, SyntaxKind::PackageDeclaration);
    let bodies = children_of_kind(node, SyntaxKind::PackageBody);
    assert_eq!(
        (declarations.len(), bodies.len()),
        (1, 1),
        "the declaration and the body are mandatory, so one of each, at {:?}",
        node.text_range()
    );

    // (c) the differential, as the full ordered sequence of children. The metadata is
    // every child before the declaration, so a child of any other kind there fails too.
    let metadata = children_of_kind(node, SyntaxKind::PrefixMetadataMember);
    let expected: Vec<SyntaxNode> = metadata
        .iter()
        .chain(&declarations)
        .chain(&bodies)
        .cloned()
        .collect();
    assert_eq!(
        node.children().collect::<Vec<_>>(),
        expected,
        "the children are not metadata, then the declaration, then the body, at {:?}",
        node.text_range()
    );
    assert_eq!(
        library
            .prefix_metadata()
            .chain(
                library
                    .declaration()
                    .map(|declaration| declaration.syntax().clone())
            )
            .chain(library.body().map(|body| body.syntax().clone()))
            .collect::<Vec<_>>(),
        expected,
        "prefix_metadata(), declaration() and body() are not this node's children, \
         in order, at {:?}",
        node.text_range()
    );

    // Nothing before the declaration holds a declaration, and nothing before the body
    // holds a body: a PrefixMetadataMember reaches a typing, a PackageDeclaration an
    // identification, never a package. Asserted because it is what makes declaration()
    // and body() reading descendants rather than children equivalent mutations: each
    // slot comes after everything that precedes it in preorder only while those hold
    // none of their own.
    assert!(
        metadata
            .iter()
            .all(|child| child.descendants().all(|d| !matches!(
                d.kind(),
                SyntaxKind::PackageDeclaration | SyntaxKind::PackageBody
            )))
            && declarations.iter().all(|child| child
                .descendants()
                .all(|d| d.kind() != SyntaxKind::PackageBody)),
        "a package declaration or body nested before its own slot, at {:?}",
        node.text_range()
    );
}

/// What `MembershipImport` must satisfy at every node, whatever the tree. The name is
/// typed (`QualifiedName`); the suffix is this node's own tokens, read as a bool.
fn assert_membership_import_accessor(node: &SyntaxNode) {
    let is_membership = node.kind() == SyntaxKind::MembershipImport;
    let cast = MembershipImport::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_membership,
        "MembershipImport::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(membership) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        membership.syntax(),
        node,
        "MembershipImport::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) one child, the name, which `qualified_name` always builds; and the differential.
    let kids: Vec<SyntaxNode> = node.children().collect();
    assert_eq!(
        kids.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        [SyntaxKind::QualifiedName],
        "a membership import holds its name and no other node, at {:?}",
        node.text_range()
    );
    assert_eq!(
        membership.name().map(|name| name.syntax().clone()),
        kids.first().cloned(),
        "name() is not this node's QualifiedName, at {:?}",
        node.text_range()
    );

    // The name holds no `**`: a QualifiedName is names, `::` and `$` (`KerML` 8.2.3.4.1).
    // Asserted because it is what makes is_recursive() reading descendants rather than
    // its own tokens an equivalent mutation: the only `**` beneath the node is its own.
    assert!(
        kids.iter().all(|name| name
            .descendants_with_tokens()
            .all(|element| element.kind() != SyntaxKind::StarStar)),
        "a `**` inside a membership import's name, at {:?}",
        node.text_range()
    );

    // (c) the suffix: nothing before the name, and after it `::` then `**`, `::` alone
    // (reported by `import_suffix`), or nothing. is_recursive() is whether the `**` is
    // there.
    assert_membership_import_suffix(node, &membership);

    // (d) idempotent.
    assert_eq!(
        (
            membership.name().map(|name| name.syntax().clone()),
            membership.is_recursive()
        ),
        (
            membership.name().map(|name| name.syntax().clone()),
            membership.is_recursive()
        ),
        "a MembershipImport accessor disagreed with itself between two calls"
    );
}

/// The own tokens of a `MembershipImport`, all after its name, and what they say about
/// `is_recursive()`.
fn assert_membership_import_suffix(node: &SyntaxNode, membership: &MembershipImport) {
    let mut before = 0;
    let mut suffix = Vec::new();
    let mut seen_name = false;
    for element in node.children_with_tokens() {
        match element {
            SyntaxElement::Node(_) => seen_name = true,
            SyntaxElement::Token(token) if !token.text().trim().is_empty() => {
                if seen_name {
                    suffix.push(token.kind());
                } else {
                    before += 1;
                }
            }
            SyntaxElement::Token(_) => {}
        }
    }
    assert_eq!(
        before,
        0,
        "a terminal of the import's own before its name, at {:?}",
        node.text_range()
    );
    let expected: &[SyntaxKind] = if membership.is_recursive() {
        &[SyntaxKind::ColonColon, SyntaxKind::StarStar]
    } else if suffix.is_empty() {
        &[]
    } else {
        &[SyntaxKind::ColonColon]
    };
    assert_eq!(
        suffix,
        expected,
        "is_recursive() disagrees with the suffix written, at {:?}",
        node.text_range()
    );
}

/// What `NamespaceImport` must satisfy at every node, whatever the tree. Two alternatives
/// (`KerML` 8.2.3.4.2): a name and its own `::*` suffix, or a `FilterPackage` and no
/// token of its own. The name and the filter package are typed (`QualifiedName`,
/// `FilterPackage`); the suffix is read as a bool.
fn assert_namespace_import_accessor(node: &SyntaxNode) {
    let is_namespace = node.kind() == SyntaxKind::NamespaceImport;
    let cast = NamespaceImport::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_namespace,
        "NamespaceImport::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(namespace) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        namespace.syntax(),
        node,
        "NamespaceImport::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) exactly one child, the name or the filter package, and the differential: each
    // accessor returns that child when it is its kind and nothing otherwise, so exactly
    // one of the two answers.
    let kids: Vec<SyntaxNode> = node.children().collect();
    let child_kinds: Vec<SyntaxKind> = kids.iter().map(SyntaxNode::kind).collect();
    assert!(
        child_kinds == [SyntaxKind::QualifiedName] || child_kinds == [SyntaxKind::FilterPackage],
        "a namespace import holds one node, its name or its filter, at {:?}: {child_kinds:?}",
        node.text_range()
    );
    let child_of = |kind: SyntaxKind| kids.first().filter(|kid| kid.kind() == kind).cloned();
    assert_eq!(
        (
            namespace.name().map(|name| name.syntax().clone()),
            namespace
                .filter_package()
                .map(|filter| filter.syntax().clone())
        ),
        (
            child_of(SyntaxKind::QualifiedName),
            child_of(SyntaxKind::FilterPackage)
        ),
        "name() and filter_package() disagree with the one child, at {:?}",
        node.text_range()
    );

    // (c) the suffix: this node's own tokens, and what they say about is_recursive().
    assert_namespace_import_suffix(node, &namespace);

    // (d) idempotent.
    assert_eq!(
        (
            namespace.name().map(|name| name.syntax().clone()),
            namespace
                .filter_package()
                .map(|filter| filter.syntax().clone()),
            namespace.is_recursive()
        ),
        (
            namespace.name().map(|name| name.syntax().clone()),
            namespace
                .filter_package()
                .map(|filter| filter.syntax().clone()),
            namespace.is_recursive()
        ),
        "a NamespaceImport accessor disagreed with itself between two calls"
    );
}

/// The own tokens of a `NamespaceImport`. After a name, `::` `*` and then the recursive
/// suffix whole, its `::` alone (reported by `recursive_suffix`), or nothing. Beside a
/// filter package, none at all: the second alternative assigns no `isRecursive`, and
/// the `**` a filtered import writes belongs to the import inside the filter.
fn assert_namespace_import_suffix(node: &SyntaxNode, namespace: &NamespaceImport) {
    let mut before = 0;
    let mut own = Vec::new();
    let mut seen_child = false;
    for element in node.children_with_tokens() {
        match element {
            SyntaxElement::Node(_) => seen_child = true,
            SyntaxElement::Token(token) if !token.text().trim().is_empty() => {
                if seen_child {
                    own.push(token.kind());
                } else {
                    before += 1;
                }
            }
            SyntaxElement::Token(_) => {}
        }
    }
    assert_eq!(
        before,
        0,
        "a terminal of the import's own before its name, at {:?}",
        node.text_range()
    );
    let expected: &[SyntaxKind] = if namespace.filter_package().is_some() {
        &[]
    } else if namespace.is_recursive() {
        &[
            SyntaxKind::ColonColon,
            SyntaxKind::Star,
            SyntaxKind::ColonColon,
            SyntaxKind::StarStar,
        ]
    } else if own.len() > 2 {
        &[
            SyntaxKind::ColonColon,
            SyntaxKind::Star,
            SyntaxKind::ColonColon,
        ]
    } else {
        &[SyntaxKind::ColonColon, SyntaxKind::Star]
    };
    assert_eq!(
        own,
        expected,
        "is_recursive() disagrees with the suffix written, at {:?}",
        node.text_range()
    );
    assert!(
        !namespace.is_recursive() || namespace.filter_package().is_none(),
        "a filtered namespace import reported a recursion of its own, at {:?}",
        node.text_range()
    );
}

/// What `OwnedAnnotation` must satisfy at every node, whatever the tree. Its one child is
/// the `AnnotatingElement`, an alternation that builds no node, so `element()` is raw and
/// is the concrete element.
fn assert_owned_annotation_accessor(node: &SyntaxNode) {
    let is_annotation = node.kind() == SyntaxKind::OwnedAnnotation;
    let cast = OwnedAnnotation::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_annotation,
        "OwnedAnnotation::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(annotation) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        annotation.syntax(),
        node,
        "OwnedAnnotation::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) one child and no terminal of its own: `ownedRelatedElement += AnnotatingElement`
    // states nothing else (`SysML` 8.2.2.4.1, `KerML` 8.2.3.3.1). And the differential,
    // unfiltered on both sides: element() is that child, whatever its kind.
    let kids: Vec<SyntaxNode> = node.children().collect();
    assert_eq!(
        kids.len(),
        1,
        "an owned annotation holds one element, at {:?}",
        node.text_range()
    );
    assert!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .all(|token| token.text().trim().is_empty()),
        "a terminal of the annotation's own, at {:?}",
        node.text_range()
    );
    assert_eq!(
        annotation.element(),
        kids.first().cloned(),
        "element() is not this node's one child, at {:?}",
        node.text_range()
    );

    // (c) the element is one of the four alternatives. The fourth is a MetadataUsage in
    // `SysML`, by deviation AnnotatingElement (follow_xtext), and the clause's own
    // MetadataFeature in `KerML`. Never an Error: `owned_annotation` is reached only where
    // `at_annotating_element` holds (`crates/sv2-syntax/src/parser/annotation.rs`).
    assert!(
        kids.iter().all(|kid| matches!(
            kid.kind(),
            SyntaxKind::Comment
                | SyntaxKind::Documentation
                | SyntaxKind::TextualRepresentation
                | SyntaxKind::MetadataUsage
                | SyntaxKind::MetadataFeature
        )),
        "an owned annotation's element is not an AnnotatingElement, at {:?}: {:?}",
        node.text_range(),
        kids.iter().map(SyntaxNode::kind).collect::<Vec<_>>()
    );

    // (d) idempotent.
    assert_eq!(
        annotation.element(),
        annotation.element(),
        "element() disagreed with itself between two calls on the same node"
    );
}

/// What `OccurrenceDefinitionPrefix` must satisfy at every node, whatever the tree. The
/// basic prefix and the empty multiplicity are typed; the extension keywords are raw
/// (`DefinitionExtensionKeyword` has no view yet); `individual` is read as a bool.
fn assert_occurrence_definition_prefix_accessor(node: &SyntaxNode) {
    let is_prefix = node.kind() == SyntaxKind::OccurrenceDefinitionPrefix;
    let cast = OccurrenceDefinitionPrefix::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_prefix,
        "OccurrenceDefinitionPrefix::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(prefix) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        prefix.syntax(),
        node,
        "OccurrenceDefinitionPrefix::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the slots, in the production's order.
    assert_occurrence_definition_prefix_order(node);

    // (c) and (d).
    assert_occurrence_definition_prefix_slots(node, &prefix);
}

/// The slot accessors of an `OccurrenceDefinitionPrefix`, against its children: (c) the
/// differential and (d) the invariants the production states between the slots.
fn assert_occurrence_definition_prefix_slots(
    node: &SyntaxNode,
    prefix: &OccurrenceDefinitionPrefix,
) {
    // (c) the differential, each slot against the children of its kind, unfiltered.
    assert_eq!(
        (
            prefix.basic_prefix().map(|basic| basic.syntax().clone()),
            prefix
                .multiplicity()
                .map(|multiplicity| multiplicity.syntax().clone()),
            prefix.extension_keywords().collect::<Vec<_>>(),
        ),
        (
            children_of_kind(node, SyntaxKind::BasicDefinitionPrefix)
                .first()
                .cloned(),
            children_of_kind(node, SyntaxKind::EmptyMultiplicityMember)
                .first()
                .cloned(),
            children_of_kind(node, SyntaxKind::DefinitionExtensionKeyword),
        ),
        "a slot accessor disagrees with the node's children, at {:?}",
        node.text_range()
    );
    assert_eq!(
        prefix.is_individual(),
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .any(|token| token.kind() == SyntaxKind::KwIndividual),
        "is_individual() disagrees with the node's own tokens, at {:?}",
        node.text_range()
    );

    // Nothing beneath a slot is itself a slot: a `BasicDefinitionPrefix` is one keyword,
    // an `EmptyMultiplicityMember` holds an empty multiplicity, and a
    // `DefinitionExtensionKeyword` holds a `#` and a qualified name (`SysML` 8.2.2.6.1,
    // 8.2.2.9.1). Asserted because it is what makes every accessor here reading
    // descendants rather than children an equivalent mutation.
    assert!(
        node.children()
            .all(|slot| slot.descendants().skip(1).all(|below| !matches!(
                below.kind(),
                SyntaxKind::BasicDefinitionPrefix
                    | SyntaxKind::EmptyMultiplicityMember
                    | SyntaxKind::DefinitionExtensionKeyword
            ))),
        "a prefix slot nested inside another slot, at {:?}",
        node.text_range()
    );

    // (d) `isIndividual ?= 'individual' ownedRelationship += EmptyMultiplicityMember` is one
    // group: the flag and the multiplicity come together or not at all (`SysML` 8.2.2.9.1).
    // And the node is zero width exactly when no slot is written.
    assert_eq!(
        prefix.is_individual(),
        prefix.multiplicity().is_some(),
        "`individual` without its empty multiplicity, or the reverse, at {:?}",
        node.text_range()
    );
    assert_eq!(
        node.text_range().is_empty(),
        prefix.basic_prefix().is_none()
            && !prefix.is_individual()
            && prefix.extension_keywords().next().is_none(),
        "a prefix is zero width exactly when every slot is empty, at {:?}",
        node.text_range()
    );
}

/// The non-trivia elements of an `OccurrenceDefinitionPrefix`, against
/// `BasicDefinitionPrefix? ( 'individual' EmptyMultiplicityMember )?
/// DefinitionExtensionKeyword*`: each element may only follow those the production
/// puts before it.
fn assert_occurrence_definition_prefix_order(node: &SyntaxNode) {
    // The production's positions: 0 start, 1 after the basic prefix, 2 after
    // `individual`, 3 after its multiplicity, 4 among the extension keywords.
    let mut position = 0;
    let mut misplaced = None;
    for element in node.children_with_tokens() {
        if element
            .as_token()
            .is_some_and(|token| token.text().trim().is_empty())
        {
            continue;
        }
        position = match (position, element.kind()) {
            (0, SyntaxKind::BasicDefinitionPrefix) => 1,
            (0 | 1, SyntaxKind::KwIndividual) => 2,
            (2, SyntaxKind::EmptyMultiplicityMember) => 3,
            (0 | 1 | 3 | 4, SyntaxKind::DefinitionExtensionKeyword) => 4,
            (at, kind) => {
                misplaced = misplaced.or(Some((at, kind)));
                at
            }
        };
    }
    assert_eq!(
        misplaced,
        None,
        "an element out of the production's order (position, kind), at {:?}",
        node.text_range()
    );
    assert_ne!(
        position,
        2,
        "`individual` without the EmptyMultiplicityMember after it, at {:?}",
        node.text_range()
    );
}

/// What `BasicDefinitionPrefix` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.6.1). Both slots are the node's own tokens.
#[expect(
    clippy::panic,
    reason = "test support only: a shape the production does not admit is the sweep failing"
)]
fn assert_basic_definition_prefix_accessor(node: &SyntaxNode) {
    let cast = BasicDefinitionPrefix::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        node.kind() == SyntaxKind::BasicDefinitionPrefix,
        "BasicDefinitionPrefix::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(prefix) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        prefix.syntax(),
        node,
        "BasicDefinitionPrefix::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape: `isAbstract ?= 'abstract' | isVariation ?= 'variation'` is one
    // keyword, and the node holds that keyword and nothing else, no child node and no
    // second token. This is what makes reading descendant tokens, or the last of a kind,
    // an equivalent mutation of the view's token reads.
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let keyword = match elements.as_slice() {
        [SyntaxElement::Token(token)]
            if matches!(
                token.kind(),
                SyntaxKind::KwAbstract | SyntaxKind::KwVariation
            ) =>
        {
            token.clone()
        }
        _ => panic!(
            "a basic definition prefix is one `abstract` or `variation`, at {:?}: {:?}",
            node.text_range(),
            elements.iter().map(SyntaxElement::kind).collect::<Vec<_>>()
        ),
    };

    // (c) the differential: the keyword written answers its own accessor and the other
    // answers nothing.
    let is_abstract = keyword.kind() == SyntaxKind::KwAbstract;
    let read = || (prefix.abstract_keyword(), prefix.variation_keyword());
    assert_eq!(
        read(),
        if is_abstract {
            (Some(keyword.clone()), None)
        } else {
            (None, Some(keyword.clone()))
        },
        "a BasicDefinitionPrefix accessor disagrees with the keyword written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a BasicDefinitionPrefix accessor disagreed with itself between two calls"
    );
}

/// What `EmptyMultiplicityMember` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.9.1). Its one child, the `EmptyMultiplicity`, is raw, having no view.
fn assert_empty_multiplicity_member_accessor(node: &SyntaxNode) {
    let cast = EmptyMultiplicityMember::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        node.kind() == SyntaxKind::EmptyMultiplicityMember,
        "EmptyMultiplicityMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(member) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        member.syntax(),
        node,
        "EmptyMultiplicityMember::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape: `ownedRelatedElement += EmptyMultiplicity` and `EmptyMultiplicity =
    // { }`, so the membership holds exactly one element, an `EmptyMultiplicity` holding
    // nothing, and neither writes a byte. This is what makes taking the last child, or
    // reading descendants, an equivalent mutation of `empty_multiplicity()`.
    let elements: Vec<SyntaxElement> = node.children_with_tokens().collect();
    let only = match elements.as_slice() {
        [SyntaxElement::Node(only)] if only.kind() == SyntaxKind::EmptyMultiplicity => {
            Some(only.clone())
        }
        _ => None,
    };
    assert!(
        only.as_ref()
            .is_some_and(|only| only.children_with_tokens().next().is_none())
            && node.text_range().is_empty(),
        "an EmptyMultiplicityMember is one empty EmptyMultiplicity and no text, at {:?}: {:?}",
        node.text_range(),
        elements.iter().map(SyntaxElement::kind).collect::<Vec<_>>()
    );

    // Where it is built: after `individual`, in an `OccurrenceDefinitionPrefix` or an
    // `IndividualDefinition` (8.2.2.9.1), and nowhere else. Read from the parent, never the
    // range: the node is zero width.
    assert!(
        node.parent().is_some_and(|parent| matches!(
            parent.kind(),
            SyntaxKind::OccurrenceDefinitionPrefix | SyntaxKind::IndividualDefinition
        )),
        "an EmptyMultiplicityMember outside an individual's prefix or definition, at {:?}",
        node.text_range()
    );

    // (c) the differential, and (d) idempotent.
    assert_eq!(
        member.empty_multiplicity(),
        only,
        "empty_multiplicity() disagrees with the membership's one child, at {:?}",
        node.text_range()
    );
    assert_eq!(
        member.empty_multiplicity(),
        member.empty_multiplicity(),
        "empty_multiplicity() disagreed with itself between two calls"
    );
}

/// What `DefinitionPrefix` must satisfy at every node, whatever the tree. The basic prefix
/// is typed; the extension keywords are raw (`DefinitionExtensionKeyword` has no view yet).
fn assert_definition_prefix_accessor(node: &SyntaxNode) {
    let is_prefix = node.kind() == SyntaxKind::DefinitionPrefix;
    let cast = DefinitionPrefix::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_prefix,
        "DefinitionPrefix::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(prefix) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        prefix.syntax(),
        node,
        "DefinitionPrefix::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape.
    assert_definition_prefix_shape(node);

    // (c) the differential, unfiltered, and zero width exactly when both slots are empty.
    assert_eq!(
        (
            prefix.basic_prefix().map(|basic| basic.syntax().clone()),
            prefix.extension_keywords().collect::<Vec<_>>()
        ),
        (
            children_of_kind(node, SyntaxKind::BasicDefinitionPrefix)
                .first()
                .cloned(),
            children_of_kind(node, SyntaxKind::DefinitionExtensionKeyword),
        ),
        "a slot accessor disagrees with the node's children, at {:?}",
        node.text_range()
    );
    assert_eq!(
        node.text_range().is_empty(),
        prefix.basic_prefix().is_none() && prefix.extension_keywords().next().is_none(),
        "a definition prefix is zero width exactly when both slots are empty, at {:?}",
        node.text_range()
    );
}

/// The shape of a `DefinitionPrefix`, whatever its accessors say.
fn assert_definition_prefix_shape(node: &SyntaxNode) {
    // (b) `BasicDefinitionPrefix? DefinitionExtensionKeyword*` (`SysML` 8.2.2.6.1): the
    // basic prefix first if at all, then only keywords, and no token of the node's own.
    // Nothing beneath a slot is a slot, which makes reading descendants equivalent.
    let kinds: Vec<SyntaxKind> = node.children().map(|child| child.kind()).collect();
    let keywords_from = usize::from(kinds.first() == Some(&SyntaxKind::BasicDefinitionPrefix));
    assert!(
        kinds
            .iter()
            .skip(keywords_from)
            .all(|kind| *kind == SyntaxKind::DefinitionExtensionKeyword),
        "a definition prefix's slots out of order, at {:?}: {kinds:?}",
        node.text_range()
    );
    assert!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .all(|token| token.text().trim().is_empty()),
        "a terminal of the definition prefix's own, at {:?}",
        node.text_range()
    );
    assert!(
        node.children()
            .all(|slot| slot.descendants().skip(1).all(|below| !matches!(
                below.kind(),
                SyntaxKind::BasicDefinitionPrefix | SyntaxKind::DefinitionExtensionKeyword
            ))),
        "a definition prefix slot nested inside another slot, at {:?}",
        node.text_range()
    );
}

/// What `DefinitionDeclaration` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.6.1). The identification is typed; the subclassification part is raw, having no
/// view.
fn assert_definition_declaration_accessor(node: &SyntaxNode) {
    let cast = DefinitionDeclaration::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        node.kind() == SyntaxKind::DefinitionDeclaration,
        "DefinitionDeclaration::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(declaration) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        declaration.syntax(),
        node,
        "DefinitionDeclaration::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape.
    let (identification, part) = definition_declaration_slots(node);

    // (c) the differential, and (d) idempotent.
    let read = || {
        (
            declaration
                .identification()
                .map(|identification| identification.syntax().clone()),
            declaration.subclassification_part(),
        )
    };
    assert_eq!(
        read(),
        (identification, part),
        "a DefinitionDeclaration accessor disagrees with the node's children, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a DefinitionDeclaration accessor disagreed with itself between two calls"
    );
}

/// A definition declaration's two slots, asserting the shape: `Identification
/// SubclassificationPart?` (`SysML` 8.2.2.6.1), the identification always built, and no
/// token of the node's own but trivia. That shape makes taking the last of a kind an
/// equivalent mutation of either accessor.
fn definition_declaration_slots(node: &SyntaxNode) -> (Option<SyntaxNode>, Option<SyntaxNode>) {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [SyntaxKind::Identification]
                | [
                    SyntaxKind::Identification,
                    SyntaxKind::SubclassificationPart
                ]
        ),
        "a definition declaration is an identification and an optional subclassification \
         part, at {:?}: {kinds:?}",
        node.text_range()
    );
    // The identification holds tokens only, an optional `<` NAME `>` and an optional NAME
    // (8.2.2.2), so nothing beneath it is a slot. This is what makes either accessor
    // reading descendants an equivalent mutation. Only the identification is scanned.
    let identification = elements
        .first()
        .and_then(|element| element.as_node().cloned());
    assert!(
        identification
            .as_ref()
            .is_some_and(|identification| identification.children().next().is_none()),
        "a definition declaration's identification holds a node, at {:?}",
        node.text_range()
    );
    let part = elements
        .get(1)
        .and_then(|element| element.as_node().cloned());
    (identification, part)
}

/// What `Definition` must satisfy at every node, whatever the tree. The declaration is
/// typed; the body is raw (`DefinitionBody` has no view yet).
fn assert_definition_accessor(node: &SyntaxNode) {
    let is_definition = node.kind() == SyntaxKind::Definition;
    let cast = Definition::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_definition,
        "Definition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(definition) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        definition.syntax(),
        node,
        "Definition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape.
    let kids = definition_children(node);

    // (c) the differential, and (d) idempotent.
    let read = || {
        (
            definition
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            definition.body(),
        )
    };
    assert_eq!(
        read(),
        (kids.first().cloned(), kids.get(1).cloned()),
        "declaration() or body() is not this node's child, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "declaration() or body() disagreed with itself between two calls on the same node"
    );
}

/// A definition's two children, asserting the shape `Definition` relies on.
fn definition_children(node: &SyntaxNode) -> Vec<SyntaxNode> {
    // `DefinitionDeclaration DefinitionBody` (`SysML` 8.2.2.6.1), both always built
    // (`definition`, `crates/sv2-syntax/src/parser/definition.rs`), in that order, and no
    // token of the node's own but trivia.
    let kids: Vec<SyntaxNode> = node.children().collect();
    assert_eq!(
        kids.iter().map(SyntaxNode::kind).collect::<Vec<_>>(),
        [
            SyntaxKind::DefinitionDeclaration,
            SyntaxKind::DefinitionBody
        ],
        "a definition holds its declaration and then its body, at {:?}",
        node.text_range()
    );
    assert!(
        node.children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .all(|token| token.text().trim().is_empty()),
        "a terminal of the definition's own, at {:?}",
        node.text_range()
    );

    // The declaration holds neither a declaration nor a body: it is an identification and
    // its specializations (`DefinitionDeclaration`, `SysML` 8.2.2.6.1). Asserted because it
    // is what makes declaration() and body() reading descendants an equivalent mutation:
    // in preorder, the first of either kind beneath this node is then its own child.
    assert!(
        kids.first().is_none_or(
            |declaration| declaration.descendants().skip(1).all(|below| {
                !matches!(
                    below.kind(),
                    SyntaxKind::DefinitionDeclaration | SyntaxKind::DefinitionBody
                )
            })
        ),
        "a declaration or body inside a definition's declaration, at {:?}",
        node.text_range()
    );
    kids
}

/// What `PartDefinition` must satisfy at every node, whatever the tree.
fn assert_part_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::PART);
}

/// What `AttributeDefinition` must satisfy at every node, whatever the tree.
fn assert_attribute_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::ATTRIBUTE);
}

/// What `OccurrenceDefinition` must satisfy at every node, whatever the tree.
fn assert_occurrence_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::OCCURRENCE);
}

/// What `ItemDefinition` must satisfy at every node, whatever the tree.
fn assert_item_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::ITEM);
}

/// What `ConnectionDefinition` must satisfy at every node, whatever the tree.
fn assert_connection_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::CONNECTION);
}

/// What `FlowDefinition` must satisfy at every node, whatever the tree.
fn assert_flow_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::FLOW);
}

/// What `AllocationDefinition` must satisfy at every node, whatever the tree.
fn assert_allocation_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::ALLOCATION);
}

/// What `RenderingDefinition` must satisfy at every node, whatever the tree.
fn assert_rendering_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::RENDERING);
}

/// What `PortDefinition` must satisfy at every node, whatever the tree.
fn assert_port_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::PORT);
}

/// What `RequirementDefinition` must satisfy at every node, whatever the tree.
fn assert_requirement_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::REQUIREMENT);
}

/// What `ConcernDefinition` must satisfy at every node, whatever the tree.
fn assert_concern_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::CONCERN);
}

/// What `ViewDefinition` must satisfy at every node, whatever the tree.
fn assert_view_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::VIEW);
}

/// What `InterfaceDefinition` must satisfy at every node, whatever the tree.
fn assert_interface_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::INTERFACE);
}

/// What `ConjugatedPortDefinition` must satisfy at every node, whatever the tree.
///
/// Besides the cast contract and the differential, the node's whole shape, because its
/// view argues from it: `ConjugatedPortDefinition = ownedRelationship += PortConjugation`
/// and `PortConjugation = { }` (`SysML` 8.2.2.12), so the node's elements are exactly one
/// `PortConjugation` and no token, and the `PortConjugation` holds nothing. The first
/// makes `conjugation()` taking the last an equivalent mutation; the second makes its
/// searching descendants one. Both scan only the node and its one child.
///
/// And where it is built: `conjugated_port_definition_member`
/// (`crates/sv2-syntax/src/parser/connection.rs`) is the only builder, called only by
/// `port_definition`, so the node is always a `ConjugatedPortDefinitionMember`'s, inside a
/// `PortDefinition`. The view's docs say a conjugate is identified by its ancestors; this
/// is what makes that true.
fn assert_conjugated_port_definition_accessor(node: &SyntaxNode) {
    let view = ConjugatedPortDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ConjugatedPortDefinition,
        "ConjugatedPortDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ConjugatedPortDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements: Vec<SyntaxElement> = node.children_with_tokens().collect();
    assert_eq!(
        elements.iter().map(SyntaxElement::kind).collect::<Vec<_>>(),
        [SyntaxKind::PortConjugation],
        "a ConjugatedPortDefinition holds other than exactly one PortConjugation, at {:?}",
        node.text_range()
    );
    let Some(conjugation) = node.first_child() else {
        return;
    };
    assert_eq!(
        conjugation.children_with_tokens().count(),
        0,
        "a PortConjugation holds something, at {:?}",
        conjugation.text_range()
    );
    assert_eq!(
        view.conjugation(),
        Some(conjugation),
        "ConjugatedPortDefinition::conjugation disagrees with the node's one child, at {:?}",
        node.text_range()
    );
    let member = node.parent();
    assert_eq!(
        (
            member.as_ref().map(SyntaxNode::kind),
            member
                .and_then(|member| member.parent())
                .map(|port| port.kind()),
        ),
        (
            Some(SyntaxKind::ConjugatedPortDefinitionMember),
            Some(SyntaxKind::PortDefinition)
        ),
        "a ConjugatedPortDefinition outside a port definition's conjugate member, at {:?}",
        node.text_range()
    );
}

/// What `ConjugatedPortDefinitionMember` must satisfy at every node, whatever the tree.
///
/// Besides the cast contract and the differential, the member's shape:
/// `ConjugatedPortDefinitionMember : OwningMembership = ownedRelatedElement +=
/// ConjugatedPortDefinition` (`SysML` 8.2.2.12), so its elements are exactly one
/// `ConjugatedPortDefinition` and no token. That makes `conjugated_port_definition()`
/// taking the last, or the first child whatever its kind, an equivalent mutation. And its
/// place: `port_definition` (`crates/sv2-syntax/src/parser/connection.rs`) builds it last
/// and is its only builder, so it is a `PortDefinition`'s last child, which is what lets
/// the view's docs say its owner is its parent.
fn assert_conjugated_port_definition_member_accessor(node: &SyntaxNode) {
    let view = ConjugatedPortDefinitionMember::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ConjugatedPortDefinitionMember,
        "ConjugatedPortDefinitionMember::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ConjugatedPortDefinitionMember::syntax did not return the node it was cast from, \
         at {:?}",
        node.text_range()
    );
    assert_eq!(
        node.children_with_tokens()
            .map(|element| element.kind())
            .collect::<Vec<_>>(),
        [SyntaxKind::ConjugatedPortDefinition],
        "a ConjugatedPortDefinitionMember holds other than exactly one \
         ConjugatedPortDefinition, at {:?}",
        node.text_range()
    );
    assert_eq!(
        view.conjugated_port_definition()
            .map(|conjugate| conjugate.syntax().clone()),
        node.first_child(),
        "ConjugatedPortDefinitionMember::conjugated_port_definition disagrees with the \
         member's one child, at {:?}",
        node.text_range()
    );
    let parent = node.parent();
    assert_eq!(
        (
            parent.as_ref().map(SyntaxNode::kind),
            parent.and_then(|port| port.last_child()).as_ref(),
        ),
        (Some(SyntaxKind::PortDefinition), Some(node)),
        "a ConjugatedPortDefinitionMember that is not a port definition's last child, at {:?}",
        node.text_range()
    );
}

/// What `ConditionalExpression`'s accessors answer, or what its elements say they should.
#[derive(Debug, PartialEq)]
struct ConditionalShape {
    if_keyword: Option<SyntaxToken>,
    condition: Option<SyntaxNode>,
    question: Option<SyntaxToken>,
    then_branch: Option<SyntaxNode>,
    else_keyword: Option<SyntaxToken>,
    else_branch: Option<SyntaxNode>,
    result: Option<SyntaxNode>,
}

/// The elements of a `ConditionalExpression`, asserted to be exactly the production's:
///
/// ```text
/// 'if' ArgumentMember '?' ArgumentExpressionMember 'else' ArgumentExpressionMember
/// EmptyResultMember
/// ```
///
/// `KerML` 8.2.5.8.1, in that order, with `?` and `else` allowed to be missing:
/// `conditional_expression` (`crates/sv2-syntax/src/parser/expression.rs`) `expect`s both
/// and leaves a missing one out, but builds every member whatever follows, and is begun only
/// on `if`. Nothing else but trivia. One of each, and two branches, is what makes `child`
/// and `token` taking the last an equivalent mutation.
fn conditional_expression_shape(node: &SyntaxNode) -> Option<ConditionalShape> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let mut rest = elements.as_slice();
    let mut take = |kind: SyntaxKind| match rest.split_first() {
        Some((first, after)) if first.kind() == kind => {
            rest = after;
            Some(first.clone())
        }
        _ => None,
    };
    let if_keyword = take(SyntaxKind::KwIf)?.into_token();
    let condition = take(SyntaxKind::ArgumentMember)?.into_node();
    let question = take(SyntaxKind::Question).and_then(SyntaxElement::into_token);
    let then_branch = take(SyntaxKind::ArgumentExpressionMember)?.into_node();
    let else_keyword = take(SyntaxKind::KwElse).and_then(SyntaxElement::into_token);
    let else_branch = take(SyntaxKind::ArgumentExpressionMember)?.into_node();
    let result = take(SyntaxKind::EmptyResultMember)?.into_node();
    rest.is_empty().then_some(ConditionalShape {
        if_keyword,
        condition,
        question,
        then_branch,
        else_keyword,
        else_branch,
        result,
    })
}

/// What `ConditionalExpression` must satisfy at every node, whatever the tree: the cast
/// contract, and the differential against the node's own elements, which the shape above
/// also asserts are exactly the production's. The members are raw (no views yet); the
/// keywords and `?` are the node's own tokens.
fn assert_conditional_expression_accessor(node: &SyntaxNode) {
    let view = ConditionalExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ConditionalExpression,
        "ConditionalExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ConditionalExpression::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let expected = conditional_expression_shape(node);
    assert!(
        expected.is_some(),
        "a ConditionalExpression's elements are not the production's, at {:?}: {:?}",
        node.text_range(),
        node.children_with_tokens()
            .map(|element| element.kind())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        Some(ConditionalShape {
            if_keyword: view.if_keyword(),
            condition: view.condition(),
            question: view.question_token(),
            then_branch: view.then_branch(),
            else_keyword: view.else_keyword(),
            else_branch: view.else_branch(),
            result: view.result(),
        }),
        expected,
        "a ConditionalExpression accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// A `ConditionalBinaryOperatorExpression`'s non-trivia elements, asserted to be exactly
/// `ArgumentMember ConditionalBinaryOperator ArgumentExpressionMember EmptyResultMember`.
fn conditional_binary_elements(node: &SyntaxNode) -> Vec<SyntaxElement> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    let operator = kinds.get(1).copied();
    assert!(
        matches!(
            operator,
            Some(
                SyntaxKind::QuestionQuestion
                    | SyntaxKind::KwOr
                    | SyntaxKind::KwAnd
                    | SyntaxKind::KwImplies
            )
        ) && operator.map(|operator| {
            vec![
                SyntaxKind::ArgumentMember,
                operator,
                SyntaxKind::ArgumentExpressionMember,
                SyntaxKind::EmptyResultMember,
            ]
        }) == Some(kinds.clone()),
        "a ConditionalBinaryOperatorExpression's elements are not the production's, at {:?}: \
         {kinds:?}",
        node.text_range()
    );
    elements
}

/// What `ConditionalBinaryOperatorExpression` must satisfy at every node, whatever the
/// tree: the cast contract, and the differential against the node's own elements, which
/// are asserted to be exactly the production's:
///
/// ```text
/// ArgumentMember ConditionalBinaryOperator ArgumentExpressionMember EmptyResultMember
/// ConditionalBinaryOperator = '??' | 'or' | 'and' | 'implies'
/// ```
///
/// `KerML` 8.2.5.8.1, in that order, nothing else but trivia: `infix_tail`
/// (`crates/sv2-syntax/src/parser/expression.rs`) opens the node only on the operator,
/// around a left operand already read, and builds the right operand's member and the
/// result whatever follows. One of each is what makes `child` taking the last, and
/// `operator` taking the last own token, equivalent mutations. The members are raw (no
/// views yet); the operator is the node's own token.
fn assert_conditional_binary_operator_expression_accessor(node: &SyntaxNode) {
    let view = ConditionalBinaryOperatorExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ConditionalBinaryOperatorExpression,
        "ConditionalBinaryOperatorExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ConditionalBinaryOperatorExpression::syntax did not return the node it was cast \
         from, at {:?}",
        node.text_range()
    );
    let elements = conditional_binary_elements(node);
    let node_at = |at: usize| {
        elements
            .get(at)
            .and_then(|element| element.as_node().cloned())
    };
    assert_eq!(
        (
            view.left_operand(),
            view.operator(),
            view.right_operand(),
            view.result(),
        ),
        (
            node_at(0),
            elements
                .get(1)
                .and_then(|element| element.as_token().cloned()),
            node_at(2),
            node_at(3),
        ),
        "a ConditionalBinaryOperatorExpression accessor disagrees with the node's own \
         elements, at {:?}",
        node.text_range()
    );
}

/// The token kinds of `BinaryOperator` (`KerML` 8.2.5.8.1), one per spelling.
const BINARY_OPERATORS: [SyntaxKind; 19] = [
    SyntaxKind::Pipe,
    SyntaxKind::Amp,
    SyntaxKind::KwXor,
    SyntaxKind::DotDot,
    SyntaxKind::EqEq,
    SyntaxKind::BangEq,
    SyntaxKind::EqEqEq,
    SyntaxKind::BangEqEq,
    SyntaxKind::Lt,
    SyntaxKind::Gt,
    SyntaxKind::LtEq,
    SyntaxKind::GtEq,
    SyntaxKind::Plus,
    SyntaxKind::Minus,
    SyntaxKind::Star,
    SyntaxKind::Slash,
    SyntaxKind::Percent,
    SyntaxKind::Caret,
    SyntaxKind::StarStar,
];

/// A `BinaryOperatorExpression`'s non-trivia elements, asserted to be exactly
/// `ArgumentMember BinaryOperator ArgumentMember EmptyResultMember` (`KerML` 8.2.5.8.1):
/// `infix_tail` (`crates/sv2-syntax/src/parser/expression.rs`) opens the node only on the
/// operator, around a left operand already read, and builds the right operand's member and
/// the result whatever follows. Exactly two operands and one of the rest is what makes the
/// right operand taking the last, `result` taking the last, and `operator` taking the last
/// own token, equivalent mutations.
fn binary_operator_elements(node: &SyntaxNode) -> Vec<SyntaxElement> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    let operator = kinds.get(1).copied();
    assert!(
        operator.is_some_and(|operator| BINARY_OPERATORS.contains(&operator))
            && operator.map(|operator| {
                vec![
                    SyntaxKind::ArgumentMember,
                    operator,
                    SyntaxKind::ArgumentMember,
                    SyntaxKind::EmptyResultMember,
                ]
            }) == Some(kinds.clone()),
        "a BinaryOperatorExpression's elements are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    elements
}

/// What `BinaryOperatorExpression` must satisfy at every node, whatever the tree: the cast
/// contract, and the differential against the node's own elements, whose shape
/// [`binary_operator_elements`] asserts. The members are raw (no views yet); the operator is
/// the node's own token.
fn assert_binary_operator_expression_accessor(node: &SyntaxNode) {
    let view = BinaryOperatorExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::BinaryOperatorExpression,
        "BinaryOperatorExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "BinaryOperatorExpression::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements = binary_operator_elements(node);
    let node_at = |at: usize| {
        elements
            .get(at)
            .and_then(|element| element.as_node().cloned())
    };
    assert_eq!(
        (
            view.left_operand(),
            view.operator(),
            view.right_operand(),
            view.result(),
        ),
        (
            node_at(0),
            elements
                .get(1)
                .and_then(|element| element.as_token().cloned()),
            node_at(2),
            node_at(3),
        ),
        "a BinaryOperatorExpression accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// The token kinds of `UnaryOperator` (`KerML` 8.2.5.8.1), one per spelling.
const UNARY_OPERATORS: [SyntaxKind; 4] = [
    SyntaxKind::Plus,
    SyntaxKind::Minus,
    SyntaxKind::Tilde,
    SyntaxKind::KwNot,
];

/// A `UnaryOperatorExpression`'s non-trivia elements, asserted to be exactly
/// `UnaryOperator ArgumentMember EmptyResultMember` (`KerML` 8.2.5.8.1):
/// `unary_operator_expression` (`crates/sv2-syntax/src/parser/expression.rs`) is entered
/// only on the operator and builds both members whatever follows. One of each is what
/// makes `operand`, `result` and `operator` taking the last equivalent mutations, and the
/// operator standing first is what makes `operator` searching descendant tokens one.
fn unary_operator_elements(node: &SyntaxNode) -> Vec<SyntaxElement> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    let operator = kinds.first().copied();
    assert!(
        operator.is_some_and(|operator| UNARY_OPERATORS.contains(&operator))
            && operator.map(|operator| {
                vec![
                    operator,
                    SyntaxKind::ArgumentMember,
                    SyntaxKind::EmptyResultMember,
                ]
            }) == Some(kinds.clone()),
        "a UnaryOperatorExpression's elements are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    elements
}

/// What `UnaryOperatorExpression` must satisfy at every node, whatever the tree: the cast
/// contract, and the differential against the node's own elements, whose shape
/// [`unary_operator_elements`] asserts. The members are raw (no views yet); the operator is
/// the node's own token.
fn assert_unary_operator_expression_accessor(node: &SyntaxNode) {
    let view = UnaryOperatorExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::UnaryOperatorExpression,
        "UnaryOperatorExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "UnaryOperatorExpression::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements = unary_operator_elements(node);
    let node_at = |at: usize| {
        elements
            .get(at)
            .and_then(|element| element.as_node().cloned())
    };
    assert_eq!(
        (view.operator(), view.operand(), view.result()),
        (
            elements
                .first()
                .and_then(|element| element.as_token().cloned()),
            node_at(1),
            node_at(2),
        ),
        "a UnaryOperatorExpression accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    assert!(
        result_holds_only_an_empty_feature(view.result()),
        "a UnaryOperatorExpression's result holds more than an EmptyFeature, at {:?}",
        node.text_range()
    );
}

/// Whether an operator expression's result slot holds an `EmptyFeature` and nothing else:
/// `EmptyResultMember = ownedRelatedElement += EmptyFeature`, `EmptyFeature = { }`
/// (`KerML` 8.2.5.8.1). With the result the node's last element, as each caller's shape
/// asserts, nothing after it in preorder is a member of any kind, which is what makes an
/// accessor taking the LAST descendant of its kind (the result's, and for
/// `ClassificationExpression` the type member's) an equivalent mutation. Only the slot is
/// scanned.
fn result_holds_only_an_empty_feature(result: Option<SyntaxNode>) -> bool {
    result.is_none_or(|result| {
        result
            .descendants()
            .skip(1)
            .all(|inner| inner.kind() == SyntaxKind::EmptyFeature)
    })
}

/// The type member a classification operator owns (`KerML` 8.2.5.8.1): a
/// `TypeReferenceMember` after a `ClassificationTestOperator` (`istype`, `hastype`, `@`),
/// a `TypeResultMember` after the `CastOperator` (`as`). `None` for anything else.
fn classification_type_member(operator: SyntaxKind) -> Option<SyntaxKind> {
    match operator {
        SyntaxKind::KwIstype | SyntaxKind::KwHastype | SyntaxKind::At => {
            Some(SyntaxKind::TypeReferenceMember)
        }
        SyntaxKind::KwAs => Some(SyntaxKind::TypeResultMember),
        _ => None,
    }
}

/// A `ClassificationExpression`'s non-trivia elements, asserted to be exactly
/// `ArgumentMember? Operator TypeMember EmptyResultMember` (`KerML` 8.2.5.8.1), the type
/// member the one the operator names ([`classification_type_member`]). Both builders in
/// `crates/sv2-syntax/src/parser/expression.rs` open the node on the operator and build the
/// type member and the result whatever follows. At most one of each is what makes every
/// accessor taking the last an equivalent mutation.
fn classification_elements(node: &SyntaxNode) -> Vec<SyntaxElement> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    let head = usize::from(kinds.first() == Some(&SyntaxKind::ArgumentMember));
    let expected = kinds.get(head).and_then(|&operator| {
        classification_type_member(operator).map(|member| {
            let mut expected = kinds.get(..head).unwrap_or_default().to_vec();
            expected.extend([operator, member, SyntaxKind::EmptyResultMember]);
            expected
        })
    });
    assert_eq!(
        expected.as_ref(),
        Some(&kinds),
        "a ClassificationExpression's elements are not the production's, at {:?}",
        node.text_range()
    );
    elements
}

/// What `ClassificationExpression` must satisfy at every node, whatever the tree: the cast
/// contract, and the differential against the node's own elements, whose shape
/// [`classification_elements`] asserts. The members are raw (no views yet); the operator is
/// the node's own token.
fn assert_classification_expression_accessor(node: &SyntaxNode) {
    let view = ClassificationExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ClassificationExpression,
        "ClassificationExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ClassificationExpression::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements = classification_elements(node);
    let (operand, rest) = match elements.split_first() {
        Some((first, rest)) if first.kind() == SyntaxKind::ArgumentMember => {
            (first.as_node().cloned(), rest)
        }
        _ => (None, elements.as_slice()),
    };
    let node_at = |at: usize| rest.get(at).and_then(|element| element.as_node().cloned());
    assert_eq!(
        (
            view.operand(),
            view.operator(),
            view.type_member(),
            view.result(),
        ),
        (
            operand,
            rest.first().and_then(|element| element.as_token().cloned()),
            node_at(1),
            node_at(2),
        ),
        "a ClassificationExpression accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    assert!(
        result_holds_only_an_empty_feature(view.result()),
        "a ClassificationExpression's result holds more than an EmptyFeature, at {:?}",
        node.text_range()
    );
    // With the result's fact above, no member of any kind stands below the operator, which
    // is what makes `operand` taking the FIRST descendant `ArgumentMember` (when none is
    // written) and `type_member` taking the LAST descendant type member equivalent
    // mutations.
    assert!(
        type_member_holds_only_a_type_reference(view.type_member()),
        "a ClassificationExpression's type member holds more than a type reference, at {:?}",
        node.text_range()
    );
}

/// Whether a type member holds the type reference chain and nothing else:
/// `TypeReferenceMember` and `TypeResultMember` = `ownedMemberFeature = TypeReference`,
/// `TypeReference = ownedRelationship += ReferenceTyping`, `ReferenceTyping = type =
/// [QualifiedName]` (`KerML` 8.2.5.8.1). Only the slot is scanned.
fn type_member_holds_only_a_type_reference(member: Option<SyntaxNode>) -> bool {
    member.is_none_or(|member| {
        member.descendants().skip(1).all(|inner| {
            matches!(
                inner.kind(),
                SyntaxKind::TypeReference | SyntaxKind::ReferenceTyping | SyntaxKind::QualifiedName
            )
        })
    })
}

/// The type member a metaclassification operator owns (`KerML` 8.2.5.8.1): a
/// `TypeReferenceMember` after the `MetaclassificationTestOperator` (`@@`), a
/// `TypeResultMember` after the `MetaCastOperator` (`meta`). `None` for anything else.
fn metaclassification_type_member(operator: SyntaxKind) -> Option<SyntaxKind> {
    match operator {
        SyntaxKind::AtAt => Some(SyntaxKind::TypeReferenceMember),
        SyntaxKind::KwMeta => Some(SyntaxKind::TypeResultMember),
        _ => None,
    }
}

/// A `MetaclassificationExpression`'s non-trivia elements, asserted to be exactly
/// `MetadataArgumentMember Operator TypeMember EmptyResultMember` (`KerML` 8.2.5.8.1), the
/// type member the one the operator names ([`metaclassification_type_member`]).
/// `metaclassification_expression` (`crates/sv2-syntax/src/parser/expression.rs`) builds
/// every part whatever follows. One of each is what makes every accessor taking the last an
/// equivalent mutation.
fn metaclassification_elements(node: &SyntaxNode) -> Vec<SyntaxElement> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    let expected = kinds.get(1).and_then(|&operator| {
        metaclassification_type_member(operator).map(|member| {
            vec![
                SyntaxKind::MetadataArgumentMember,
                operator,
                member,
                SyntaxKind::EmptyResultMember,
            ]
        })
    });
    assert_eq!(
        expected.as_ref(),
        Some(&kinds),
        "a MetaclassificationExpression's elements are not the production's, at {:?}",
        node.text_range()
    );
    elements
}

/// What `MetaclassificationExpression` must satisfy at every node, whatever the tree: the
/// cast contract, the differential against the node's own elements, whose shape
/// [`metaclassification_elements`] asserts, and the three slot facts that make searching
/// descendants equivalent for every member accessor. The members are raw (no views yet);
/// the operator is the node's own token.
fn assert_metaclassification_expression_accessor(node: &SyntaxNode) {
    let view = MetaclassificationExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::MetaclassificationExpression,
        "MetaclassificationExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "MetaclassificationExpression::syntax did not return the node it was cast from, at \
         {:?}",
        node.text_range()
    );
    let elements = metaclassification_elements(node);
    let node_at = |at: usize| {
        elements
            .get(at)
            .and_then(|element| element.as_node().cloned())
    };
    assert_eq!(
        (
            view.operand(),
            view.operator(),
            view.type_member(),
            view.result(),
        ),
        (
            node_at(0),
            elements
                .get(1)
                .and_then(|element| element.as_token().cloned()),
            node_at(2),
            node_at(3),
        ),
        "a MetaclassificationExpression accessor disagrees with the node's own elements, at \
         {:?}",
        node.text_range()
    );
    // `MetadataArgumentMember = ownedRelatedElement += MetadataArgument`, reaching
    // `ElementReferenceMember = memberElement = [QualifiedName]` through `MetadataValue` and
    // `MetadataReference` (`KerML` 8.2.5.8.1; `ElementReferenceMember` 8.2.5.8.3): the
    // operand slot holds that chain and nothing else. With the type and result facts, no
    // slot holds a member, which is what makes every member accessor searching
    // descendants, first or last, an equivalent mutation.
    assert!(
        view.operand()
            .is_none_or(|operand| operand.descendants().skip(1).all(|inner| {
                matches!(
                    inner.kind(),
                    SyntaxKind::MetadataArgument
                        | SyntaxKind::MetadataValue
                        | SyntaxKind::MetadataReference
                        | SyntaxKind::ElementReferenceMember
                        | SyntaxKind::QualifiedName
                )
            }))
            && type_member_holds_only_a_type_reference(view.type_member())
            && result_holds_only_an_empty_feature(view.result()),
        "a MetaclassificationExpression's slot holds more than the clause gives it, at {:?}",
        node.text_range()
    );
}

/// What `ExtentExpression` must satisfy at every node, whatever the tree: the cast
/// contract; the exact shape `'all' TypeReferenceMember` (`KerML` 8.2.5.8.1), which
/// `extent_expression` (`crates/sv2-syntax/src/parser/expression.rs`) builds whatever
/// follows `all`, with no `EmptyResultMember`; the differential against those elements;
/// and the type slot's fact. One of each is what makes both accessors taking the last an
/// equivalent mutation, the operator standing first makes `operator` searching descendant
/// tokens one, and the slot fact makes `type_member` searching descendants one.
fn assert_extent_expression_accessor(node: &SyntaxNode) {
    let view = ExtentExpression::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ExtentExpression,
        "ExtentExpression::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ExtentExpression::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    assert_eq!(
        elements.iter().map(SyntaxElement::kind).collect::<Vec<_>>(),
        [SyntaxKind::KwAll, SyntaxKind::TypeReferenceMember],
        "an ExtentExpression's elements are not the production's, at {:?}",
        node.text_range()
    );
    assert_eq!(
        (view.operator(), view.type_member()),
        (
            elements
                .first()
                .and_then(|element| element.as_token().cloned()),
            elements
                .get(1)
                .and_then(|element| element.as_node().cloned()),
        ),
        "an ExtentExpression accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    assert!(
        type_member_holds_only_a_type_reference(view.type_member()),
        "an ExtentExpression's type member holds more than a type reference, at {:?}",
        node.text_range()
    );
}

/// An `Identification`'s parts, re-derived by walking its tokens the way `identification`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) builds them: an optional `<`, then if one
/// was written an optional NAME and an optional `>`, then an optional NAME. Asserts every
/// token is consumed by that walk, which is the production's exact shape
/// (`Identification = ( '<' NAME '>' )? NAME?`, `KerML` 8.2.3.1), and that the node owns
/// no child node. Returned as `(lt, short_name, gt, name)`.
fn identification_parts(node: &SyntaxNode) -> [Option<SyntaxToken>; 4] {
    let is_name = |token: &SyntaxToken| {
        matches!(
            token.kind(),
            SyntaxKind::BasicName | SyntaxKind::UnrestrictedName
        )
    };
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let mut rest = tokens.iter().peekable();
    let mut take =
        |wanted: &dyn Fn(&SyntaxToken) -> bool| rest.next_if(|token| wanted(token)).cloned();
    let lt = take(&|token| token.kind() == SyntaxKind::Lt);
    let (short_name, gt) = if lt.is_some() {
        (
            take(&is_name),
            take(&|token| token.kind() == SyntaxKind::Gt),
        )
    } else {
        (None, None)
    };
    let name = take(&is_name);
    assert!(
        rest.next().is_none() && node.children().next().is_none(),
        "an Identification holds more than the production's tokens, at {:?}: {tokens:?}",
        node.text_range()
    );
    [lt, short_name, gt, name]
}

/// What `Identification` must satisfy at every node, whatever the tree: the cast contract,
/// and the differential against [`identification_parts`], which re-derives the parts by
/// the parser's own order rather than by the view's position rules.
fn assert_identification_accessor(node: &SyntaxNode) {
    let view = Identification::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::Identification,
        "Identification::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "Identification::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    assert_eq!(
        [
            view.lt_token(),
            view.short_name(),
            view.gt_token(),
            view.name()
        ],
        identification_parts(node),
        "an Identification accessor disagrees with the parser's order, at {:?}",
        node.text_range()
    );
}

/// What `PackageDeclaration` must satisfy at every node, whatever the tree: the cast
/// contract; the exact shape `'package' Identification` (`SysML` 8.2.2.5.1, `KerML`
/// 8.2.5.13), which `package_declaration` (`crates/sv2-syntax/src/parser/namespace.rs`)
/// builds whenever it is entered; and the differential against those elements. One of each
/// is what makes both accessors taking the last an equivalent mutation, and the keyword
/// standing first makes `package_keyword` searching descendant tokens one. `identification`
/// searching descendants is equivalent because an identification holds no node, which
/// `assert_identification_accessor` asserts.
fn assert_package_declaration_accessor(node: &SyntaxNode) {
    let view = PackageDeclaration::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::PackageDeclaration,
        "PackageDeclaration::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "PackageDeclaration::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    assert_eq!(
        elements.iter().map(SyntaxElement::kind).collect::<Vec<_>>(),
        [SyntaxKind::KwPackage, SyntaxKind::Identification],
        "a PackageDeclaration's elements are not the production's, at {:?}",
        node.text_range()
    );
    assert_eq!(
        (
            view.package_keyword(),
            view.identification()
                .map(|identification| identification.syntax().clone()),
        ),
        (
            elements
                .first()
                .and_then(|element| element.as_token().cloned()),
            elements
                .get(1)
                .and_then(|element| element.as_node().cloned()),
        ),
        "a PackageDeclaration accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// A `PackageBody`'s own `;`, `{` and `}`, each re-derived by its position in the node's
/// own tokens, which are asserted to be one of nothing (neither form written), `;`, `{`
/// (unclosed) or `{` `}` (`SysML` 8.2.2.5.1, `KerML` 8.2.5.13, with `package_body` in
/// `crates/sv2-syntax/src/parser/namespace.rs` for the two recovery shapes). At most one of
/// each is what makes the view's token helper taking the last an equivalent mutation.
fn package_body_tokens(node: &SyntaxNode) -> [Option<SyntaxToken>; 3] {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = tokens.iter().map(SyntaxToken::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon | SyntaxKind::LBrace]
                | [SyntaxKind::LBrace, SyntaxKind::RBrace]
        ),
        "a PackageBody's own tokens are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let at = |index: usize, kind: SyntaxKind| {
        tokens
            .get(index)
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    [
        at(0, SyntaxKind::Semicolon),
        at(0, SyntaxKind::LBrace),
        at(1, SyntaxKind::RBrace),
    ]
}

/// What `PackageBody` must satisfy at every node, whatever the tree: the cast contract;
/// the differential against [`package_body_tokens`], which asserts the token shape; that every member
/// stands after the `{` and before the `}`, and none in the `;` form; and that `members()`
/// is exactly the node's children, recovery `Error` nodes included (ADR-0002).
fn assert_package_body_accessor(node: &SyntaxNode) {
    let view = PackageBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::PackageBody,
        "PackageBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "PackageBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let [semicolon, l_brace, r_brace] = package_body_tokens(node);
    assert_eq!(
        (
            view.semicolon_token(),
            view.l_brace_token(),
            view.r_brace_token(),
            view.members().collect::<Vec<_>>(),
        ),
        (
            semicolon,
            l_brace,
            r_brace,
            node.children().collect::<Vec<_>>(),
        ),
        "a PackageBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    let members_inside = node.children().all(|member| {
        let range = member.text_range();
        view.l_brace_token()
            .is_some_and(|brace| brace.text_range().end() <= range.start())
            && view
                .r_brace_token()
                .is_none_or(|brace| range.end() <= brace.text_range().start())
    });
    assert!(
        members_inside,
        "a PackageBody member stands outside its braces, at {:?}",
        node.text_range()
    );
}

/// What `ViewpointDefinition` must satisfy at every node, whatever the tree.
fn assert_viewpoint_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::VIEWPOINT);
}

/// What `ConstraintDefinition` must satisfy at every node, whatever the tree.
fn assert_constraint_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::CONSTRAINT);
}

/// What `CalculationDefinition` must satisfy at every node, whatever the tree.
fn assert_calculation_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::CALCULATION);
}

/// What `ActionDefinition` must satisfy at every node, whatever the tree.
fn assert_action_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::ACTION);
}

/// What `AnalysisCaseDefinition` must satisfy at every node, whatever the tree.
fn assert_analysis_case_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::ANALYSIS_CASE);
}

/// What `VerificationCaseDefinition` must satisfy at every node, whatever the tree.
fn assert_verification_case_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::VERIFICATION_CASE);
}

/// What `UseCaseDefinition` must satisfy at every node, whatever the tree.
///
/// Written out rather than through [`assert_simple_definition`], whose `Production` names
/// one kind keyword: `UseCaseDefinition = OccurrenceDefinitionPrefix 'use' 'case' 'def'
/// DefinitionDeclaration CaseBody` (`SysML` 8.2.2.25) is the one definition in the family
/// whose kind is two. The prefix is typed (`OccurrenceDefinitionPrefix`); the declaration
/// and the body are raw; the three keywords are the node's own tokens.
fn assert_use_case_definition_accessor(node: &SyntaxNode) {
    let view = UseCaseDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::UseCaseDefinition,
        "UseCaseDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        view.syntax(),
        node,
        "UseCaseDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential against it.
    let shape = use_case_definition_shape(node);
    assert_eq!(
        (
            view.prefix().map(|prefix| prefix.syntax().clone()),
            view.use_keyword(),
            view.case_keyword(),
            view.def_keyword(),
            view.declaration()
                .map(|declaration| declaration.syntax().clone()),
            view.body().map(|body| body.syntax().clone()),
        ),
        (
            Some(shape.0),
            Some(shape.1),
            Some(shape.2),
            Some(shape.3),
            Some(shape.4),
            Some(shape.5),
        ),
        "a UseCaseDefinition accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// A use case definition's six elements, asserted to be exactly the production's, one of
/// each and in order: the prefix, `use`, `case`, `def`, the declaration and the body.
///
/// Asserting exactly one of each is what makes the views' `child` and `token` taking the
/// last match rather than the first an equivalent mutation.
#[expect(
    clippy::panic,
    reason = "test support only: a shape the production does not admit is the sweep failing"
)]
fn use_case_definition_shape(
    node: &SyntaxNode,
) -> (
    SyntaxNode,
    SyntaxToken,
    SyntaxToken,
    SyntaxToken,
    SyntaxNode,
    SyntaxNode,
) {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let [
        SyntaxElement::Node(prefix),
        SyntaxElement::Token(use_keyword),
        SyntaxElement::Token(case_keyword),
        SyntaxElement::Token(def_keyword),
        SyntaxElement::Node(declaration),
        SyntaxElement::Node(body),
    ] = elements.as_slice()
    else {
        panic!(
            "a UseCaseDefinition is not `OccurrenceDefinitionPrefix 'use' 'case' 'def' \
             DefinitionDeclaration CaseBody`, at {:?}: {elements:?}",
            node.text_range()
        );
    };
    assert_eq!(
        [
            prefix.kind(),
            use_keyword.kind(),
            case_keyword.kind(),
            def_keyword.kind(),
            declaration.kind(),
            body.kind(),
        ],
        [
            SyntaxKind::OccurrenceDefinitionPrefix,
            SyntaxKind::KwUse,
            SyntaxKind::KwCase,
            SyntaxKind::KwDef,
            SyntaxKind::DefinitionDeclaration,
            SyntaxKind::CaseBody,
        ],
        "a UseCaseDefinition's elements are not the production's, at {:?}",
        node.text_range()
    );
    assert_use_case_definition_slots(node, prefix, declaration);
    (
        prefix.clone(),
        use_keyword.clone(),
        case_keyword.clone(),
        def_keyword.clone(),
        declaration.clone(),
        body.clone(),
    )
}

/// The two grammar facts the use case views' equivalent mutations rest on, scanning only
/// the prefix and the declaration, never the body.
fn assert_use_case_definition_slots(
    node: &SyntaxNode,
    prefix: &SyntaxNode,
    declaration: &SyntaxNode,
) {
    // The prefix holds no keyword of the node's and neither the declaration nor the body:
    // it is `abstract` or `variation`, `individual`, and `#` keywords naming metadata
    // (`OccurrenceDefinitionPrefix`, `SysML` 8.2.2.9.1). Asserted because it is what makes
    // `prefix()`, the keyword accessors and `child` reading descendants equivalent
    // mutations: the prefix is the only element before them in preorder, and the body,
    // which may nest another use case definition, comes after them.
    let own = [
        SyntaxKind::KwUse,
        SyntaxKind::KwCase,
        SyntaxKind::KwDef,
        SyntaxKind::OccurrenceDefinitionPrefix,
        SyntaxKind::DefinitionDeclaration,
        SyntaxKind::CaseBody,
    ];
    assert!(
        prefix
            .descendants_with_tokens()
            .skip(1)
            .all(|below| !own.contains(&below.kind())),
        "a `use`, `case`, `def`, prefix, declaration or body inside a UseCaseDefinition's \
         prefix, at {:?}",
        node.text_range()
    );

    // The declaration holds no body: it is an identification and a subclassification part
    // (`DefinitionDeclaration`, `SysML` 8.2.2.6.1). Asserted because it is what makes
    // `body()` reading descendants an equivalent mutation.
    assert!(
        declaration
            .descendants()
            .all(|below| below.kind() != SyntaxKind::CaseBody),
        "a CaseBody inside a UseCaseDefinition's declaration, at {:?}",
        node.text_range()
    );
}

/// What `EnumerationDefinition` must satisfy at every node, whatever the tree.
///
/// Written out rather than through [`assert_simple_definition`]: `EnumerationDefinition =
/// DefinitionExtensionKeyword* 'enum' 'def' DefinitionDeclaration EnumerationBody` (`SysML`
/// 8.2.2.8) has no prefix node, its extension keywords being its own children, as many as
/// are written. Those and the body are raw, the declaration is typed, and the keywords are
/// the node's own tokens.
fn assert_enumeration_definition_accessor(node: &SyntaxNode) {
    let view = EnumerationDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::EnumerationDefinition,
        "EnumerationDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        view.syntax(),
        node,
        "EnumerationDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential against it.
    let shape = enumeration_definition_shape(node);
    assert_eq!(
        (
            view.extension_keywords().collect::<Vec<_>>(),
            view.enum_keyword(),
            view.def_keyword(),
            view.declaration()
                .map(|declaration| declaration.syntax().clone()),
            view.body(),
        ),
        (
            shape.0,
            Some(shape.1),
            Some(shape.2),
            Some(shape.3),
            Some(shape.4)
        ),
        "an EnumerationDefinition accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// An enumeration definition's elements, asserted to be exactly the production's in order:
/// zero or more extension keywords, then one each of `enum`, `def`, the declaration and the
/// body.
///
/// Asserting one of each after the extension keywords is what makes the view's `child` and
/// `token` taking the last match rather than the first an equivalent mutation.
#[expect(
    clippy::panic,
    reason = "test support only: a shape the production does not admit is the sweep failing"
)]
fn enumeration_definition_shape(
    node: &SyntaxNode,
) -> (
    Vec<SyntaxNode>,
    SyntaxToken,
    SyntaxToken,
    SyntaxNode,
    SyntaxNode,
) {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let keywords: Vec<SyntaxNode> = elements
        .iter()
        .map_while(|element| {
            element
                .as_node()
                .filter(|node| node.kind() == SyntaxKind::DefinitionExtensionKeyword)
                .cloned()
        })
        .collect();
    let [
        SyntaxElement::Token(enum_keyword),
        SyntaxElement::Token(def_keyword),
        SyntaxElement::Node(declaration),
        SyntaxElement::Node(body),
    ] = elements.get(keywords.len()..).unwrap_or_default()
    else {
        panic!(
            "an EnumerationDefinition is not `DefinitionExtensionKeyword* 'enum' 'def' \
             DefinitionDeclaration EnumerationBody`, at {:?}: {elements:?}",
            node.text_range()
        );
    };
    assert_eq!(
        [
            enum_keyword.kind(),
            def_keyword.kind(),
            declaration.kind(),
            body.kind(),
        ],
        [
            SyntaxKind::KwEnum,
            SyntaxKind::KwDef,
            SyntaxKind::DefinitionDeclaration,
            SyntaxKind::EnumerationBody,
        ],
        "an EnumerationDefinition's elements are not the production's, at {:?}",
        node.text_range()
    );
    assert_enumeration_definition_slots(node, &keywords, declaration);
    (
        keywords,
        enum_keyword.clone(),
        def_keyword.clone(),
        declaration.clone(),
        body.clone(),
    )
}

/// The two grammar facts the enumeration view's equivalent mutations rest on, scanning
/// only the extension keywords and the declaration, never the body.
fn assert_enumeration_definition_slots(
    node: &SyntaxNode,
    keywords: &[SyntaxNode],
    declaration: &SyntaxNode,
) {
    // An extension keyword holds none of the node's own elements: it is `#` and a
    // qualified name naming metadata (`DefinitionExtensionKeyword`, `SysML` 8.2.2.6.1).
    // Asserted because it is what makes the keyword accessors, `child` and
    // `extension_keywords` reading descendants equivalent mutations: the extension keywords
    // are the only elements before the rest in preorder.
    let own = [
        SyntaxKind::DefinitionExtensionKeyword,
        SyntaxKind::KwEnum,
        SyntaxKind::KwDef,
        SyntaxKind::DefinitionDeclaration,
        SyntaxKind::EnumerationBody,
    ];
    assert!(
        keywords.iter().all(|keyword| {
            keyword
                .descendants_with_tokens()
                .skip(1)
                .all(|below| !own.contains(&below.kind()))
        }),
        "an extension keyword, `enum`, `def`, declaration or body inside an \
         EnumerationDefinition's extension keyword, at {:?}",
        node.text_range()
    );

    // The declaration holds no body (`DefinitionDeclaration`, `SysML` 8.2.2.6.1). Asserted
    // because it is what makes `body()` reading descendants an equivalent mutation.
    assert!(
        declaration
            .descendants()
            .all(|below| below.kind() != SyntaxKind::EnumerationBody),
        "an EnumerationBody inside an EnumerationDefinition's declaration, at {:?}",
        node.text_range()
    );
}

/// What an `ExtendedDefinition`'s elements are, each as its accessor returns it.
#[derive(Debug, PartialEq, Eq)]
struct ExtendedShape {
    basic_prefix: Option<SyntaxNode>,
    extension_keywords: Vec<SyntaxNode>,
    def_keyword: Option<SyntaxToken>,
    definition: Option<SyntaxNode>,
}

/// What `ExtendedDefinition` must satisfy at every node, whatever the tree.
///
/// Written out rather than through [`assert_simple_definition`]: `ExtendedDefinition =
/// BasicDefinitionPrefix? DefinitionExtensionKeyword+ 'def' Definition` (`SysML` 8.2.2.27)
/// has no prefix node and no kind keyword. The extension keywords are raw, having no view;
/// the basic prefix and the `Definition` are typed; `def` is the node's own token.
fn assert_extended_definition_accessor(node: &SyntaxNode) {
    let view = ExtendedDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ExtendedDefinition,
        "ExtendedDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ExtendedDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    assert_eq!(
        ExtendedShape {
            basic_prefix: view.basic_prefix().map(|basic| basic.syntax().clone()),
            extension_keywords: view.extension_keywords().collect(),
            def_keyword: view.def_keyword(),
            definition: view
                .definition()
                .map(|definition| definition.syntax().clone()),
        },
        extended_definition_shape(node),
        "an ExtendedDefinition accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// The elements of an `ExtendedDefinition`, asserted to be exactly the production's:
///
/// ```text
/// BasicDefinitionPrefix? DefinitionExtensionKeyword+ 'def' Definition
/// ```
///
/// `SysML` 8.2.2.27, in that order, at least one extension keyword, and `def` and the
/// `Definition` always present: `at_extended_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) begins one only on a `#` keyword and,
/// past the rest of them, `def`, and `extended_definition` builds the `Definition` whatever
/// follows. Nothing else but trivia. One of each is what makes `child` and `token` taking
/// the last an equivalent mutation.
fn extended_definition_shape(node: &SyntaxNode) -> ExtendedShape {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let mut rest = elements.as_slice();
    let mut take = |kind: SyntaxKind| match rest.split_first() {
        Some((first, after)) if first.kind() == kind => {
            rest = after;
            Some(first.clone())
        }
        _ => None,
    };
    let basic_prefix = take(SyntaxKind::BasicDefinitionPrefix).and_then(SyntaxElement::into_node);
    let extension_keywords: Vec<SyntaxNode> =
        std::iter::from_fn(|| take(SyntaxKind::DefinitionExtensionKeyword))
            .filter_map(SyntaxElement::into_node)
            .collect();
    let def_keyword = take(SyntaxKind::KwDef).and_then(SyntaxElement::into_token);
    let definition = take(SyntaxKind::Definition).and_then(SyntaxElement::into_node);
    assert!(
        !extension_keywords.is_empty()
            && def_keyword.is_some()
            && definition.is_some()
            && rest.is_empty(),
        "an ExtendedDefinition is not `BasicDefinitionPrefix? DefinitionExtensionKeyword+ \
         'def' Definition`, at {:?}: {elements:?}",
        node.text_range()
    );
    assert_extended_slots_hold_no_def(node, basic_prefix.iter().chain(&extension_keywords));
    ExtendedShape {
        basic_prefix,
        extension_keywords,
        def_keyword,
        definition,
    }
}

/// Nothing beneath a prefix slot is `def` or a `Definition`: a basic prefix is one keyword,
/// and an extension keyword a `#` and a qualified name (`BasicDefinitionPrefix`,
/// `DefinitionExtensionKeyword`, `SysML` 8.2.2.6.1). Asserted because it is what makes
/// `def_keyword` and `definition` reading descendants equivalent mutations: the slots are
/// the only elements before `def` and the `Definition` in preorder. It does NOT make
/// `basic_prefix` or `extension_keywords` reading descendants equivalent: a definition in
/// the body may write its own, and `tests/positive.rs` nests one. Only the slots are
/// scanned, never the body.
fn assert_extended_slots_hold_no_def<'a>(
    node: &SyntaxNode,
    slots: impl Iterator<Item = &'a SyntaxNode>,
) {
    for slot in slots {
        assert!(
            slot.descendants_with_tokens()
                .skip(1)
                .all(|below| !matches!(below.kind(), SyntaxKind::KwDef | SyntaxKind::Definition)),
            "a `def` or Definition beneath an ExtendedDefinition's {:?}, at {:?}",
            slot.kind(),
            node.text_range()
        );
    }
}

/// What `MetadataDefinition` must satisfy at every node, whatever the tree.
///
/// Written out rather than through [`assert_simple_definition`]: `MetadataDefinition = (
/// isAbstract ?= 'abstract' )? DefinitionExtensionKeyword* 'metadata' 'def' Definition`
/// (`SysML` 8.2.2.27) has no prefix node, its `abstract` being its own token and its
/// extension keywords its own children, as many as are written. The extension keywords are
/// raw; the `Definition` is typed; the keywords are the node's own tokens.
fn assert_metadata_definition_accessor(node: &SyntaxNode) {
    let view = MetadataDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::MetadataDefinition,
        "MetadataDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        view.syntax(),
        node,
        "MetadataDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential against it. The definition is typed, so
    // what is compared is the node it wraps.
    let shape = metadata_definition_shape(node);
    assert_eq!(
        (
            view.abstract_keyword(),
            view.extension_keywords().collect::<Vec<_>>(),
            view.metadata_keyword(),
            view.def_keyword(),
            view.definition()
                .map(|definition| definition.syntax().clone()),
        ),
        (
            shape.0,
            shape.1,
            Some(shape.2),
            Some(shape.3),
            Some(shape.4)
        ),
        "a MetadataDefinition accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// A metadata definition's elements, asserted to be exactly the production's in order: at
/// most one `abstract`, zero or more extension keywords, then one each of `metadata`,
/// `def` and the `Definition`.
///
/// Asserting one of each after the extension keywords is what makes the view's `child` and
/// `token` taking the last match rather than the first an equivalent mutation.
#[expect(
    clippy::panic,
    reason = "test support only: a shape the production does not admit is the sweep failing"
)]
fn metadata_definition_shape(
    node: &SyntaxNode,
) -> (
    Option<SyntaxToken>,
    Vec<SyntaxNode>,
    SyntaxToken,
    SyntaxToken,
    SyntaxNode,
) {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let abstract_keyword = elements
        .first()
        .and_then(SyntaxElement::as_token)
        .filter(|token| token.kind() == SyntaxKind::KwAbstract)
        .cloned();
    let head = usize::from(abstract_keyword.is_some());
    let keywords: Vec<SyntaxNode> = elements
        .get(head..)
        .unwrap_or_default()
        .iter()
        .map_while(|element| {
            element
                .as_node()
                .filter(|node| node.kind() == SyntaxKind::DefinitionExtensionKeyword)
                .cloned()
        })
        .collect();
    let [
        SyntaxElement::Token(metadata_keyword),
        SyntaxElement::Token(def_keyword),
        SyntaxElement::Node(definition),
    ] = elements.get(head + keywords.len()..).unwrap_or_default()
    else {
        panic!(
            "a MetadataDefinition is not `'abstract'? DefinitionExtensionKeyword* 'metadata' \
             'def' Definition`, at {:?}: {elements:?}",
            node.text_range()
        );
    };
    assert_eq!(
        [
            metadata_keyword.kind(),
            def_keyword.kind(),
            definition.kind()
        ],
        [
            SyntaxKind::KwMetadata,
            SyntaxKind::KwDef,
            SyntaxKind::Definition
        ],
        "a MetadataDefinition's elements are not the production's, at {:?}",
        node.text_range()
    );
    assert_metadata_definition_slots(node, &keywords);
    (
        abstract_keyword,
        keywords,
        metadata_keyword.clone(),
        def_keyword.clone(),
        definition.clone(),
    )
}

/// The one grammar fact the metadata view's equivalent mutations rest on, scanning only the
/// extension keywords, never the definition.
fn assert_metadata_definition_slots(node: &SyntaxNode, keywords: &[SyntaxNode]) {
    // An extension keyword holds none of the node's own elements: it is `#` and a
    // qualified name naming metadata (`DefinitionExtensionKeyword`, `SysML` 8.2.2.6.1).
    // Asserted because it is what makes the keyword accessors, `child` and
    // `extension_keywords` reading descendants equivalent mutations: `abstract` is a token
    // with nothing beneath it, so the extension keywords are the only elements before the
    // rest in preorder.
    let own = [
        SyntaxKind::KwAbstract,
        SyntaxKind::DefinitionExtensionKeyword,
        SyntaxKind::KwMetadata,
        SyntaxKind::KwDef,
        SyntaxKind::Definition,
    ];
    assert!(
        keywords.iter().all(|keyword| {
            keyword
                .descendants_with_tokens()
                .skip(1)
                .all(|below| !own.contains(&below.kind()))
        }),
        "an `abstract`, extension keyword, `metadata`, `def` or definition inside a \
         MetadataDefinition's extension keyword, at {:?}",
        node.text_range()
    );
}

/// What `Dependency` must satisfy at every node, whatever the tree.
///
/// The tree differs by language (ADR-0015): a `SysML` dependency holds a
/// `DependencyDeclaration`, and a `KerML` one owns the declaration's parts itself. The view
/// answers for its own children in both, so the assertions here read the node's own
/// children and say which language each applies to by what is present, never by asking
/// the file. `PrefixMetadataAnnotation`, `DependencyDeclaration` and `Identification` are
/// raw; the names and the body are typed.
fn assert_dependency_accessor(node: &SyntaxNode) {
    let view = Dependency::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::Dependency,
        "Dependency::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "Dependency::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // The slots every dependency has, in both languages: the leading annotations, one
    // `dependency`, and the body last.
    let own: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let annotations: Vec<SyntaxNode> = own
        .iter()
        .map_while(|element| {
            element
                .as_node()
                .filter(|node| node.kind() == SyntaxKind::PrefixMetadataAnnotation)
                .cloned()
        })
        .collect();
    assert_eq!(
        (
            view.prefix_annotations().collect::<Vec<_>>(),
            view.dependency_keyword(),
            view.body().map(|body| body.syntax().clone()),
        ),
        (
            annotations.clone(),
            own.get(annotations.len())
                .and_then(|element| element.as_token().cloned())
                .filter(|token| token.kind() == SyntaxKind::KwDependency),
            own.last()
                .and_then(|element| element.as_node().cloned())
                .filter(|node| node.kind() == SyntaxKind::RelationshipBody),
        ),
        "a Dependency's annotations, keyword or body disagree with its own elements, at {:?}",
        node.text_range()
    );
    assert_dependency_slots_unique(node, &own);
    assert_dependency_declaration_parts(node, &view, &own);
}

/// At most one of each slot and keyword the view reads with `child` or `token`: one
/// declaration (`SysML` 8.2.2.3), or one optional identification and one each of `from` and
/// `to` (`KerML` 8.2.3.2), one `dependency` and one body in both. Asserted because it is
/// what makes `child` and `token` taking the last match rather than the first an
/// equivalent mutation.
fn assert_dependency_slots_unique(node: &SyntaxNode, own: &[SyntaxElement]) {
    for kind in [
        SyntaxKind::DependencyDeclaration,
        SyntaxKind::Identification,
        SyntaxKind::RelationshipBody,
        SyntaxKind::KwDependency,
        SyntaxKind::KwFrom,
        SyntaxKind::KwTo,
    ] {
        assert!(
            own.iter().filter(|element| element.kind() == kind).count() <= 1,
            "a Dependency with more than one {kind:?} of its own, at {:?}",
            node.text_range()
        );
    }
}

/// The parts the declaration holds: in a `DependencyDeclaration` child (`SysML`), or this
/// node's own (`KerML`), never both.
fn assert_dependency_declaration_parts(
    node: &SyntaxNode,
    view: &Dependency,
    own: &[SyntaxElement],
) {
    let names: Vec<SyntaxNode> = children_of_kind(node, SyntaxKind::QualifiedName);
    let declaration = children_of_kind(node, SyntaxKind::DependencyDeclaration);

    assert!(
        declaration.is_empty() || names.is_empty(),
        "a Dependency with both a DependencyDeclaration and names of its own, at {:?}",
        node.text_range()
    );
    let token = |kind: SyntaxKind| {
        own.iter()
            .filter_map(SyntaxElement::as_token)
            .find(|token| token.kind() == kind)
            .cloned()
    };
    let clients: Vec<SyntaxNode> = view.clients().map(|name| name.syntax().clone()).collect();
    let suppliers: Vec<SyntaxNode> = view.suppliers().map(|name| name.syntax().clone()).collect();
    assert_eq!(
        (
            view.declaration(),
            view.identification()
                .map(|identification| identification.syntax().clone()),
            view.from_keyword(),
            view.to_keyword(),
        ),
        (
            declaration.first().cloned(),
            children_of_kind(node, SyntaxKind::Identification)
                .first()
                .cloned(),
            token(SyntaxKind::KwFrom),
            token(SyntaxKind::KwTo),
        ),
        "a Dependency's declaration, identification, `from` or `to` disagree with its own \
         elements, at {:?}",
        node.text_range()
    );

    // The lists, re-derived another way than the view's: by where the `to` stands, which
    // agrees with the parser's two lists whenever a `to` was written. Without one, only
    // their union is asserted here; which list a name joins then is a recovery fact,
    // pinned by `tests/malformed/dependency/to-missing.kerml`.
    let to = token(SyntaxKind::KwTo).map(|to| to.text_range().start());
    let (before, after): (Vec<SyntaxNode>, Vec<SyntaxNode>) = names
        .iter()
        .cloned()
        .partition(|name| to.is_none_or(|to| name.text_range().start() < to));
    if to.is_some() {
        assert_eq!(
            (clients, suppliers),
            (before, after),
            "a Dependency's clients or suppliers disagree with the names either side of its \
             `to`, at {:?}",
            node.text_range()
        );
    } else {
        assert_eq!(
            [clients, suppliers].concat(),
            names,
            "a Dependency's clients and suppliers are not its own names, at {:?}",
            node.text_range()
        );
    }
}

/// What `StateDefinition` must satisfy at every node, whatever the tree.
fn assert_state_definition_accessor(node: &SyntaxNode) {
    assert_simple_definition(node, &simple_definitions::STATE);
}

/// What a view of one of `simple_definition`'s productions must satisfy at every node.
/// Both node children are typed (the prefix's view, `Definition`); the keywords are the
/// node's own tokens.
fn assert_simple_definition(node: &SyntaxNode, production: &simple_definitions::Production) {
    let read = (production.read)(node);
    assert_eq!(
        read.is_some(),
        node.kind() == production.node,
        "{:?}::cast disagreed with node.kind() at {:?} {:?}",
        production.node,
        node.kind(),
        node.text_range()
    );
    let Some(read) = read else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        &read.syntax,
        node,
        "{:?}::syntax did not return the node it was cast from, at {:?}",
        production.node,
        node.text_range()
    );

    // (b) the shape, and (c) the differential against it: every tail kind, each through
    // the accessor the view has for it.
    let expected = simple_definition_shape(node, production).map_or(
        (None, None, None, vec![None; production.tail.len()]),
        |(prefix, keyword, def_keyword, tail)| {
            (
                Some(prefix),
                Some(keyword),
                Some(def_keyword),
                tail.into_iter().map(Some).collect(),
            )
        },
    );
    assert_eq!(
        (read.prefix, read.keyword, read.def_keyword, read.tail),
        expected,
        "a {:?} accessor disagrees with the node's own elements, at {:?}",
        production.node,
        node.text_range()
    );
}

/// The elements of one of `simple_definition`'s productions, or of one shaped like them,
/// asserted to be exactly the production's.
///
/// `<prefix> '<keyword>' 'def'` and then the production's tail (`SysML` 8.2.2.7, 8.2.2.9.1,
/// 8.2.2.11: a `Definition`), all always present: `at_simple_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) begins one only on its keyword followed
/// by `def`, and `simple_definition` builds every node whatever follows. The productions
/// shaped like them do the same: a port definition's tail adds a
/// `ConjugatedPortDefinitionMember` (8.2.2.12), which `port_definition`
/// (`crates/sv2-syntax/src/parser/connection.rs`) builds whatever precedes it. Nothing else
/// but trivia.
fn simple_definition_shape(
    node: &SyntaxNode,
    production: &simple_definitions::Production,
) -> Option<(SyntaxNode, SyntaxToken, SyntaxToken, Vec<SyntaxNode>)> {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let shape = match elements.as_slice() {
        [
            SyntaxElement::Node(prefix),
            SyntaxElement::Token(keyword),
            SyntaxElement::Token(def_keyword),
            tail @ ..,
        ] if prefix.kind() == production.prefix
            && keyword.kind() == production.keyword
            && def_keyword.kind() == SyntaxKind::KwDef
            && tail
                .iter()
                .map(SyntaxElement::kind)
                .eq(production.tail.iter().copied()) =>
        {
            Some((
                prefix.clone(),
                keyword.clone(),
                def_keyword.clone(),
                tail.iter()
                    .filter_map(|element| element.as_node().cloned())
                    .collect::<Vec<_>>(),
            ))
        }
        _ => None,
    };
    assert!(
        shape.is_some(),
        "a {:?} is not `{:?} '{}' 'def' {:?}`, at {:?}: {elements:?}",
        production.node,
        production.prefix,
        production.keyword_text,
        production.tail,
        node.text_range()
    );

    if let Some((prefix, _, _, tail)) = &shape {
        assert_simple_definition_slots(node, production, prefix, tail);
    }
    shape
}

/// What an `IndividualDefinition`'s elements are, each as its accessor returns it.
#[derive(Debug, PartialEq, Eq)]
struct IndividualShape {
    basic_prefix: Option<SyntaxNode>,
    individual_keyword: Option<SyntaxToken>,
    extension_keywords: Vec<SyntaxNode>,
    def_keyword: Option<SyntaxToken>,
    definition: Option<SyntaxNode>,
    multiplicity: Option<SyntaxNode>,
}

/// What `IndividualDefinition` must satisfy at every node, whatever the tree. The
/// `Definition`, the basic prefix and the multiplicity are typed; the extension keywords
/// are raw, having no view; the keywords are the node's own tokens.
fn assert_individual_definition_accessor(node: &SyntaxNode) {
    let view = sv2_ast::IndividualDefinition::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::IndividualDefinition,
        "IndividualDefinition::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "IndividualDefinition::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    assert_eq!(
        IndividualShape {
            basic_prefix: view.basic_prefix().map(|basic| basic.syntax().clone()),
            individual_keyword: view.individual_keyword(),
            extension_keywords: view.extension_keywords().collect(),
            def_keyword: view.def_keyword(),
            definition: view
                .definition()
                .map(|definition| definition.syntax().clone()),
            multiplicity: view
                .multiplicity()
                .map(|multiplicity| multiplicity.syntax().clone()),
        },
        individual_definition_shape(node),
        "an IndividualDefinition accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
}

/// The elements of an `IndividualDefinition`, asserted to be exactly the production's:
///
/// ```text
/// BasicDefinitionPrefix? 'individual' DefinitionExtensionKeyword* 'def' Definition
/// EmptyMultiplicityMember
/// ```
///
/// `SysML` 8.2.2.9.1, in that order, the keywords, the `Definition` and the multiplicity
/// always present: `at_individual_definition`
/// (`crates/sv2-syntax/src/parser/definition.rs`) begins one only on `individual` and,
/// past its `#` keywords, `def`, and `individual_definition` builds both nodes whatever
/// follows. Nothing else but trivia. One of each is what makes `child` and `token` taking
/// the last an equivalent mutation.
fn individual_definition_shape(node: &SyntaxNode) -> IndividualShape {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| {
            element
                .as_token()
                .is_none_or(|token| !token.text().trim().is_empty())
        })
        .collect();
    let mut rest = elements.as_slice();
    let mut take = |kind: SyntaxKind| match rest.split_first() {
        Some((first, after)) if first.kind() == kind => {
            rest = after;
            Some(first.clone())
        }
        _ => None,
    };
    let basic_prefix = take(SyntaxKind::BasicDefinitionPrefix).and_then(SyntaxElement::into_node);
    let individual_keyword = take(SyntaxKind::KwIndividual).and_then(SyntaxElement::into_token);
    let extension_keywords: Vec<SyntaxNode> =
        std::iter::from_fn(|| take(SyntaxKind::DefinitionExtensionKeyword))
            .filter_map(SyntaxElement::into_node)
            .collect();
    let def_keyword = take(SyntaxKind::KwDef).and_then(SyntaxElement::into_token);
    let definition = take(SyntaxKind::Definition).and_then(SyntaxElement::into_node);
    let multiplicity = take(SyntaxKind::EmptyMultiplicityMember).and_then(SyntaxElement::into_node);
    assert!(
        individual_keyword.is_some()
            && def_keyword.is_some()
            && definition.is_some()
            && multiplicity.is_some()
            && rest.is_empty(),
        "an IndividualDefinition is not `BasicDefinitionPrefix? 'individual' \
         DefinitionExtensionKeyword* 'def' Definition EmptyMultiplicityMember`, at {:?}: \
         {elements:?}",
        node.text_range()
    );

    assert_individual_slots_hold_no_keyword(node, basic_prefix.iter().chain(&extension_keywords));
    IndividualShape {
        basic_prefix,
        individual_keyword,
        extension_keywords,
        def_keyword,
        definition,
        multiplicity,
    }
}

/// Nothing beneath a prefix slot is either keyword or a `Definition`: a basic prefix is one
/// keyword, and an extension keyword a `#` and a qualified name (`BasicDefinitionPrefix`,
/// `DefinitionExtensionKeyword`, `SysML` 8.2.2.6.1). Asserted because it is what makes
/// `token` and `definition` reading descendants equivalent mutations: the slots are the
/// only elements before the keywords and the `Definition` in preorder. Only the slots are
/// scanned, never the body. No pinned tree writes a slot on an individual definition, so
/// this holds vacuously over the sweep today, and bites on the first tree that does.
fn assert_individual_slots_hold_no_keyword<'a>(
    node: &SyntaxNode,
    slots: impl Iterator<Item = &'a SyntaxNode>,
) {
    for slot in slots {
        assert!(
            slot.descendants_with_tokens()
                .skip(1)
                .all(|below| !matches!(
                    below.kind(),
                    SyntaxKind::KwIndividual | SyntaxKind::KwDef | SyntaxKind::Definition
                )),
            "a keyword or Definition beneath an IndividualDefinition's {:?}, at {:?}",
            slot.kind(),
            node.text_range()
        );
    }
}

/// The grammar facts the equivalent mutations of a simple definition's accessors rest on,
/// asserted over the two slots they concern.
fn assert_simple_definition_slots(
    node: &SyntaxNode,
    production: &simple_definitions::Production,
    prefix: &SyntaxNode,
    tail: &[SyntaxNode],
) {
    // The prefix holds neither keyword and no tail kind: it is `abstract` or `variation`,
    // `individual` in an occurrence's, and `#` keywords naming metadata
    // (`OccurrenceDefinitionPrefix`, `SysML` 8.2.2.9.1; `DefinitionPrefix` and
    // `DefinitionExtensionKeyword`, 8.2.2.6.1). Asserted because it is what makes the
    // keyword accessors and the tail's accessors reading descendants equivalent
    // mutations: the prefix is the only element before the keywords and the tail in
    // preorder, and the body, which may nest another definition, comes after them.
    assert!(
        prefix.descendants_with_tokens().all(|below| {
            let kind = below.kind();
            kind != production.keyword
                && kind != SyntaxKind::KwDef
                && !production.tail.contains(&kind)
        }),
        "a `{}`, `def` or {:?} inside a {:?}'s prefix, at {:?}",
        production.keyword_text,
        production.tail,
        production.node,
        node.text_range()
    );

    // A declaration in the tail holds no other tail kind: it is an identification and a
    // subclassification part (`DefinitionDeclaration`, `SysML` 8.2.2.6.1), never a body.
    // Asserted because it is what makes `body()` reading descendants an equivalent
    // mutation for a requirement or concern definition, whose declaration precedes its
    // `RequirementBody` in preorder. Only the declaration is scanned, never the body.
    assert!(
        tail.iter()
            .filter(|node| node.kind() == SyntaxKind::DefinitionDeclaration)
            .all(|declaration| {
                declaration
                    .descendants()
                    .skip(1)
                    .all(|below| !production.tail.contains(&below.kind()))
            }),
        "a {:?} inside a {:?}'s declaration, at {:?}",
        production.tail,
        production.node,
        node.text_range()
    );
}

/// `FilterPackage`'s shape at one node: one import, then at least one member, only trivia
/// as tokens, and the `KerML`-form slot fact. Split from `assert_filter_package_accessor`
/// for length.
fn assert_filter_package_shape(node: &SyntaxNode, kids: &[SyntaxNode]) {
    // (b) the shape: one import, then at least one member, and only trivia as tokens.
    // The second half makes `declaration()` taking the last `ImportDeclaration` child
    // rather than the first equivalent: there is only ever one.
    let child_kinds: Vec<SyntaxKind> = kids.iter().map(SyntaxNode::kind).collect();
    let (head, rest) = child_kinds.split_first().unzip();
    assert!(
        matches!(
            head,
            Some(SyntaxKind::FilterPackageImport | SyntaxKind::ImportDeclaration)
        ) && rest.is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .iter()
                    .all(|kind| *kind == SyntaxKind::FilterPackageMember)
        }),
        "a filter package holds its import, then its members, at {:?}: {child_kinds:?}",
        node.text_range()
    );
    let own_tokens: Vec<SyntaxKind> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .map(|token| token.kind())
        .filter(|kind| !sv2_syntax::is_trivia(*kind))
        .collect();
    assert!(
        own_tokens.is_empty(),
        "a filter package holds no token of its own but trivia, at {:?}: {own_tokens:?}",
        node.text_range()
    );

    // (b2) the `KerML` form holds no `FilterPackageImport` anywhere beneath it: `KerML`'s
    // FilterPackage owns an ImportDeclaration (8.2.3.4.2), and FilterPackageImport is
    // `SysML`'s alone (8.2.2.5.1), so a filter nested in a condition of a `KerML` filter is
    // `KerML`'s too. This makes `filter_package_import()` reading descendants equivalent:
    // in `SysML` the import is the first child and so first in preorder, and in `KerML`
    // there is none to find. The node's own children are scanned, which is all a
    // descendants search would visit; the slots are an import and bracketed conditions.
    if kids
        .first()
        .is_some_and(|head| head.kind() == SyntaxKind::ImportDeclaration)
    {
        assert!(
            !kids
                .iter()
                .flat_map(SyntaxNode::descendants)
                .any(|below| below.kind() == SyntaxKind::FilterPackageImport),
            "a KerML-form filter package holds a FilterPackageImport beneath it, at {:?}",
            node.text_range()
        );
    }
}

/// What `FilterPackage` must satisfy at every node, whatever the tree (`SysML` 8.2.2.5.1,
/// `KerML` 8.2.3.4.2): the filtered import first -- a `FilterPackageImport` in `SysML`, an
/// `ImportDeclaration` in `KerML` -- then one or more `FilterPackageMember`s, and no token
/// of its own but trivia. The declaration is typed (`ImportDeclaration`); the
/// `FilterPackageImport` and the members are raw, having no views yet. The languages are
/// told apart by what the node holds, never by asking the file (`.claude/rules/ast.md`).
fn assert_filter_package_accessor(node: &SyntaxNode) {
    let is_filter = node.kind() == SyntaxKind::FilterPackage;
    let cast = FilterPackage::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_filter,
        "FilterPackage::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(filter) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        filter.syntax(),
        node,
        "FilterPackage::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and the one slot fact it carries.
    let kids: Vec<SyntaxNode> = node.children().collect();
    assert_filter_package_shape(node, &kids);

    // (c) the differential: the first child answers exactly one of the two import
    // accessors, by its kind, and the members are every later child, in order.
    let head_of = |kind: SyntaxKind| kids.first().filter(|kid| kid.kind() == kind).cloned();
    assert_eq!(
        (
            filter
                .declaration()
                .map(|declaration| declaration.syntax().clone()),
            filter.filter_package_import()
        ),
        (
            head_of(SyntaxKind::ImportDeclaration),
            head_of(SyntaxKind::FilterPackageImport)
        ),
        "declaration() and filter_package_import() disagree with the first child, at {:?}",
        node.text_range()
    );
    assert_eq!(
        filter.members().collect::<Vec<_>>(),
        kids.get(1..).unwrap_or_default().to_vec(),
        "members() disagrees with the children after the import, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        filter.members().collect::<Vec<_>>(),
        filter.members().collect::<Vec<_>>(),
        "FilterPackage::members disagreed with itself between two calls"
    );
}

/// The slots of one `Feature`, re-derived from its children in order (`KerML` 8.2.4.3.1):
/// `FeaturePrefix ( 'feature' | PrefixMetadataMember )? FeatureDeclaration? ValuePart?
/// TypeBody`, trivia skipped. Panics, naming the node, if the children are not that shape.
#[expect(
    clippy::type_complexity,
    reason = "test support only; one tuple per slot reads plainer than a struct used once"
)]
fn feature_slots(
    node: &SyntaxNode,
) -> (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
) {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::FeaturePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwFeature).and_then(SyntaxElement::into_token);
    let metadata = if keyword.is_none() {
        take(SyntaxKind::PrefixMetadataMember).and_then(SyntaxElement::into_node)
    } else {
        None
    };
    let declaration = take(SyntaxKind::FeatureDeclaration).and_then(SyntaxElement::into_node);
    let value = take(SyntaxKind::ValuePart).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::TypeBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some() && body.is_some() && left.is_empty(),
        "a feature is a prefix, its keyword or `#`, a declaration, a value and a body, at \
         {:?}; left over: {left:?}",
        node.text_range()
    );
    // The second alternative writes neither the keyword nor a `#`, and then its
    // declaration is required (8.2.4.3.1): `end;` is no feature.
    assert!(
        keyword.is_some() || metadata.is_some() || declaration.is_some(),
        "a feature with neither `feature` nor a `#` must declare something, at {:?}",
        node.text_range()
    );
    (prefix, keyword, metadata, declaration, value, body)
}

/// What `Feature` must satisfy at every node, whatever the tree (`KerML` 8.2.4.3.1). Every
/// slot is raw, having no view yet, and the keyword is a token.
fn assert_feature_accessor(node: &SyntaxNode) {
    let is_feature = node.kind() == SyntaxKind::Feature;
    let cast = Feature::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_feature,
        "Feature::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(feature) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        feature.syntax(),
        node,
        "Feature::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            feature.prefix(),
            feature.feature_keyword(),
            feature.prefix_metadata_member(),
            feature.declaration(),
            feature.value_part(),
            feature.body(),
        )
    };
    assert_eq!(
        read(),
        feature_slots(node),
        "a Feature accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Feature accessor disagreed with itself between two calls"
    );
}

/// The slots of one `Step`, re-derived from its children in order (`KerML` 8.2.5.6.2):
/// `FeaturePrefix 'step' FeatureDeclaration? ValuePart? TypeBody`, trivia skipped, the
/// declaration optional by deviation `Step`. Panics, naming the node, on any other shape.
#[expect(
    clippy::type_complexity,
    reason = "test support only; one tuple per slot reads plainer than a struct used once"
)]
fn step_slots(
    node: &SyntaxNode,
) -> (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
) {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::FeaturePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwStep).and_then(SyntaxElement::into_token);
    let declaration = take(SyntaxKind::FeatureDeclaration).and_then(SyntaxElement::into_node);
    let value = take(SyntaxKind::ValuePart).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::TypeBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some() && body.is_some() && left.is_empty(),
        "a step is a prefix, `step`, a declaration, a value and a body, at {:?}; left \
         over: {left:?}",
        node.text_range()
    );
    // The prefix holds no `step` keyword. `FeaturePrefix` is `EndFeaturePrefix
    // OwnedCrossFeatureMember? | BasicFeaturePrefix`, then `#` metadata (8.2.4.3.1); a
    // cross feature is a basic prefix and a declaration, and a multiplicity bound is a
    // literal or a reference (8.2.5.11), so nothing in it can write a step. This makes
    // `step_keyword()` reading descendant tokens equivalent: the prefix is the only slot
    // before the keyword in preorder. Only the prefix is scanned.
    assert!(
        !prefix.iter().any(|prefix| {
            prefix
                .descendants_with_tokens()
                .any(|element| element.kind() == SyntaxKind::KwStep)
        }),
        "a step's prefix holds a `step` keyword, at {:?}",
        node.text_range()
    );
    (prefix, keyword, declaration, value, body)
}

/// What `Step` must satisfy at every node, whatever the tree (`KerML` 8.2.5.6.2). Every
/// slot is raw, having no view yet, and the keyword is a token.
fn assert_step_accessor(node: &SyntaxNode) {
    let is_step = node.kind() == SyntaxKind::Step;
    let cast = Step::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_step,
        "Step::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(step) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        step.syntax(),
        node,
        "Step::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            step.prefix(),
            step.step_keyword(),
            step.declaration(),
            step.value_part(),
            step.body(),
        )
    };
    assert_eq!(
        read(),
        step_slots(node),
        "a Step accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Step accessor disagreed with itself between two calls"
    );
}

/// The declaration kinds a connector may hold, one per form (`KerML` 8.2.5.5.1).
const CONNECTOR_DECLARATIONS: [SyntaxKind; 3] = [
    SyntaxKind::FeatureDeclaration,
    SyntaxKind::BinaryConnectorDeclaration,
    SyntaxKind::NaryConnectorDeclaration,
];

/// A connector's prefix, keyword, declaration, value and body, in that order.
type ConnectorSlots = (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
);

/// A connector's slots, re-derived by position: the prefix, `connector`, at most one
/// declaration of any of the three forms, a value, and the body. Asserts the shape.
fn connector_slots(node: &SyntaxNode) -> ConnectorSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let prefix = rest
        .next_if(|element| element.kind() == SyntaxKind::FeaturePrefix)
        .and_then(SyntaxElement::into_node);
    let keyword = rest
        .next_if(|element| element.kind() == SyntaxKind::KwConnector)
        .and_then(SyntaxElement::into_token);
    let declaration = rest
        .next_if(|element| CONNECTOR_DECLARATIONS.contains(&element.kind()))
        .and_then(SyntaxElement::into_node);
    let value = rest
        .next_if(|element| element.kind() == SyntaxKind::ValuePart)
        .and_then(SyntaxElement::into_node);
    let body = rest
        .next_if(|element| element.kind() == SyntaxKind::TypeBody)
        .and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some() && body.is_some() && left.is_empty(),
        "a connector is a prefix, `connector`, a declaration, a value and a body, at {:?}; \
         left over: {left:?}",
        node.text_range()
    );
    // The prefix holds no `connector` keyword. `FeaturePrefix` is `EndFeaturePrefix
    // OwnedCrossFeatureMember? | BasicFeaturePrefix`, then `#` metadata (8.2.4.3.1); a
    // cross feature is a basic prefix and a declaration, and a multiplicity bound is a
    // literal or a reference (8.2.5.11), so nothing in it can write a connector. This makes
    // `connector_keyword()` reading descendant tokens equivalent: the prefix is the only
    // slot before the keyword in preorder. Only the prefix is scanned.
    assert!(
        !prefix.iter().any(|prefix| {
            prefix
                .descendants_with_tokens()
                .any(|element| element.kind() == SyntaxKind::KwConnector)
        }),
        "a connector's prefix holds a `connector` keyword, at {:?}",
        node.text_range()
    );
    // Only the first alternative, `FeatureDeclaration? ValuePart?`, writes a value; a
    // `ConnectorDeclaration` is followed directly by the body (8.2.5.5.1).
    assert!(
        value.is_none()
            || declaration
                .as_ref()
                .is_none_or(|declaration| declaration.kind() == SyntaxKind::FeatureDeclaration),
        "a connector writes a value after a connector declaration, at {:?}",
        node.text_range()
    );
    (prefix, keyword, declaration, value, body)
}

/// What `Connector` must satisfy at every node, whatever the tree (`KerML` 8.2.5.5.1).
/// Every slot is raw, having no view yet or (the declaration) more than one kind, and the
/// keyword is a token.
fn assert_connector_accessor(node: &SyntaxNode) {
    let is_connector = node.kind() == SyntaxKind::Connector;
    let cast = Connector::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_connector,
        "Connector::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(connector) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        connector.syntax(),
        node,
        "Connector::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            connector.prefix(),
            connector.connector_keyword(),
            connector.declaration(),
            connector.value_part(),
            connector.body(),
        )
    };
    assert_eq!(
        read(),
        connector_slots(node),
        "a Connector accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Connector accessor disagreed with itself between two calls"
    );
}

/// A succession's prefix, keyword, declaration and body, in that order.
type SuccessionSlots = (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
);

/// A succession's slots, re-derived by position, asserting the shape: the prefix,
/// `succession`, the declaration and the body, each once (`KerML` 8.2.5.5.3).
fn succession_slots(node: &SyntaxNode) -> SuccessionSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::FeaturePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwSuccession).and_then(SyntaxElement::into_token);
    let declaration = take(SyntaxKind::SuccessionDeclaration).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::TypeBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some() && declaration.is_some() && body.is_some() && left.is_empty(),
        "a succession is a prefix, `succession`, a declaration and a body, at {:?}; left \
         over: {left:?}",
        node.text_range()
    );
    // The prefix holds no `succession` keyword and no declaration. `FeaturePrefix` is
    // `EndFeaturePrefix OwnedCrossFeatureMember? | BasicFeaturePrefix`, then `#` metadata
    // (8.2.4.3.1); a cross feature is a basic prefix and a `FeatureDeclaration`, and a
    // multiplicity bound is a literal or a reference (8.2.5.11), so nothing in it can
    // write a succession. This makes `succession_keyword()` reading descendant tokens, and
    // `declaration()` reading descendants, equivalent: the prefix is the only slot before
    // either in preorder. Only the prefix is scanned.
    assert!(
        !prefix.iter().any(|prefix| {
            prefix.descendants_with_tokens().any(|element| {
                matches!(
                    element.kind(),
                    SyntaxKind::KwSuccession | SyntaxKind::SuccessionDeclaration
                )
            })
        }),
        "a succession's prefix holds a `succession` keyword or declaration, at {:?}",
        node.text_range()
    );
    // Neither the prefix nor the declaration holds a body. A `SuccessionDeclaration` is a
    // `FeatureDeclaration` and `ConnectorEndMember`s (8.2.5.5.3); a declaration is an
    // identification, a multiplicity and specialization parts naming types and features
    // (8.2.4.3.1), and a connector end a cross multiplicity, a name and a reference
    // (8.2.5.5.1), so none of them owns a `TypeBody`, and the prefix is covered above.
    // This makes `body()` reading descendants equivalent: those two are the only slots
    // before the body in preorder. Only those two are scanned, never the body.
    assert!(
        !prefix.iter().chain(declaration.iter()).any(|slot| {
            slot.descendants()
                .any(|below| below.kind() == SyntaxKind::TypeBody)
        }),
        "a succession's prefix or declaration holds a body, at {:?}",
        node.text_range()
    );
    (prefix, keyword, declaration, body)
}

/// What `Succession` must satisfy at every node, whatever the tree (`KerML` 8.2.5.5.3).
/// Every slot is raw, having no view yet, and the keyword is a token.
fn assert_succession_accessor(node: &SyntaxNode) {
    let is_succession = node.kind() == SyntaxKind::Succession;
    let cast = Succession::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_succession,
        "Succession::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(succession) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        succession.syntax(),
        node,
        "Succession::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            succession.prefix(),
            succession.succession_keyword(),
            succession.declaration(),
            succession.body(),
        )
    };
    assert_eq!(
        read(),
        succession_slots(node),
        "a Succession accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Succession accessor disagreed with itself between two calls"
    );
}

/// A binding connector's prefix, keyword, declaration and body, in that order.
type BindingConnectorSlots = (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
);

/// A binding connector's slots, re-derived by position, asserting the shape: the prefix,
/// `binding`, the declaration and the body, each once (`KerML` 8.2.5.5.2).
fn binding_connector_slots(node: &SyntaxNode) -> BindingConnectorSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::FeaturePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwBinding).and_then(SyntaxElement::into_token);
    let declaration =
        take(SyntaxKind::BindingConnectorDeclaration).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::TypeBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some() && declaration.is_some() && body.is_some() && left.is_empty(),
        "a binding connector is a prefix, `binding`, a declaration and a body, at {:?}; left \
         over: {left:?}",
        node.text_range()
    );
    // The prefix holds no `binding` keyword and no declaration. `FeaturePrefix` is
    // `EndFeaturePrefix OwnedCrossFeatureMember? | BasicFeaturePrefix`, then `#` metadata
    // (8.2.4.3.1); a cross feature is a basic prefix and a `FeatureDeclaration`, and a
    // multiplicity bound is a literal or a reference (8.2.5.11), so nothing in it can
    // write a binding connector. This makes `binding_keyword()` reading descendant tokens,
    // and `declaration()` reading descendants, equivalent: the prefix is the only slot
    // before either in preorder. Only the prefix is scanned.
    assert!(
        !prefix.iter().any(|prefix| {
            prefix.descendants_with_tokens().any(|element| {
                matches!(
                    element.kind(),
                    SyntaxKind::KwBinding | SyntaxKind::BindingConnectorDeclaration
                )
            })
        }),
        "a binding connector's prefix holds a `binding` keyword or declaration, at {:?}",
        node.text_range()
    );
    // Neither the prefix nor the declaration holds a body. A `BindingConnectorDeclaration`
    // is a `FeatureDeclaration` and `ConnectorEndMember`s (8.2.5.5.2); a declaration is an
    // identification, a multiplicity and specialization parts naming types and features
    // (8.2.4.3.1), and a connector end a cross multiplicity, a name and a reference
    // (8.2.5.5.1), so none of them owns a `TypeBody`, and the prefix is covered above.
    // This makes `body()` reading descendants equivalent: those two are the only slots
    // before the body in preorder. Only those two are scanned, never the body.
    assert!(
        !prefix.iter().chain(declaration.iter()).any(|slot| {
            slot.descendants()
                .any(|below| below.kind() == SyntaxKind::TypeBody)
        }),
        "a binding connector's prefix or declaration holds a body, at {:?}",
        node.text_range()
    );
    (prefix, keyword, declaration, body)
}

/// What `BindingConnector` must satisfy at every node, whatever the tree (`KerML`
/// 8.2.5.5.2). Every slot is raw, having no view yet, and the keyword is a token.
fn assert_binding_connector_accessor(node: &SyntaxNode) {
    let is_binding_connector = node.kind() == SyntaxKind::BindingConnector;
    let cast = BindingConnector::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_binding_connector,
        "BindingConnector::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(binding_connector) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        binding_connector.syntax(),
        node,
        "BindingConnector::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            binding_connector.prefix(),
            binding_connector.binding_keyword(),
            binding_connector.declaration(),
            binding_connector.body(),
        )
    };
    assert_eq!(
        read(),
        binding_connector_slots(node),
        "a BindingConnector accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a BindingConnector accessor disagreed with itself between two calls"
    );
}

/// A comment's slots in order: `comment`, the identification, `about`, the annotations,
/// `locale`, the locale string and the body.
type CommentSlots = (
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Vec<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
);

/// A comment's slots, re-derived by position, asserting the shape (`SysML` 8.2.2.4.2). The
/// body is a `RegularComment`, which is trivia elsewhere and a token of this node here, so
/// it is kept while the rest of the trivia is skipped.
fn comment_slots(node: &SyntaxNode) -> CommentSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| {
            element.kind() == SyntaxKind::RegularComment || !sv2_syntax::is_trivia(element.kind())
        })
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let keyword = take(SyntaxKind::KwComment).and_then(SyntaxElement::into_token);
    let mut identification = None;
    let mut about = None;
    let mut annotations = Vec::new();
    if keyword.is_some() {
        identification = take(SyntaxKind::Identification).and_then(SyntaxElement::into_node);
        about = take(SyntaxKind::KwAbout).and_then(SyntaxElement::into_token);
        if about.is_some() {
            annotations.extend(take(SyntaxKind::Annotation).and_then(SyntaxElement::into_node));
            while take(SyntaxKind::Comma).is_some() {
                annotations.extend(take(SyntaxKind::Annotation).and_then(SyntaxElement::into_node));
            }
        }
    }
    let locale_keyword = take(SyntaxKind::KwLocale).and_then(SyntaxElement::into_token);
    let locale = locale_keyword
        .as_ref()
        .and_then(|_| take(SyntaxKind::StringValue))
        .and_then(SyntaxElement::into_token);
    let body = take(SyntaxKind::RegularComment).and_then(SyntaxElement::into_token);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        left.is_empty() && keyword.is_some() == identification.is_some(),
        "a comment is an optional header with its identification, a locale and a body, \
         at {:?}; left over: {left:?}",
        node.text_range()
    );
    // No child node holds one of the comment's slots. The child nodes are the
    // `Identification`, which holds names (8.2.2.2), and the `Annotation`s, each a
    // `QualifiedName` (8.2.2.4.1); neither can write a comment's keyword, locale, body or
    // annotation. This makes the tokens, and `annotations()`, read from descendants
    // equivalent. Only those child nodes are scanned.
    assert!(
        !node.children().any(|child| {
            child.descendants_with_tokens().skip(1).any(|element| {
                matches!(
                    element.kind(),
                    SyntaxKind::KwComment
                        | SyntaxKind::KwAbout
                        | SyntaxKind::KwLocale
                        | SyntaxKind::StringValue
                        | SyntaxKind::RegularComment
                        | SyntaxKind::Annotation
                )
            })
        }),
        "a comment's identification or annotation holds one of the comment's slots, at {:?}",
        node.text_range()
    );
    (
        keyword,
        identification,
        about,
        annotations,
        locale_keyword,
        locale,
        body,
    )
}

/// What `Comment` must satisfy at every node, whatever the tree (`SysML` 8.2.2.4.2, `KerML`
/// 8.2.3.3.2). The identification is typed; the annotations are raw, having no view yet;
/// the keywords, the locale and the body are tokens.
fn assert_comment_accessor(node: &SyntaxNode) {
    let is_comment = node.kind() == SyntaxKind::Comment;
    let cast = Comment::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_comment,
        "Comment::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(comment) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        comment.syntax(),
        node,
        "Comment::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position, the annotations in order.
    let read = || {
        (
            comment.comment_keyword(),
            comment
                .identification()
                .map(|identification| identification.syntax().clone()),
            comment.about_keyword(),
            comment.annotations().collect::<Vec<_>>(),
            comment.locale_keyword(),
            comment.locale(),
            comment.body(),
        )
    };
    assert_eq!(
        read(),
        comment_slots(node),
        "a Comment accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Comment accessor disagreed with itself between two calls"
    );
}

/// A documentation comment's slots in order: `doc`, the identification, `locale`, the
/// locale string and the body.
type DocumentationSlots = (
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
);

/// A documentation comment's slots, re-derived by position, asserting the shape (`SysML`
/// 8.2.2.4.2). The body is a `RegularComment`, kept while the rest of the trivia is
/// skipped, as in `comment_slots`.
fn documentation_slots(node: &SyntaxNode) -> DocumentationSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| {
            element.kind() == SyntaxKind::RegularComment || !sv2_syntax::is_trivia(element.kind())
        })
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let keyword = take(SyntaxKind::KwDoc).and_then(SyntaxElement::into_token);
    let identification = take(SyntaxKind::Identification).and_then(SyntaxElement::into_node);
    let locale_keyword = take(SyntaxKind::KwLocale).and_then(SyntaxElement::into_token);
    let locale = locale_keyword
        .as_ref()
        .and_then(|_| take(SyntaxKind::StringValue))
        .and_then(SyntaxElement::into_token);
    let body = take(SyntaxKind::RegularComment).and_then(SyntaxElement::into_token);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        keyword.is_some() && identification.is_some() && left.is_empty(),
        "a documentation comment is `doc`, an identification, a locale and a body, at \
         {:?}; left over: {left:?}",
        node.text_range()
    );
    // The identification holds none of the slots' tokens: it is an optional `<` NAME `>`
    // and an optional NAME (8.2.2.2), and a NAME is a `BasicName` or an `UnrestrictedName`,
    // never a keyword, a string or a comment (`KerML` 8.2.2.3). This makes the tokens read
    // from descendants equivalent. Only the identification is scanned.
    assert!(
        !identification.iter().any(|identification| {
            identification.descendants_with_tokens().any(|element| {
                matches!(
                    element.kind(),
                    SyntaxKind::KwDoc
                        | SyntaxKind::KwLocale
                        | SyntaxKind::StringValue
                        | SyntaxKind::RegularComment
                )
            })
        }),
        "a documentation comment's identification holds one of its slots, at {:?}",
        node.text_range()
    );
    (keyword, identification, locale_keyword, locale, body)
}

/// What `Documentation` must satisfy at every node, whatever the tree (`SysML` 8.2.2.4.2,
/// `KerML` 8.2.3.3.2). The identification is typed; the keywords, the locale and the body
/// are tokens.
fn assert_documentation_accessor(node: &SyntaxNode) {
    let is_documentation = node.kind() == SyntaxKind::Documentation;
    let cast = Documentation::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_documentation,
        "Documentation::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(documentation) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        documentation.syntax(),
        node,
        "Documentation::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            documentation.doc_keyword(),
            documentation
                .identification()
                .map(|identification| identification.syntax().clone()),
            documentation.locale_keyword(),
            documentation.locale(),
            documentation.body(),
        )
    };
    assert_eq!(
        read(),
        documentation_slots(node),
        "a Documentation accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a Documentation accessor disagreed with itself between two calls"
    );
}

/// A textual representation's slots in order: `rep`, the identification, `language`,
/// the language name and the body.
type TextualRepresentationSlots = (
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
    Option<SyntaxToken>,
);

/// A textual representation's slots, re-derived by position, asserting the shape (`SysML`
/// 8.2.2.4.3). The body is a `RegularComment`, kept while the rest of the trivia is
/// skipped, as in `comment_slots`.
fn textual_representation_slots(node: &SyntaxNode) -> TextualRepresentationSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| {
            element.kind() == SyntaxKind::RegularComment || !sv2_syntax::is_trivia(element.kind())
        })
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let rep = take(SyntaxKind::KwRep).and_then(SyntaxElement::into_token);
    // The identification is written only inside the `( 'rep' Identification )?` header.
    let identification = rep
        .as_ref()
        .and_then(|_| take(SyntaxKind::Identification))
        .and_then(SyntaxElement::into_node);
    let language_keyword = take(SyntaxKind::KwLanguage).and_then(SyntaxElement::into_token);
    let language = take(SyntaxKind::StringValue).and_then(SyntaxElement::into_token);
    let body = take(SyntaxKind::RegularComment).and_then(SyntaxElement::into_token);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        rep.is_some() == identification.is_some() && left.is_empty(),
        "a textual representation is `rep` and an identification together or neither, then \
         `language`, a name and a body, at {:?}; left over: {left:?}",
        node.text_range()
    );
    // The identification holds none of the slots' tokens: it is an optional `<` NAME `>`
    // and an optional NAME (8.2.2.2), and a NAME is a `BasicName` or an `UnrestrictedName`,
    // never a keyword, a string or a comment (`KerML` 8.2.2.3). This makes the tokens read
    // from descendants equivalent. Only the identification is scanned.
    assert!(
        !identification.iter().any(|identification| {
            identification.descendants_with_tokens().any(|element| {
                matches!(
                    element.kind(),
                    SyntaxKind::KwRep
                        | SyntaxKind::KwLanguage
                        | SyntaxKind::StringValue
                        | SyntaxKind::RegularComment
                )
            })
        }),
        "a textual representation's identification holds one of its slots, at {:?}",
        node.text_range()
    );
    (rep, identification, language_keyword, language, body)
}

/// What `TextualRepresentation` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.4.3, `KerML` 8.2.3.3.3). The identification is typed; the keywords, the language
/// name and the body are tokens.
fn assert_textual_representation_accessor(node: &SyntaxNode) {
    let is_representation = node.kind() == SyntaxKind::TextualRepresentation;
    let cast = TextualRepresentation::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        is_representation,
        "TextualRepresentation::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(representation) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        representation.syntax(),
        node,
        "TextualRepresentation::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            representation.rep_keyword(),
            representation
                .identification()
                .map(|identification| identification.syntax().clone()),
            representation.language_keyword(),
            representation.language(),
            representation.body(),
        )
    };
    assert_eq!(
        read(),
        textual_representation_slots(node),
        "a TextualRepresentation accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a TextualRepresentation accessor disagreed with itself between two calls"
    );
}

/// Every per-kind assertion for the namespace layer: the root, members, imports, names and annotations, at one node.
fn assert_namespace_layer_accessors(node: &SyntaxNode) {
    assert_root_namespace_accessor(node);
    assert_identification_accessor(node);
    assert_package_declaration_accessor(node);
    assert_package_body_accessor(node);
    assert_import_accessor(node);
    assert_package_member_accessor(node);
    assert_alias_member_accessor(node);
    assert_member_prefix_accessor(node);
    assert_element_filter_member_accessor(node);
    assert_qualified_name_accessor(node);
    assert_visibility_indicator_accessor(node);
    assert_import_declaration_accessor(node);
    assert_relationship_body_accessor(node);
    assert_namespace_feature_member_accessor(node);
    assert_non_feature_member_accessor(node);
    assert_package_accessor(node);
    assert_library_package_accessor(node);
    assert_membership_import_accessor(node);
    assert_namespace_import_accessor(node);
    assert_filter_package_accessor(node);
    assert_owned_annotation_accessor(node);
    assert_comment_accessor(node);
    assert_documentation_accessor(node);
    assert_textual_representation_accessor(node);
}

/// Every per-kind assertion for the definitions, their prefixes, and the nodes they own, at one node.
fn assert_definition_layer_accessors(node: &SyntaxNode) {
    assert_occurrence_definition_prefix_accessor(node);
    assert_definition_prefix_accessor(node);
    assert_basic_definition_prefix_accessor(node);
    assert_empty_multiplicity_member_accessor(node);
    assert_definition_accessor(node);
    assert_definition_declaration_accessor(node);
    assert_part_definition_accessor(node);
    assert_attribute_definition_accessor(node);
    assert_occurrence_definition_accessor(node);
    assert_item_definition_accessor(node);
    assert_connection_definition_accessor(node);
    assert_flow_definition_accessor(node);
    assert_allocation_definition_accessor(node);
    assert_rendering_definition_accessor(node);
    assert_port_definition_accessor(node);
    assert_individual_definition_accessor(node);
    assert_requirement_definition_accessor(node);
    assert_requirement_body_accessor(node);
    assert_concern_definition_accessor(node);
    assert_view_definition_accessor(node);
    assert_view_definition_body_accessor(node);
    assert_action_body_accessor(node);
    assert_calculation_body_accessor(node);
    assert_case_body_accessor(node);
    assert_viewpoint_definition_accessor(node);
    assert_constraint_definition_accessor(node);
    assert_calculation_definition_accessor(node);
    assert_action_definition_accessor(node);
    assert_analysis_case_definition_accessor(node);
    assert_verification_case_definition_accessor(node);
    assert_use_case_definition_accessor(node);
    assert_enumeration_definition_accessor(node);
    assert_dependency_accessor(node);
    assert_state_definition_accessor(node);
    assert_metadata_definition_accessor(node);
    assert_extended_definition_accessor(node);
    assert_interface_definition_accessor(node);
    assert_conjugated_port_definition_accessor(node);
    assert_conjugated_port_definition_member_accessor(node);
}

/// Every per-kind assertion for the `KerML` core layer: features and the kinds built on them
/// (`KerML` 8.2.4-8.2.5), at one node.
fn assert_core_layer_accessors(node: &SyntaxNode) {
    assert_feature_accessor(node);
    assert_step_accessor(node);
    assert_connector_accessor(node);
    assert_succession_accessor(node);
    assert_succession_as_usage_accessor(node);
    assert_binding_connector_as_usage_accessor(node);
    assert_binding_connector_accessor(node);
}

/// Every per-kind assertion for the expression layer (`KerML` 8.2.5.8), at one node.
fn assert_expression_layer_accessors(node: &SyntaxNode) {
    assert_conditional_expression_accessor(node);
    assert_conditional_binary_operator_expression_accessor(node);
    assert_binary_operator_expression_accessor(node);
    assert_unary_operator_expression_accessor(node);
    assert_classification_expression_accessor(node);
    assert_metaclassification_expression_accessor(node);
    assert_extent_expression_accessor(node);
}

fn sweep(paths: Vec<std::path::PathBuf>) -> usize {
    let mut visited = 0;
    for path in paths {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let root = trees::tree(&source, trees::language_of(&path));
        for node in root.descendants() {
            assert_node_invariants(&node);
            assert_namespace_layer_accessors(&node);
            assert_definition_layer_accessors(&node);
            assert_expression_layer_accessors(&node);
            assert_core_layer_accessors(&node);
            visited += 1;
        }
    }
    visited
}

#[test]
fn every_corpus_tree_holds_the_node_invariants() {
    let visited = sweep(trees::corpus_files());
    assert!(
        visited > 0,
        "the corpus produced no nodes; is vendor/corpus populated?"
    );
}

#[test]
fn every_rejection_tree_holds_the_node_invariants() {
    let visited = sweep(trees::rejection_files());
    assert!(visited > 0, "the rejection set produced no nodes");
}

/// A `RequirementBody`'s own `;`, `{` and `}`, each re-derived by its position in the
/// node's own tokens, which are asserted to be one of nothing (neither alternative
/// written), `;`, `{` (unclosed) or `{` `}` (`SysML` 8.2.2.21.1, with `requirement_body` in
/// `crates/sv2-syntax/src/parser/requirement.rs` for the two recovery shapes). At most one
/// of each is what makes the view's token helper taking the last an equivalent mutation.
fn requirement_body_tokens(node: &SyntaxNode) -> [Option<SyntaxToken>; 3] {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = tokens.iter().map(SyntaxToken::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon | SyntaxKind::LBrace]
                | [SyntaxKind::LBrace, SyntaxKind::RBrace]
        ),
        "a RequirementBody's own tokens are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let at = |index: usize, kind: SyntaxKind| {
        tokens
            .get(index)
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    [
        at(0, SyntaxKind::Semicolon),
        at(0, SyntaxKind::LBrace),
        at(1, SyntaxKind::RBrace),
    ]
}

/// What `RequirementBody` must satisfy at every node, whatever the tree: the cast
/// contract; the differential against [`requirement_body_tokens`], which asserts the
/// token shape; that every item stands after the `{` and before the `}`, and none in the
/// `;` form or the empty one; that `items()` is exactly the node's children, recovery
/// `Error` nodes included (ADR-0002); and that every accessor answers the same twice.
fn assert_requirement_body_accessor(node: &SyntaxNode) {
    let view = RequirementBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::RequirementBody,
        "RequirementBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "RequirementBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let read = || {
        (
            [
                view.semicolon_token(),
                view.l_brace_token(),
                view.r_brace_token(),
            ],
            view.items().collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        read(),
        (
            requirement_body_tokens(node),
            node.children().collect::<Vec<_>>()
        ),
        "a RequirementBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    let items_inside = node.children().all(|item| {
        let range = item.text_range();
        view.l_brace_token()
            .is_some_and(|brace| brace.text_range().end() <= range.start())
            && view
                .r_brace_token()
                .is_none_or(|brace| range.end() <= brace.text_range().start())
    });
    assert!(
        items_inside,
        "a RequirementBody item stands outside its braces, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a RequirementBody accessor disagreed with itself between two calls"
    );
}

/// A `ViewDefinitionBody`'s own `;`, `{` and `}`, each re-derived by its position in the
/// node's own tokens, which are asserted to be one of nothing (neither alternative
/// written), `;`, `{` (unclosed) or `{` `}` (`SysML` 8.2.2.26.1, with `braced_body` in
/// `crates/sv2-syntax/src/parser/body.rs` for the two recovery shapes). At most one
/// of each is what makes the view's token helper taking the last an equivalent mutation.
fn view_definition_body_tokens(node: &SyntaxNode) -> [Option<SyntaxToken>; 3] {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = tokens.iter().map(SyntaxToken::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon | SyntaxKind::LBrace]
                | [SyntaxKind::LBrace, SyntaxKind::RBrace]
        ),
        "a ViewDefinitionBody's own tokens are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let at = |index: usize, kind: SyntaxKind| {
        tokens
            .get(index)
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    [
        at(0, SyntaxKind::Semicolon),
        at(0, SyntaxKind::LBrace),
        at(1, SyntaxKind::RBrace),
    ]
}

/// What `ViewDefinitionBody` must satisfy at every node, whatever the tree: the cast
/// contract; the differential against [`view_definition_body_tokens`], which asserts the
/// token shape; that every item stands after the `{` and before the `}`, and none in the
/// `;` form or the empty one; that `items()` is exactly the node's children, recovery
/// `Error` nodes included (ADR-0002); and that every accessor answers the same twice.
fn assert_view_definition_body_accessor(node: &SyntaxNode) {
    let view = ViewDefinitionBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ViewDefinitionBody,
        "ViewDefinitionBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ViewDefinitionBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let read = || {
        (
            [
                view.semicolon_token(),
                view.l_brace_token(),
                view.r_brace_token(),
            ],
            view.items().collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        read(),
        (
            view_definition_body_tokens(node),
            node.children().collect::<Vec<_>>()
        ),
        "a ViewDefinitionBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    let items_inside = node.children().all(|item| {
        let range = item.text_range();
        view.l_brace_token()
            .is_some_and(|brace| brace.text_range().end() <= range.start())
            && view
                .r_brace_token()
                .is_none_or(|brace| range.end() <= brace.text_range().start())
    });
    assert!(
        items_inside,
        "a ViewDefinitionBody item stands outside its braces, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a ViewDefinitionBody accessor disagreed with itself between two calls"
    );
}

/// A succession usage's slots in order: the prefix, `succession`, the declaration,
/// `first`, the source end, `then`, the target end and the body.
type SuccessionAsUsageSlots = (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
);

/// A succession usage's slots, re-derived by position, asserting the shape: the prefix,
/// `succession` and the declaration together or not at all, `first`, an end, `then`, an
/// end and the body, each once (`SysML` 8.2.2.13.3). `first` and `then` are asserted
/// present: `at_succession_as_usage` (`crates/sv2-syntax/src/parser/succession.rs`)
/// begins the node only where both are written.
fn succession_as_usage_slots(node: &SyntaxNode) -> SuccessionAsUsageSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::UsagePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwSuccession).and_then(SyntaxElement::into_token);
    let declaration = take(SyntaxKind::UsageDeclaration).and_then(SyntaxElement::into_node);
    let first = take(SyntaxKind::KwFirst).and_then(SyntaxElement::into_token);
    let source = take(SyntaxKind::ConnectorEndMember).and_then(SyntaxElement::into_node);
    let then = take(SyntaxKind::KwThen).and_then(SyntaxElement::into_token);
    let target = take(SyntaxKind::ConnectorEndMember).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::UsageBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some()
            && keyword.is_some() == declaration.is_some()
            && first.is_some()
            && source.is_some()
            && then.is_some()
            && target.is_some()
            && body.is_some()
            && left.is_empty(),
        "a succession usage is a prefix, an optional `succession` and declaration, `first`, \
         an end, `then`, an end and a body, at {:?}; left over: {left:?}",
        node.text_range()
    );
    // The prefix, the declaration and the source end hold no `succession`, `first` or
    // `then` keyword and no connector end. A prefix is `ref`, `end` and a cross feature,
    // and `#` keywords; a cross feature and a declaration are an identification and
    // specialization parts naming types and features, with multiplicity bounds that are
    // literals or references (`SysML` 8.2.2.6.2, `KerML` 8.2.5.11); a connector end is a
    // cross multiplicity, a name and a reference (8.2.2.13.1). None of them can write
    // one. This makes the view's own-token helper reading descendant tokens, and its ends
    // reading descendants, equivalent: those three are the only slots before the target
    // end and the `then` in preorder. Only those three are scanned, never the body.
    //
    // A `UsageDeclaration` is NOT excluded from the prefix: a cross feature has one, so
    // `declaration()` reading descendants is observable, and a hand-written case in
    // `tests/positive.rs` catches it.
    assert!(
        !prefix
            .iter()
            .chain(declaration.iter())
            .chain(source.iter())
            .any(|slot| {
                // `skip(1)`: the scan starts at the slot itself, and a source end is one.
                slot.descendants_with_tokens().skip(1).any(|element| {
                    matches!(
                        element.kind(),
                        SyntaxKind::KwSuccession
                            | SyntaxKind::KwFirst
                            | SyntaxKind::KwThen
                            | SyntaxKind::ConnectorEndMember
                    )
                })
            }),
        "a succession usage's prefix, declaration or source end holds a keyword or an end \
         of its own, at {:?}",
        node.text_range()
    );
    (
        prefix,
        keyword,
        declaration,
        first,
        source,
        then,
        target,
        body,
    )
}

/// What `SuccessionAsUsage` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.13.3). Every slot is raw, having no view yet, and the keywords are tokens.
fn assert_succession_as_usage_accessor(node: &SyntaxNode) {
    let cast = SuccessionAsUsage::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        node.kind() == SyntaxKind::SuccessionAsUsage,
        "SuccessionAsUsage::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(succession) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        succession.syntax(),
        node,
        "SuccessionAsUsage::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            succession.prefix(),
            succession.succession_keyword(),
            succession.declaration(),
            succession.first_keyword(),
            succession.source_end(),
            succession.then_keyword(),
            succession.target_end(),
            succession.body(),
        )
    };
    assert_eq!(
        read(),
        succession_as_usage_slots(node),
        "a SuccessionAsUsage accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a SuccessionAsUsage accessor disagreed with itself between two calls"
    );
}

/// A binding usage's slots in order: the prefix, `binding`, the declaration, `bind`, the
/// source end, `=`, the target end and the body.
type BindingConnectorAsUsageSlots = (
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxToken>,
    Option<SyntaxNode>,
    Option<SyntaxNode>,
);

/// A binding usage's slots, re-derived by position, asserting the shape: the prefix,
/// `binding` and the declaration together or not at all, `bind`, an end, `=`, an end and
/// the body, each at most once (`SysML` 8.2.2.13.2). `bind` and `=` are NOT asserted
/// present: `at_binding_connector_as_usage` (`crates/sv2-syntax/src/parser/connection.rs`)
/// begins the node on `binding` alone, and the rejection corpus writes both a binding with
/// no `bind` and one with no `=`. Both ends ARE asserted present, because
/// `connector_end_member` opens its node before it reads anything.
fn binding_connector_as_usage_slots(node: &SyntaxNode) -> BindingConnectorAsUsageSlots {
    let mut rest = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .peekable();
    let mut take = |kind: SyntaxKind| rest.next_if(|element| element.kind() == kind);
    let prefix = take(SyntaxKind::UsagePrefix).and_then(SyntaxElement::into_node);
    let keyword = take(SyntaxKind::KwBinding).and_then(SyntaxElement::into_token);
    let declaration = take(SyntaxKind::UsageDeclaration).and_then(SyntaxElement::into_node);
    let bind = take(SyntaxKind::KwBind).and_then(SyntaxElement::into_token);
    let source = take(SyntaxKind::ConnectorEndMember).and_then(SyntaxElement::into_node);
    let eq = take(SyntaxKind::Eq).and_then(SyntaxElement::into_token);
    let target = take(SyntaxKind::ConnectorEndMember).and_then(SyntaxElement::into_node);
    let body = take(SyntaxKind::UsageBody).and_then(SyntaxElement::into_node);
    let left: Vec<SyntaxKind> = rest.map(|element| element.kind()).collect();
    assert!(
        prefix.is_some()
            && keyword.is_some() == declaration.is_some()
            && source.is_some()
            && target.is_some()
            && body.is_some()
            && left.is_empty(),
        "a binding usage is a prefix, an optional `binding` and declaration, `bind`, an end, \
         `=`, an end and a body, at {:?}; left over: {left:?}",
        node.text_range()
    );
    // The prefix, the declaration and the source end hold no `binding`, `bind` or `=` and
    // no connector end. A prefix is `ref`, `end` and a cross feature, and `#` keywords; a
    // cross feature and a declaration are an identification and specialization parts
    // naming types and features, with multiplicity bounds that are literals or references
    // (`SysML` 8.2.2.6.2, `KerML` 8.2.5.11); a connector end is a cross multiplicity, a
    // name and a reference (8.2.2.13.1). None of them can write one. This makes the
    // view's own-token helper reading descendant tokens, and its ends reading
    // descendants, equivalent when each keyword is written: those three are the only
    // slots before the target end and the `=` in preorder. Only those three are scanned,
    // never the body.
    //
    // A `UsageDeclaration` is NOT excluded from the prefix: a cross feature has one, so
    // `declaration()` reading descendants is observable, and a hand-written case in
    // `tests/positive.rs` catches it.
    assert!(
        !prefix
            .iter()
            .chain(declaration.iter())
            .chain(source.iter())
            .any(|slot| {
                // `skip(1)`: the scan starts at the slot itself, and a source end is one.
                slot.descendants_with_tokens().skip(1).any(|element| {
                    matches!(
                        element.kind(),
                        SyntaxKind::KwBinding
                            | SyntaxKind::KwBind
                            | SyntaxKind::Eq
                            | SyntaxKind::ConnectorEndMember
                    )
                })
            }),
        "a binding usage's prefix, declaration or source end holds a keyword or an end of \
         its own, at {:?}",
        node.text_range()
    );
    (prefix, keyword, declaration, bind, source, eq, target, body)
}

/// What `BindingConnectorAsUsage` must satisfy at every node, whatever the tree (`SysML`
/// 8.2.2.13.2). Every slot is raw, having no view yet, and the keywords are tokens.
fn assert_binding_connector_as_usage_accessor(node: &SyntaxNode) {
    let cast = BindingConnectorAsUsage::cast(node.clone());
    assert_eq!(
        cast.is_some(),
        node.kind() == SyntaxKind::BindingConnectorAsUsage,
        "BindingConnectorAsUsage::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(binding) = cast else {
        return;
    };

    // (a) round trip.
    assert_eq!(
        binding.syntax(),
        node,
        "BindingConnectorAsUsage::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );

    // (b) the shape, and (c) the differential: each accessor returns exactly the slot
    // re-derived by position.
    let read = || {
        (
            binding.prefix(),
            binding.binding_keyword(),
            binding.declaration(),
            binding.bind_keyword(),
            binding.source_end(),
            binding.eq_token(),
            binding.target_end(),
            binding.body(),
        )
    };
    assert_eq!(
        read(),
        binding_connector_as_usage_slots(node),
        "a BindingConnectorAsUsage accessor disagrees with the slot written, at {:?}",
        node.text_range()
    );

    // (d) idempotent.
    assert_eq!(
        read(),
        read(),
        "a BindingConnectorAsUsage accessor disagreed with itself between two calls"
    );
}

/// An `ActionBody`'s own `;`, `{` and `}`, each re-derived by its position in the
/// node's own tokens, which are asserted to be one of nothing (neither alternative
/// written), `;`, `{` (unclosed) or `{` `}` (`SysML` 8.2.2.17.1, with `action_body` in
/// `crates/sv2-syntax/src/parser/action.rs` for the two recovery shapes). At most one
/// of each is what makes the view's token helper taking the last an equivalent mutation.
fn action_body_tokens(node: &SyntaxNode) -> [Option<SyntaxToken>; 3] {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = tokens.iter().map(SyntaxToken::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon | SyntaxKind::LBrace]
                | [SyntaxKind::LBrace, SyntaxKind::RBrace]
        ),
        "a ActionBody's own tokens are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let at = |index: usize, kind: SyntaxKind| {
        tokens
            .get(index)
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    [
        at(0, SyntaxKind::Semicolon),
        at(0, SyntaxKind::LBrace),
        at(1, SyntaxKind::RBrace),
    ]
}

/// What `ActionBody` must satisfy at every node, whatever the tree: the cast
/// contract; the differential against [`action_body_tokens`], which asserts the
/// token shape; that every item stands after the `{` and before the `}`, and none in the
/// `;` form or the empty one; that `items()` is exactly the node's children, recovery
/// `Error` nodes included (ADR-0002); and that every accessor answers the same twice.
fn assert_action_body_accessor(node: &SyntaxNode) {
    let view = ActionBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::ActionBody,
        "ActionBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "ActionBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let read = || {
        (
            [
                view.semicolon_token(),
                view.l_brace_token(),
                view.r_brace_token(),
            ],
            view.items().collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        read(),
        (
            action_body_tokens(node),
            node.children().collect::<Vec<_>>()
        ),
        "a ActionBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    let items_inside = node.children().all(|item| {
        let range = item.text_range();
        view.l_brace_token()
            .is_some_and(|brace| brace.text_range().end() <= range.start())
            && view
                .r_brace_token()
                .is_none_or(|brace| range.end() <= brace.text_range().start())
    });
    assert!(
        items_inside,
        "a ActionBody item stands outside its braces, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a ActionBody accessor disagreed with itself between two calls"
    );
}

/// A `CalculationBody`'s own `;`, `{`, body part and `}`, each re-derived by its position
/// among the node's own elements, which are asserted to be one of nothing (neither
/// alternative written), `;`, `{` and a part (unclosed), or `{`, a part and `}` (`SysML`
/// 8.2.2.19, with `calculation_body` and `braced_calculation_body` in
/// `crates/sv2-syntax/src/parser/calculation.rs` for the two recovery shapes). At most one
/// of each is what makes the view's token helper taking the last an equivalent mutation.
fn calculation_body_slots(node: &SyntaxNode) -> ([Option<SyntaxToken>; 3], Option<SyntaxNode>) {
    let elements: Vec<SyntaxElement> = node
        .children_with_tokens()
        .filter(|element| !sv2_syntax::is_trivia(element.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = elements.iter().map(SyntaxElement::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon]
                | [SyntaxKind::LBrace, SyntaxKind::CalculationBodyPart]
                | [
                    SyntaxKind::LBrace,
                    SyntaxKind::CalculationBodyPart,
                    SyntaxKind::RBrace
                ]
        ),
        "a CalculationBody's own elements are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let token = |index: usize, kind: SyntaxKind| {
        elements
            .get(index)
            .and_then(|element| element.as_token())
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    (
        [
            token(0, SyntaxKind::Semicolon),
            token(0, SyntaxKind::LBrace),
            token(2, SyntaxKind::RBrace),
        ],
        elements
            .get(1)
            .and_then(|element| element.as_node())
            .cloned(),
    )
}

/// What `CalculationBody` must satisfy at every node, whatever the tree: the cast
/// contract; the differential against [`calculation_body_slots`], which asserts the
/// shape; and that every accessor answers the same twice. The body part is raw, having no
/// view yet; the punctuation is tokens.
fn assert_calculation_body_accessor(node: &SyntaxNode) {
    let view = CalculationBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::CalculationBody,
        "CalculationBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "CalculationBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let read = || {
        (
            [
                view.semicolon_token(),
                view.l_brace_token(),
                view.r_brace_token(),
            ],
            view.body_part(),
        )
    };
    assert_eq!(
        read(),
        calculation_body_slots(node),
        "a CalculationBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a CalculationBody accessor disagreed with itself between two calls"
    );
}

/// A `CaseBody`'s own `;`, `{` and `}`, each re-derived by its position in the node's own
/// tokens, which are asserted to be one of nothing (neither alternative written), `;`, `{`
/// (unclosed) or `{` `}` (`SysML` 8.2.2.22, with `case_body` in
/// `crates/sv2-syntax/src/parser/case.rs` for the two recovery shapes). At most one of
/// each is what makes the view's token helper taking the last an equivalent mutation.
fn case_body_tokens(node: &SyntaxNode) -> [Option<SyntaxToken>; 3] {
    let tokens: Vec<SyntaxToken> = node
        .children_with_tokens()
        .filter_map(SyntaxElement::into_token)
        .filter(|token| !sv2_syntax::is_trivia(token.kind()))
        .collect();
    let kinds: Vec<SyntaxKind> = tokens.iter().map(SyntaxToken::kind).collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [] | [SyntaxKind::Semicolon | SyntaxKind::LBrace]
                | [SyntaxKind::LBrace, SyntaxKind::RBrace]
        ),
        "a CaseBody's own tokens are not the production's, at {:?}: {kinds:?}",
        node.text_range()
    );
    let at = |index: usize, kind: SyntaxKind| {
        tokens
            .get(index)
            .filter(|token| token.kind() == kind)
            .cloned()
    };
    [
        at(0, SyntaxKind::Semicolon),
        at(0, SyntaxKind::LBrace),
        at(1, SyntaxKind::RBrace),
    ]
}

/// A `CaseBody`'s items and result expression, re-derived by position: the result
/// expression is the last child node when it is a `ResultExpressionMember`, and the items
/// are every child node before it. Asserted: no other child is a `ResultExpressionMember`
/// (`SysML` 8.2.2.22 writes it once, after the items, and `case_body` builds it only after
/// the item run ends). That is what makes the view's `items()` filtering the kind out
/// equal to taking every child but the last, and its `result_expression_member()` taking
/// the first of the kind equivalent to taking the last.
fn case_body_parts(node: &SyntaxNode) -> (Vec<SyntaxNode>, Option<SyntaxNode>) {
    let mut items: Vec<SyntaxNode> = node.children().collect();
    let result = items
        .last()
        .filter(|last| last.kind() == SyntaxKind::ResultExpressionMember)
        .cloned();
    if result.is_some() {
        items.pop();
    }
    assert!(
        items
            .iter()
            .all(|item| item.kind() != SyntaxKind::ResultExpressionMember),
        "a CaseBody holds a result expression before its last child, at {:?}",
        node.text_range()
    );
    // No item is a recovery `Error`: `at_result_expression`
    // (`crates/sv2-syntax/src/parser/calculation.rs`) ends the item run at anything that
    // cannot start a `CaseBodyItem` (`SysML` 8.2.2.22) and hands it to the result
    // expression, so the body loop never recovers between the braces. This is what makes
    // the view's `items()` filtering `Error` out an equivalent mutation. Only the body's
    // direct children are read, never below them.
    assert!(
        items.iter().all(|item| item.kind() != SyntaxKind::Error),
        "a CaseBody holds a recovery Error among its items, at {:?}",
        node.text_range()
    );
    (items, result)
}

/// What `CaseBody` must satisfy at every node, whatever the tree: the cast contract; the
/// differential against [`case_body_tokens`] and [`case_body_parts`], which assert the
/// shape; that every child stands after the `{` and before the `}`, and none in the `;`
/// form or the empty one; and that every accessor answers the same twice. The items and
/// the result expression are raw, having no views; the punctuation is tokens.
fn assert_case_body_accessor(node: &SyntaxNode) {
    let view = CaseBody::cast(node.clone());
    assert_eq!(
        view.is_some(),
        node.kind() == SyntaxKind::CaseBody,
        "CaseBody::cast disagreed with node.kind() at {:?} {:?}",
        node.kind(),
        node.text_range()
    );
    let Some(view) = view else {
        return;
    };
    assert_eq!(
        view.syntax(),
        node,
        "CaseBody::syntax did not return the node it was cast from, at {:?}",
        node.text_range()
    );
    let read = || {
        (
            [
                view.semicolon_token(),
                view.l_brace_token(),
                view.r_brace_token(),
            ],
            (
                view.items().collect::<Vec<_>>(),
                view.result_expression_member(),
            ),
        )
    };
    assert_eq!(
        read(),
        (case_body_tokens(node), case_body_parts(node)),
        "a CaseBody accessor disagrees with the node's own elements, at {:?}",
        node.text_range()
    );
    let inside = node.children().all(|child| {
        let range = child.text_range();
        view.l_brace_token()
            .is_some_and(|brace| brace.text_range().end() <= range.start())
            && view
                .r_brace_token()
                .is_none_or(|brace| range.end() <= brace.text_range().start())
    });
    assert!(
        inside,
        "a CaseBody child stands outside its braces, at {:?}",
        node.text_range()
    );
    assert_eq!(
        read(),
        read(),
        "a CaseBody accessor disagreed with itself between two calls"
    );
}
