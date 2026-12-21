// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! An extent expression: `all T`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// An extent expression.
///
/// ```text
/// ExtentExpression : OperatorExpression =
///     operator = 'all'
///     ownedRelationship += TypeReferenceMember
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `extent_expression`
/// (`crates/sv2-syntax/src/parser/expression.rs`), which is entered only on `all`, so the
/// operator is always there. **The one operator expression with no `EmptyResultMember`**:
/// its result comes from the type, so the production writes none, and this view has no
/// `result()`.
///
/// The type member is built whatever follows `all`, so a missing type name is a member
/// whose name spans nothing, never an absent member
/// (`tests/malformed/extent-expression/type-missing.sysml`). Its operand is a type, never
/// an expression, so nothing nests below it.
///
/// The member has a kind of its own and no view yet, so it is returned raw until it does
/// (decision `ast-expression-child`). The operator is this node's own token.
// node: ExtentExpression
pub struct ExtentExpression(SyntaxNode);

impl AstNode for ExtentExpression {
    const KIND: SyntaxKind = SyntaxKind::ExtentExpression;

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

impl ExtentExpression {
    /// The operator, `all` (`KwAll`).
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one; so is searching descendant
    /// tokens, because the sweep asserts it is the node's first element.
    pub fn operator(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The `TypeReferenceMember`: the type whose extent this is. Its name spans nothing
    /// when none is written, which the parser reports.
    ///
    /// A raw `SyntaxNode` of kind `TypeReferenceMember`, because that kind has no view yet.
    ///
    /// Read from the direct children. Taking the last, or taking any child without testing
    /// its kind, is equivalent, because the sweep asserts it is the node's one child node;
    /// searching descendants is equivalent, because the sweep asserts the member holds only
    /// its type reference.
    pub fn type_member(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::TypeReferenceMember)
    }
}
