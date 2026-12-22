// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `KerML` connector: its prefix, its `connector` keyword, its declaration in one of
//! three forms, its value and its body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One `KerML` connector, a feature relating other features.
///
/// ```text
/// Connector : Connector =
///     FeaturePrefix 'connector'
///     ( FeatureDeclaration? ValuePart? | ConnectorDeclaration )
///     TypeBody                                                    (KerML 8.2.5.5.1)
/// ConnectorDeclaration = BinaryConnectorDeclaration | NaryConnectorDeclaration
/// ```
///
/// `KerML` only: `SysML`'s connectors are connection usages (8.2.2.13.1), and no `.sysml`
/// tree holds this kind. `ConnectorDeclaration` builds no node of its own; the parser
/// builds a `BinaryConnectorDeclaration` or a `NaryConnectorDeclaration` for whichever
/// alternative matched, and a bare `FeatureDeclaration` for the first alternative
/// (`kerml_connector`, `crates/sv2-syntax/src/parser/kernel.rs`). So `declaration()`
/// returns a raw node whose `kind()` says which form is written (decision
/// `ast-alternative-views`).
///
/// None of the other slots has a view yet, so the nodes come back raw and the keyword as a
/// token. A connector's body may hold features of its own, so every accessor reads this
/// node's direct children and nothing below them.
// node: Connector
pub struct Connector(SyntaxNode);

impl AstNode for Connector {
    const KIND: SyntaxKind = SyntaxKind::Connector;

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

/// The three kinds `declaration()` may return, one per declaration form.
const DECLARATIONS: [SyntaxKind; 3] = [
    SyntaxKind::FeatureDeclaration,
    SyntaxKind::BinaryConnectorDeclaration,
    SyntaxKind::NaryConnectorDeclaration,
];

impl Connector {
    /// The `FeaturePrefix`, a raw node because that kind has no view yet. Built in every
    /// connector, empty when nothing is written before the keyword.
    ///
    /// Reading descendants rather than children cannot be observed: `tests/sweep.rs`
    /// asserts the prefix is the node's first child, so it is the first node found in
    /// preorder too.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeaturePrefix)
    }

    /// The `connector` keyword. `None` only when the parser was brought here without one,
    /// which `expect_keyword` reports.
    ///
    /// Reading descendant tokens cannot be observed, under a fact `tests/sweep.rs`
    /// asserts: the prefix, the only slot before the keyword, holds no `connector`
    /// keyword (a cross feature and a multiplicity bound can write none, `KerML` 8.2.4.3.1
    /// and 8.2.5.11).
    pub fn connector_keyword(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == SyntaxKind::KwConnector)
    }

    /// The declaration, a raw node whose `kind()` is the form written:
    /// `BinaryConnectorDeclaration` (`c from a to b`, or `a to b`),
    /// `NaryConnectorDeclaration` (`c (a, b, c)`), or `FeatureDeclaration` for the first
    /// alternative. `None` when the first alternative writes no declaration, as
    /// `connector = c2 { ... }` does.
    ///
    /// The binary and n-ary forms hold a `FeatureDeclaration` of their own when they
    /// name the connector, which is theirs to answer for, not this node's. Read from the
    /// direct children: a connector with no declaration may own end features in its body
    /// (`connector = c2 { end feature references a; ... }`), whose declarations come later
    /// in preorder, and the sweep sees that tree.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| DECLARATIONS.contains(&child.kind()))
    }

    /// The `ValuePart`, `= e`, `:= e` or `default e`. A raw node, having no view yet.
    /// Only the first alternative writes one.
    pub fn value_part(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ValuePart)
    }

    /// The `TypeBody`, `;` or braces. A raw node, having no view yet. `Some` even when no
    /// body is written, as `Feature::body` is: `type_body` opens the node first.
    ///
    /// Read from the direct children. Reading descendants is not equivalent: a value's
    /// expression may own a feature with a body of its own, which comes first in preorder
    /// (`connector d : C = x.{in y; y};`, `KerML` 8.2.5.8.3). No tree in the repository
    /// writes one (pinned by `tests/corpus_counts.rs`), so the mutation survives the sweep,
    /// and `tests/positive.rs` writes one by hand.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::TypeBody)
    }

    /// This node's first child of `kind`.
    ///
    /// Taking the last instead cannot be observed: `tests/sweep.rs` asserts each slot is
    /// written at most once, in the clause's order. The same assertion makes
    /// `declaration()` taking the last of its three kinds equivalent.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
