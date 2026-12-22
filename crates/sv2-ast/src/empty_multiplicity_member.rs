// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! The membership owning the empty multiplicity an `individual` gives its definition.

use sv2_syntax::{SyntaxKind, SyntaxNode};

use crate::ast_node::AstNode;

/// The owning membership of the multiplicity an individual definition owns.
///
/// ```text
/// EmptyMultiplicityMember : OwningMembership =
///     ownedRelatedElement += EmptyMultiplicity
/// EmptyMultiplicity : Multiplicity = { }                       (SysML 8.2.2.9.1)
/// ```
///
/// Held by `OccurrenceDefinitionPrefix` after its `individual`, and by
/// `IndividualDefinition` last. It writes no text: `empty_multiplicity_member`
/// (`crates/sv2-syntax/src/parser/multiplicity.rs`) builds both nodes, empty, wherever
/// `individual` is read, so the tree carries the element the abstract syntax says is
/// there. A zero-width node is never identified by its range; its owner is read from its
/// ancestors.
// node: EmptyMultiplicityMember
pub struct EmptyMultiplicityMember(SyntaxNode);

impl AstNode for EmptyMultiplicityMember {
    const KIND: SyntaxKind = SyntaxKind::EmptyMultiplicityMember;

    fn cast(node: SyntaxNode) -> Option<Self> {
        if node.kind() == Self::KIND {
            Some(Self(node))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl EmptyMultiplicityMember {
    /// The `EmptyMultiplicity`, the membership's one owned element. Always built, and
    /// zero width like the membership.
    ///
    /// A raw `SyntaxNode` of kind `EmptyMultiplicity`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last, or reading descendants, cannot be
    /// observed: `tests/sweep.rs` asserts the membership holds exactly one child, an
    /// empty `EmptyMultiplicity` with nothing beneath it.
    pub fn empty_multiplicity(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::EmptyMultiplicity)
    }
}
