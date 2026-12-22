// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A calculation body: `;`, or a calculation body part in braces.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A calculation body.
///
/// ```text
/// CalculationBody : Type = ';' | '{' CalculationBodyPart '}'     (SysML 8.2.2.19)
/// CalculationBodyPart : Type =
///     CalculationBodyItem* ( ownedRelationship += ResultExpressionMember )?
/// ```
///
/// Built by `calculation_body` and `braced_calculation_body`
/// (`crates/sv2-syntax/src/parser/calculation.rs`), under calculation and constraint
/// definitions and usages, assert constraints, requirement constraints, and `SysML`'s
/// expression bodies; of those, only `CalculationDefinition` and `ConstraintDefinition`
/// have views so far. **`calculation_body` opens the node before reporting** a missing
/// `;` or `{`, so a body with neither is present and zero width, not absent
/// (`tests/malformed/calculation-body/terminator-missing.sysml`); and the `}` is
/// `expect`ed, so an unclosed body has its `{` and its part and no `}`.
///
/// Unlike the other braced bodies, the items are not this node's children: the braced
/// form builds a `CalculationBodyPart` between the braces, always, and the items and the
/// result expression are its children. That part has no view yet, so it comes back raw.
/// `braced_calculation_body` `expect`s its `{`, but every caller dispatches on one, so on
/// every tree this parser builds the part is there exactly when the `{` is.
// node: CalculationBody
pub struct CalculationBody(SyntaxNode);

impl AstNode for CalculationBody {
    const KIND: SyntaxKind = SyntaxKind::CalculationBody;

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

impl CalculationBody {
    /// The `;` of the first alternative.
    pub fn semicolon_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Semicolon)
    }

    /// The `{` opening the braced alternative.
    pub fn l_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::LBrace)
    }

    /// The `CalculationBodyPart` between the braces, holding the items and the result
    /// expression. A raw node, because that kind has no view yet. Present exactly when the
    /// `{` is, and empty when the braces hold nothing.
    ///
    /// Two mutations cannot be observed, both under the `tests/sweep.rs` shape assertion,
    /// which proves the part is this node's only child node and only the `{` stands before
    /// it. Taking the first child of any kind is equivalent, because there is no other;
    /// reading descendants is equivalent, because preorder reaches this part before
    /// anything nested inside it.
    pub fn body_part(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::CalculationBodyPart)
    }

    /// The `}` closing the braced alternative. Absent when the body is unclosed, which the
    /// parser reports.
    pub fn r_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::RBrace)
    }

    /// This node's own token of `kind`. Own tokens only: the body part holds braces and
    /// semicolons of its own, so searching descendants is caught by the sweep. Taking the
    /// last is equivalent, because the sweep asserts at most one of each.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
