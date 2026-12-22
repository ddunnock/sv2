// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A requirement body: `;`, or a braced run of requirement body items.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A requirement body.
///
/// ```text
/// RequirementBody : Type = ';' | '{' RequirementBodyItem* '}'     (SysML 8.2.2.21.1)
/// ```
///
/// Built by `requirement_body` (`crates/sv2-syntax/src/parser/requirement.rs`), the one
/// method every production ending in this body calls, the requirement, concern and
/// viewpoint definitions among them. **It opens the node first**
/// and reports a missing `;` or `{` inside it, so a body with neither is present and zero
/// width, not absent (`tests/malformed/requirement-body/terminator-missing.sysml`); and
/// the `}` is `expect`ed, so an unclosed body has its `{` and no `}`.
///
/// The items are this node's child nodes, whichever membership each is —
/// `RequirementBodyItem` is an alternation that builds no node, its alternatives
/// (`DefinitionMember`, `RequirementConstraintMember`, a `SubjectMember`, and the rest)
/// each building their own — so they come back raw with `kind()` as the discriminator
/// (decision `ast-alternative-views`), as `PackageBody::members` does. The punctuation is
/// this node's own tokens.
// node: RequirementBody
pub struct RequirementBody(SyntaxNode);

impl AstNode for RequirementBody {
    const KIND: SyntaxKind = SyntaxKind::RequirementBody;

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

impl RequirementBody {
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
    /// `RequirementBodyItem`, yet one stands here wherever the parser could not make sense
    /// of the text between the braces. ADR-0002 admits everything that parses, carrying
    /// its diagnostics, so match on `kind()` to tell an item from a wound.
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
