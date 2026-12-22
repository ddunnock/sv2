// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `SysML` binding usage: its prefix, its optional declaration, its two ends and its
//! body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One binding written as a usage, asserting its two ends equal.
///
/// ```text
/// BindingConnectorAsUsage =
///     UsagePrefix ( 'binding' UsageDeclaration )?
///     'bind' ownedRelationship += ConnectorEndMember
///     '=' ownedRelationship += ConnectorEndMember
///     UsageBody                                                   (SysML 8.2.2.13.2)
/// ```
///
/// Built by `binding_connector_as_usage` (`crates/sv2-syntax/src/parser/connection.rs`).
/// The `binding` keyword and the declaration come together or not at all: "if the
/// declaration part is empty, then the keyword binding may be omitted" (7.13.3), which is
/// the corpus's `bind a = b;`.
///
/// `at_binding_connector_as_usage` begins the node on `binding` or `bind` alone, so `bind`
/// and `=` may be missing from a malformed binding; both ends are always built, because
/// `connector_end_member` opens its node before it reads anything.
///
/// `SysML` only: `KerML`'s bindings are `BindingConnector` nodes (8.2.5.5.2), another
/// view.
///
/// None of the child slots has a view yet, so the nodes come back raw and the keywords as
/// tokens. Both ends are `ConnectorEndMember`s, told apart by position: the one after
/// `bind` is the source, the one after `=` the target. A binding's body may hold bindings
/// of its own, so every accessor reads this node's direct children and nothing below them.
// node: BindingConnectorAsUsage
pub struct BindingConnectorAsUsage(SyntaxNode);

impl AstNode for BindingConnectorAsUsage {
    const KIND: SyntaxKind = SyntaxKind::BindingConnectorAsUsage;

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

impl BindingConnectorAsUsage {
    /// The `UsagePrefix`, a raw node because that kind has no view yet. Built in every
    /// binding, empty when nothing is written before the first keyword.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::UsagePrefix)
    }

    /// The `binding` keyword, present exactly when the declaration is.
    pub fn binding_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwBinding)
    }

    /// The `UsageDeclaration` after `binding`, a raw node because that kind has no view
    /// yet. `None` when `binding` is not written.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::UsageDeclaration)
    }

    /// The `bind` keyword.
    pub fn bind_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwBind)
    }

    /// The source: the `ConnectorEndMember` after `bind`, a raw node because that kind
    /// has no view yet.
    pub fn source_end(&self) -> Option<SyntaxNode> {
        self.ends().next()
    }

    /// The `=` between the two ends. `None` when it is not written
    /// (`tests/malformed/binding-connector-as-usage/equals-missing.sysml`).
    pub fn eq_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Eq)
    }

    /// The target: the `ConnectorEndMember` after `=`, a raw node because that kind has
    /// no view yet. **Present and zero width when no target is written**:
    /// `connector_end_member` opens the node first, so an empty end, not a missing one,
    /// is what an unwritten target looks like.
    pub fn target_end(&self) -> Option<SyntaxNode> {
        self.ends().nth(1)
    }

    /// The `UsageBody`, `;` or braces. A raw node, having no view yet.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::UsageBody)
    }

    /// This node's `ConnectorEndMember` children, in order.
    ///
    /// Two mutations cannot be observed, each under a `tests/sweep.rs` assertion. The target
    /// taking the last end rather than the second is equivalent because the sweep asserts
    /// exactly two ends. Reading descendants is equivalent because it also asserts the
    /// prefix, the declaration and the source end hold no connector end, so the first two
    /// in preorder are this node's own; ends nested in the body come after both.
    fn ends(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() == SyntaxKind::ConnectorEndMember)
    }

    /// This node's first child of `kind`.
    ///
    /// Taking the last is equivalent: the sweep asserts each slot is written once. Reading
    /// descendants is NOT: an end prefix's cross feature holds a `UsageDeclaration` before
    /// the binding's own, and the hand-written `end c binding s bind a = b;` in
    /// `tests/positive.rs` catches that mutation.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }

    /// This node's first own token of `kind`.
    ///
    /// Taking the last is equivalent: the sweep asserts each keyword is written at most
    /// once. Reading descendant tokens is NOT: a keyword this binding does not write can
    /// be found in its body, and the hand-written `bind a = b { binding x bind c = d; }`
    /// in `tests/positive.rs` catches that mutation.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
