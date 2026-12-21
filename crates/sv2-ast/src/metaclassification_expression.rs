// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A metaclassification expression: `x @@ T` and `x meta T`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A metaclassification expression.
///
/// ```text
/// MetaclassificationExpression : OperatorExpression =
///     ownedRelationship += MetadataArgumentMember
///     ( operator = MetaclassificationTestOperator
///       ownedRelationship += TypeReferenceMember
///     | operator = MetaCastOperator
///       ownedRelationship += TypeResultMember )
///     ownedRelationship += EmptyResultMember
/// MetaclassificationTestOperator = '@@'
/// MetaCastOperator = 'meta'
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `metaclassification_expression`
/// (`crates/sv2-syntax/src/parser/expression.rs`), which is entered only when
/// `at_metaclassification` sees a name followed by `@@` or `meta`, so the operator is
/// always there.
///
/// **The left operand is a name, never an expression.** A `MetadataArgumentMember`
/// reaches a `QualifiedName` through `MetadataArgument`, `MetadataValue`,
/// `MetadataReference` and `ElementReferenceMember`, so unlike a
/// `ClassificationExpression` this one cannot nest in its own left operand, and
/// `x meta A meta B` is reported rather than chained.
///
/// The type member is built whatever follows the operator, so a missing type name is a
/// member whose name spans nothing, never an absent member
/// (`tests/malformed/metaclassification-expression/type-missing.sysml`).
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do (decisions `ast-expression-child` and `ast-alternative-views`). The operator is
/// this node's own token, and its `kind()` says which of the two it is.
// node: MetaclassificationExpression
pub struct MetaclassificationExpression(SyntaxNode);

impl AstNode for MetaclassificationExpression {
    const KIND: SyntaxKind = SyntaxKind::MetaclassificationExpression;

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

impl MetaclassificationExpression {
    /// The `MetadataArgumentMember`: the left operand, the element whose metaclass is
    /// tested or cast to. Zero width when no name is written.
    ///
    /// A raw `SyntaxNode` of kind `MetadataArgumentMember`, because that kind has no view
    /// yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one. Searching descendants is equivalent too: the node's own member is its
    /// first element, so first in preorder, and the sweep asserts no member of this kind
    /// stands inside any slot.
    pub fn operand(&self) -> Option<SyntaxNode> {
        self.child(|kind| kind == SyntaxKind::MetadataArgumentMember)
    }

    /// The operator, told apart by its `kind()`: `AtAt` or `KwMeta`.
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one. Searching descendant tokens is
    /// not, and the sweep catches it: the left operand's name comes first in preorder.
    pub fn operator(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The type: a `TypeReferenceMember` after `@@`, a `TypeResultMember` after `meta`. Its
    /// name spans nothing when none is written, which the parser reports.
    ///
    /// A raw `SyntaxNode`, whose `kind()` says which of the two it is; neither has a view
    /// yet.
    ///
    /// Read from the direct children. Taking the last is equivalent, because the sweep
    /// asserts one; searching descendants is equivalent, because the sweep asserts no slot
    /// holds a member.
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
    /// asserts one; searching descendants is equivalent, because the sweep asserts no slot
    /// holds a member. That is the difference from every other operator expression, whose
    /// operand is an expression owning a result of its own.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.child(|kind| kind == SyntaxKind::EmptyResultMember)
    }

    /// The node's first own child whose kind `wanted` accepts.
    fn child(&self, wanted: impl Fn(SyntaxKind) -> bool) -> Option<SyntaxNode> {
        self.0.children().find(|child| wanted(child.kind()))
    }
}
