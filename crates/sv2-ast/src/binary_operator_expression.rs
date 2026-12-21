// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A binary operator expression: `a + b`, `a == b`, `a .. b` and the rest.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A binary operator expression.
///
/// ```text
/// BinaryOperatorExpression : OperatorExpression =
///     ownedRelationship += ArgumentMember
///     operator = BinaryOperator
///     ownedRelationship += ArgumentMember
///     ownedRelationship += EmptyResultMember
/// BinaryOperator = '|' | '&' | 'xor' | '..' | '==' | '!=' | '===' | '!=='
///     | '<' | '>' | '<=' | '>=' | '+' | '-' | '*' | '/' | '%' | '^' | '**'
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `infix_tail`
/// (`crates/sv2-syntax/src/parser/expression.rs`) over the operator table, which opens the
/// node retroactively around a left operand already read. Both operands are
/// `ArgumentMember`s, evaluated; a `ConditionalBinaryOperatorExpression`'s right operand is
/// an `ArgumentExpressionMember` instead. **The two operands are the same kind, so they are
/// told apart by position only**: the first is the left, the second the right.
///
/// **The members are always built; a missing operand is a zero-width member.** `infix_tail`
/// is entered only on the operator, after the left operand, and builds the right operand's
/// member whatever follows, so `a + ;` has a zero-width right operand and a diagnostic
/// (`tests/malformed/binary-operator-expression/right-operand-missing.sysml`).
///
/// **Operands nest, on either side.** Most operators group to the left, so `a + b + c` is
/// `(a + b) + c`; `^` and `**` group to the right, and a parenthesized operand may be
/// anything. An operand of this kind has an operator, members and a result of its own, so
/// every accessor reads this node's own children.
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do; what each holds is an expression of whichever kind matched (decisions
/// `ast-expression-child` and `ast-alternative-views`). The operator is this node's own
/// token, and its `kind()` says which of the nineteen it is.
// node: BinaryOperatorExpression
pub struct BinaryOperatorExpression(SyntaxNode);

impl AstNode for BinaryOperatorExpression {
    const KIND: SyntaxKind = SyntaxKind::BinaryOperatorExpression;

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

impl BinaryOperatorExpression {
    /// The first `ArgumentMember`: the left operand.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    pub fn left_operand(&self) -> Option<SyntaxNode> {
        self.operands().next()
    }

    /// The operator, told apart by its `kind()`.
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

    /// The second `ArgumentMember`: the right operand. Zero width when no right operand is
    /// written, which the parser reports.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    pub fn right_operand(&self) -> Option<SyntaxNode> {
        self.operands().nth(1)
    }

    /// The `EmptyResultMember`: the result feature every operator expression owns, built
    /// last and never written.
    ///
    /// A raw `SyntaxNode` of kind `EmptyResultMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one. Searching descendants is not, and the sweep catches it: each operand's
    /// expression owns an `EmptyResultMember`, first in preorder.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::EmptyResultMember)
    }

    /// The node's own `ArgumentMember`s, in order.
    ///
    /// Taking the last for the right operand is equivalent, because the sweep asserts
    /// exactly two. Searching descendants is not, and the sweep catches it: a left operand
    /// of this kind owns two of its own, before this node's second.
    fn operands(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() == SyntaxKind::ArgumentMember)
    }
}
