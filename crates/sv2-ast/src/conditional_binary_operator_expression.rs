// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A conditional binary operator expression: `a and b`, `a or b`, `a implies b`, `a ?? b`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A conditional binary operator expression.
///
/// ```text
/// ConditionalBinaryOperatorExpression : OperatorExpression =
///     ownedRelationship += ArgumentMember
///     operator = ConditionalBinaryOperator
///     ownedRelationship += ArgumentExpressionMember
///     ownedRelationship += EmptyResultMember
/// ConditionalBinaryOperator = '??' | 'or' | 'and' | 'implies'
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `infix_tail`
/// (`crates/sv2-syntax/src/parser/expression.rs`) over the operator table, which opens the
/// node retroactively around a left operand already read. The right operand is an
/// `ArgumentExpressionMember`, referenced rather than evaluated, which is how the abstract
/// syntax reifies the short circuit; a `BinaryOperatorExpression`'s is an `ArgumentMember`.
///
/// **The members are always built; a missing operand is a zero-width member.** `infix_tail`
/// is entered only on the operator, after the left operand, and builds the right operand's
/// member whatever follows, so `a and ;` has a zero-width right operand and a diagnostic
/// (`tests/malformed/conditional-binary-operator-expression/right-operand-missing.sysml`).
///
/// **The operators group to the left, so the left operand nests.** `a and b and c` is
/// `(a and b) and c`: the left operand holds an expression of this kind, with an operator,
/// members and a result of its own, all before this node's own in preorder. Every accessor
/// reads this node's own children.
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do; what each holds is an expression of whichever kind matched (decisions
/// `ast-expression-child` and `ast-alternative-views`). The operator is this node's own
/// token, and its `kind()` says which of the four it is.
// node: ConditionalBinaryOperatorExpression
pub struct ConditionalBinaryOperatorExpression(SyntaxNode);

impl AstNode for ConditionalBinaryOperatorExpression {
    const KIND: SyntaxKind = SyntaxKind::ConditionalBinaryOperatorExpression;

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

impl ConditionalBinaryOperatorExpression {
    /// The `ArgumentMember` holding the left operand.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    pub fn left_operand(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ArgumentMember)
    }

    /// The operator: `??`, `or`, `and` or `implies`, told apart by its `kind()`.
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one. Searching descendant tokens is
    /// not, and the sweep catches it: the left operand's tokens come first in preorder.
    pub fn operator(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The `ArgumentExpressionMember` holding the right operand. Zero width when no right
    /// operand is written, which the parser reports.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentExpressionMember`, because that kind has no
    /// view yet.
    pub fn right_operand(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ArgumentExpressionMember)
    }

    /// The `EmptyResultMember`: the result feature every operator expression owns, built
    /// last and never written.
    ///
    /// A raw `SyntaxNode` of kind `EmptyResultMember`, because that kind has no view yet.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::EmptyResultMember)
    }

    /// The first direct child of `kind`.
    ///
    /// Taking the last is equivalent, because the sweep asserts one of each. Searching
    /// descendants is not, and the sweep catches it: a left operand of this kind owns an
    /// `ArgumentExpressionMember` and an `EmptyResultMember` of its own, first in preorder.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
