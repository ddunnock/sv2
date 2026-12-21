// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A unary operator expression: `-x`, `not p`, `+x`, `~x`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A unary operator expression.
///
/// ```text
/// UnaryOperatorExpression : OperatorExpression =
///     operator = UnaryOperator
///     ownedRelationship += ArgumentMember
///     ownedRelationship += EmptyResultMember
/// UnaryOperator = '+' | '-' | '~' | 'not'
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `unary_operator_expression`
/// (`crates/sv2-syntax/src/parser/expression.rs`), which is entered only when
/// `at_unary_operator` sees one of the four, so the operator is always there.
///
/// **The members are always built; a missing operand is a zero-width member.** After the
/// operator the parser builds the operand's member whatever follows, so `- ;` has a
/// zero-width operand and a diagnostic
/// (`tests/malformed/unary-operator-expression/operand-missing.sysml`).
///
/// **The operand may nest.** It is read at the unary tier, so `- -a` is a unary
/// expression inside another; and every operand expression owns an `EmptyResultMember`
/// of its own. So every accessor reads this node's own children.
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do; what the operand holds is an expression of whichever kind matched (decisions
/// `ast-expression-child` and `ast-alternative-views`). The operator is this node's own
/// token, and its `kind()` says which of the four it is.
// node: UnaryOperatorExpression
pub struct UnaryOperatorExpression(SyntaxNode);

impl AstNode for UnaryOperatorExpression {
    const KIND: SyntaxKind = SyntaxKind::UnaryOperatorExpression;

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

impl UnaryOperatorExpression {
    /// The operator, told apart by its `kind()`: `Plus`, `Minus`, `Tilde` or `KwNot`.
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one. Searching descendant tokens is
    /// equivalent too, for a different reason: the sweep asserts the operator is the
    /// node's first element, so it is first in preorder.
    pub fn operator(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The `ArgumentMember`: the operand. Zero width when no operand is written, which the
    /// parser reports.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one. Taking the first descendant is equivalent too: the node's own member
    /// precedes everything inside it in preorder.
    pub fn operand(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ArgumentMember)
    }

    /// The `EmptyResultMember`: the result feature every operator expression owns, built
    /// last and never written.
    ///
    /// A raw `SyntaxNode` of kind `EmptyResultMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one. Searching descendants is not, and the sweep catches it: the operand's
    /// expression owns an `EmptyResultMember`, first in preorder. Taking the last
    /// descendant is equivalent, because the sweep asserts the result is the last element
    /// and holds no other result.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::EmptyResultMember)
    }

    /// The node's first own child of `kind`.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
