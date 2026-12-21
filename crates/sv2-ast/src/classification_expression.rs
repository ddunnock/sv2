// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A classification expression: `x istype T`, `x hastype T`, `x @ T`, `x as T`, and the
//! same with no left operand, `@Safety` and `as T`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A classification expression.
///
/// ```text
/// ClassificationExpression : OperatorExpression =
///     ( ownedRelationship += ArgumentMember )?
///     ( operator = ClassificationTestOperator
///       ownedRelationship += TypeReferenceMember
///     | operator = CastOperator
///       ownedRelationship += TypeResultMember )
///     ownedRelationship += EmptyResultMember
/// ClassificationTestOperator = 'istype' | 'hastype' | '@'
/// CastOperator = 'as'
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built two ways, both in
/// `crates/sv2-syntax/src/parser/expression.rs`: by `infix_tail` over the operator table,
/// which opens the node around a left operand already read, and by
/// `classification_expression` from `prefix_expression`, with no left operand at all. **So
/// the left operand is genuinely optional**: absent is a well-formed answer, the one the
/// filter idiom `filter @Safety;` gives.
///
/// The right operand is a type, not an expression, in one of two memberships: a test
/// (`istype`, `hastype`, `@`) owns a `TypeReferenceMember` and a cast (`as`) a
/// `TypeResultMember`. Both are built whatever follows the operator, so a missing type
/// name is a member whose name spans nothing, never an absent member
/// (`tests/malformed/classification-expression/type-missing.sysml`).
///
/// **The left operand may nest**: `a hastype B istype C` is `(a hastype B) istype C`, and
/// every operand expression owns an `EmptyResultMember` of its own. So every accessor reads
/// this node's own children.
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do (decisions `ast-expression-child` and `ast-alternative-views`). The operator is
/// this node's own token, and its `kind()` says which of the four it is.
// node: ClassificationExpression
pub struct ClassificationExpression(SyntaxNode);

impl AstNode for ClassificationExpression {
    const KIND: SyntaxKind = SyntaxKind::ClassificationExpression;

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

impl ClassificationExpression {
    /// The `ArgumentMember`: the left operand, the value classified. `None` when none is
    /// written, which is well formed.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts at most one. Taking the first descendant is equivalent too: the node's own
    /// member precedes everything inside it, and when none is written the sweep asserts the
    /// type member and the result hold no member at all. Taking the last descendant is
    /// not, and a hand-written case in `tests/positive.rs` catches it: no tree in the
    /// repository nests a classification in a left operand (pinned by
    /// `tests/corpus_counts.rs`).
    pub fn operand(&self) -> Option<SyntaxNode> {
        self.child(|kind| kind == SyntaxKind::ArgumentMember)
    }

    /// The operator, told apart by its `kind()`: `KwIstype`, `KwHastype`, `At` or `KwAs`.
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one. Searching descendant tokens is
    /// not, and the sweep catches it: a left operand's tokens come first in preorder.
    pub fn operator(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The type: a `TypeReferenceMember` after a test operator, a `TypeResultMember` after
    /// `as`. Its name spans nothing when none is written, which the parser reports.
    ///
    /// A raw `SyntaxNode`, whose `kind()` says which of the two it is; neither has a view
    /// yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one, and so is taking the last descendant, because the sweep asserts the type
    /// member and the result hold no member. Taking the first descendant is not, and the
    /// same hand-written nested case catches it: a left operand that is itself a
    /// classification owns a type member first in preorder.
    pub fn type_member(&self) -> Option<SyntaxNode> {
        self.child(|kind| {
            matches!(
                kind,
                SyntaxKind::TypeReferenceMember | SyntaxKind::TypeResultMember
            )
        })
    }

    /// The `EmptyResultMember`: the result feature every operator expression owns, built
    /// last and never written.
    ///
    /// A raw `SyntaxNode` of kind `EmptyResultMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one. Searching descendants is not, and the sweep catches it: a left operand's
    /// expression owns an `EmptyResultMember`, first in preorder.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.child(|kind| kind == SyntaxKind::EmptyResultMember)
    }

    /// The node's first own child whose kind `wanted` accepts.
    fn child(&self, wanted: impl Fn(SyntaxKind) -> bool) -> Option<SyntaxNode> {
        self.0.children().find(|child| wanted(child.kind()))
    }
}
