// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! The declaration of a definition: its identification and its specializations.

use sv2_syntax::{SyntaxKind, SyntaxNode};

use crate::ast_node::AstNode;
use crate::identification::Identification;

/// What a definition declares about itself before its body.
///
/// ```text
/// DefinitionDeclaration : Definition =
///     Identification SubclassificationPart?                     (SysML 8.2.2.6.1)
/// ```
///
/// Held by `Definition`, and directly by the definitions that read a body of their own
/// kind (action, state, calculation, constraint, requirement, concern, case, interface,
/// view, viewpoint, enumeration). `definition_declaration`
/// (`crates/sv2-syntax/src/parser/definition.rs`) always builds the identification, so it
/// is present and zero width after a `def` with no name. It builds the subclassification
/// part only at `:>` or `specializes`.
///
/// The `Identification` is typed. The `SubclassificationPart` has a kind of its own and
/// no view yet, so it is returned raw until it does. The node holds no token of its own
/// but trivia.
// node: DefinitionDeclaration
pub struct DefinitionDeclaration(SyntaxNode);

impl AstNode for DefinitionDeclaration {
    const KIND: SyntaxKind = SyntaxKind::DefinitionDeclaration;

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

impl DefinitionDeclaration {
    /// The `Identification`, first. Always built, and zero width when no name is written.
    ///
    /// Taking the last, or reading descendants, cannot be observed: `tests/sweep.rs`
    /// asserts the node is the identification and at most one subclassification part, and
    /// that the identification holds no node.
    pub fn identification(&self) -> Option<Identification> {
        self.0.children().find_map(Identification::cast)
    }

    /// The `SubclassificationPart`, `:>` or `specializes` and what it names. `None` when
    /// no specialization is written.
    ///
    /// A raw `SyntaxNode` of kind `SubclassificationPart`, because that kind has no view
    /// yet.
    ///
    /// Taking the last, taking the second child, or reading descendants cannot be
    /// observed, under the same two `tests/sweep.rs` assertions as `identification`.
    pub fn subclassification_part(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::SubclassificationPart)
    }
}
