// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `KerML` succession: its prefix, its `succession` keyword, its declaration and its body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One `KerML` succession, a binary connector ordering its ends in time.
///
/// ```text
/// Succession : Succession =
///     FeaturePrefix 'succession' SuccessionDeclaration TypeBody   (KerML 8.2.5.5.3)
/// ```
///
/// `KerML` only: `SysML`'s successions are succession usages (8.2.2.13.3), and no `.sysml`
/// tree holds this kind. `succession flow` is a `SuccessionFlow` (8.2.5.9.2), another
/// kind, and never reaches this node (`at_kerml_succession`,
/// `crates/sv2-syntax/src/parser/kernel.rs`).
///
/// None of the three child slots has a view yet, so the nodes come back raw and the
/// keyword as a token. A succession's body may hold features of its own, so every accessor
/// reads this node's direct children and nothing below them.
// node: Succession
pub struct Succession(SyntaxNode);

impl AstNode for Succession {
    const KIND: SyntaxKind = SyntaxKind::Succession;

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

impl Succession {
    /// The `FeaturePrefix`, a raw node because that kind has no view yet. Built in every
    /// succession, empty when nothing is written before the keyword.
    ///
    /// Reading descendants rather than children cannot be observed: `tests/sweep.rs`
    /// asserts the prefix is the node's first child, so it is the first node found in
    /// preorder too.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeaturePrefix)
    }

    /// The `succession` keyword. `None` only when the parser was brought here without one,
    /// which `expect_keyword` reports.
    ///
    /// Reading descendant tokens cannot be observed, under a fact `tests/sweep.rs`
    /// asserts: the prefix, the only slot before the keyword, holds no `succession`
    /// keyword (a cross feature and a multiplicity bound can write none, `KerML` 8.2.4.3.1
    /// and 8.2.5.11).
    pub fn succession_keyword(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == SyntaxKind::KwSuccession)
    }

    /// The `SuccessionDeclaration`, a raw node because that kind has no view yet. Built in
    /// every succession, empty when nothing is written between the keyword and the body,
    /// as in `succession { ... }`: `succession_declaration` opens the node first. Its
    /// `first` and `then` ends are its own, not this node's.
    ///
    /// Reading descendants cannot be observed, under the same fact: the prefix holds no
    /// `SuccessionDeclaration` either.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::SuccessionDeclaration)
    }

    /// The `TypeBody`, `;` or braces. A raw node, having no view yet. `Some` even when no
    /// body is written, as `Feature::body` is: `type_body` opens the node first.
    ///
    /// Reading descendants cannot be observed, under a fact `tests/sweep.rs` asserts:
    /// neither the prefix nor the declaration, the slots before the body, owns a body
    /// (`KerML` 8.2.4.3.1, 8.2.5.5.1, 8.2.5.5.3). Unlike `Step` and `Connector`, a
    /// succession has no value part, whose expression could own one.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::TypeBody)
    }

    /// This node's first child of `kind`.
    ///
    /// Taking the last instead cannot be observed: `tests/sweep.rs` asserts each slot is
    /// written exactly once, in the clause's order.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
