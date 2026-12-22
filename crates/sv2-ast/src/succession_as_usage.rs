// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `SysML` succession usage: its prefix, its optional declaration, its two ends and its
//! body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One succession written as a usage, ordering its two ends in time.
///
/// ```text
/// SuccessionAsUsage =
///     UsagePrefix ( 'succession' UsageDeclaration )?
///     'first' ownedRelationship += ConnectorEndMember
///     'then' ownedRelationship += ConnectorEndMember
///     UsageBody                                                   (SysML 8.2.2.13.3)
/// ```
///
/// Built by `succession_as_usage` (`crates/sv2-syntax/src/parser/succession.rs`), and
/// begun only where `at_succession_as_usage` finds `first`, a connector end and `then`,
/// so on every tree this parser builds both keywords are there. The `succession` keyword
/// and the declaration come together or not at all: "if the declaration part is empty,
/// then the keyword succession may be omitted" (7.13.5), which is the corpus's
/// `first a then b;`.
///
/// `SysML` only: `KerML`'s successions are `Succession` nodes (8.2.5.5.3), another view.
///
/// None of the child slots has a view yet, so the nodes come back raw and the keywords as
/// tokens. Both ends are `ConnectorEndMember`s, told apart by position: the one after
/// `first` is the source, the one after `then` the target. A succession's body may hold
/// successions of its own, so every accessor reads this node's direct children and
/// nothing below them.
// node: SuccessionAsUsage
pub struct SuccessionAsUsage(SyntaxNode);

impl AstNode for SuccessionAsUsage {
    const KIND: SyntaxKind = SyntaxKind::SuccessionAsUsage;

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

impl SuccessionAsUsage {
    /// The `UsagePrefix`, a raw node because that kind has no view yet. Built in every
    /// succession, empty when nothing is written before the first keyword.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::UsagePrefix)
    }

    /// The `succession` keyword, present exactly when the declaration is.
    pub fn succession_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwSuccession)
    }

    /// The `UsageDeclaration` after `succession`, a raw node because that kind has no view
    /// yet. `None` when `succession` is not written, and empty when it is written over an
    /// empty declaration, as the corpus's `succession first a then b;` is.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::UsageDeclaration)
    }

    /// The `first` keyword.
    pub fn first_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwFirst)
    }

    /// The source: the `ConnectorEndMember` after `first`, a raw node because that kind
    /// has no view yet.
    pub fn source_end(&self) -> Option<SyntaxNode> {
        self.ends().next()
    }

    /// The `then` keyword.
    pub fn then_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwThen)
    }

    /// The target: the `ConnectorEndMember` after `then`, a raw node because that kind has
    /// no view yet. **Present and zero width when no target is written**:
    /// `connector_end_member` opens the node first and the missing name is reported inside
    /// it (`tests/malformed/succession-as-usage/target-end-missing.sysml`), so an empty
    /// end, not a missing one, is what an unwritten target looks like.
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
    /// the succession's own, and the hand-written `end c succession s first a then b;` in
    /// `tests/positive.rs` catches that mutation.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }

    /// This node's first own token of `kind`.
    ///
    /// Two mutations cannot be observed, each under a `tests/sweep.rs` assertion. Taking the
    /// last is equivalent because the sweep asserts each keyword is written once. Reading
    /// descendant tokens is equivalent because it also asserts the prefix, the declaration
    /// and the source end hold no `succession`, `first` or `then`, so this node's own come
    /// first in preorder; keywords nested in the body come after them.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
