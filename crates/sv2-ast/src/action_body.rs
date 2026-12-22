// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! An action body: `;`, or a braced run of action body items.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// An action body.
///
/// ```text
/// ActionBody : Type = ';' | '{' ActionBodyItem* '}'              (SysML 8.2.2.17.1)
/// ```
///
/// Built by `action_body` (`crates/sv2-syntax/src/parser/action.rs`), which reads it under
/// an action definition, an action usage, a perform, every action node, the state
/// actions and transitions; of those, only `ActionDefinition` has a view so far. **It
/// opens the node first** and reports a missing `;` or `{` inside it, so a body with
/// neither is present and zero width, not absent
/// (`tests/malformed/action-body/terminator-missing.sysml`); and the `}` is `expect`ed, so
/// an unclosed body has its `{` and no `}`.
///
/// The items are this node's child nodes, whichever membership each is —
/// `ActionBodyItem` is `NonBehaviorBodyItem`, an initial node, a behavior member with its
/// successions, or a guarded succession, an alternation that builds no node of its own —
/// so they come back raw with `kind()` as the discriminator (decision
/// `ast-alternative-views`), as `PackageBody::members` does. The punctuation is this
/// node's own tokens.
// node: ActionBody
pub struct ActionBody(SyntaxNode);

impl AstNode for ActionBody {
    const KIND: SyntaxKind = SyntaxKind::ActionBody;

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

impl ActionBody {
    /// The `;` of the first alternative.
    pub fn semicolon_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Semicolon)
    }

    /// The `{` opening the braced alternative.
    pub fn l_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::LBrace)
    }

    /// The items, in order: every child node, whichever membership it is.
    ///
    /// Recovery nodes are items too: a `SyntaxKind::Error` is no alternative of
    /// `ActionBodyItem`, yet one stands here wherever the parser could not make
    /// sense of the text between the braces. ADR-0002 admits everything that parses,
    /// carrying its diagnostics, so match on `kind()` to tell an item from a wound.
    pub fn items(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0.children()
    }

    /// The `}` closing the braced alternative. Absent when the body is unclosed, which the
    /// parser reports.
    pub fn r_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::RBrace)
    }

    /// This node's own token of `kind`. Own tokens only: an item's body holds braces and
    /// semicolons of its own, so searching descendants is caught by the sweep. Taking the
    /// last is equivalent, because the sweep asserts at most one of each.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
