// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A conditional expression: `if <condition> ? <then> else <else>`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A conditional expression.
///
/// ```text
/// ConditionalExpression : OperatorExpression =
///     operator = 'if'
///     ownedRelationship += ArgumentMember '?'
///     ownedRelationship += ArgumentExpressionMember 'else'
///     ownedRelationship += ArgumentExpressionMember
///     ownedRelationship += EmptyResultMember
/// ```
///
/// `KerML` 8.2.5.8.1, shared by `SysML`. Built by `conditional_expression`
/// (`crates/sv2-syntax/src/parser/expression.rs`) at tier 15, the loosest, whenever an
/// expression that may be that loose begins with `if`. The condition is an
/// `ArgumentMember` and the branches are `ArgumentExpressionMember`s, "referenced rather
/// than evaluated", which is how the abstract syntax reifies the short circuit.
///
/// **The four members are always built; the tokens are not.** `conditional_expression`
/// builds each member whatever follows, so a member with nothing written in it is there and
/// zero width, and the parser reports the gap: `if a ? b` has a zero-width else branch
/// (`tests/malformed/conditional-expression/else-missing.sysml`), `if ? b else c` a
/// zero-width condition (`condition-missing.sysml`). `?` and `else` are expected and
/// left out when missing (`question-missing.sysml`, `else-missing.sysml`), so their
/// accessors answer `None` there. `if` is always there: nothing else begins the node.
///
/// **Every accessor reads this node's own children, and it matters.** An operand is an
/// expression, an expression owns members of the same kinds, and a branch may be another
/// conditional: `if a ? b else if c ? d else e` nests to the right. Every operand
/// expression owns an `EmptyResultMember` of its own, too, before this node's.
///
/// The members have kinds of their own and no views yet, so they are returned raw until
/// they do. What a member holds is an expression of whichever kind matched, which no one
/// view can type (decisions `ast-expression-child` and `ast-alternative-views`): the
/// caller reads its `kind()`. The keywords and `?` are this node's own tokens.
// node: ConditionalExpression
pub struct ConditionalExpression(SyntaxNode);

impl AstNode for ConditionalExpression {
    const KIND: SyntaxKind = SyntaxKind::ConditionalExpression;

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

impl ConditionalExpression {
    /// The `if` keyword, the operator.
    pub fn if_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwIf)
    }

    /// The `ArgumentMember` holding the condition. Zero width when no condition is
    /// written, which the parser reports.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentMember`, because that kind has no view yet.
    pub fn condition(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ArgumentMember)
    }

    /// The `?` after the condition. `None` when it is not written.
    pub fn question_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Question)
    }

    /// The first `ArgumentExpressionMember`: the branch taken when the condition holds.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentExpressionMember`, because that kind has no
    /// view yet.
    pub fn then_branch(&self) -> Option<SyntaxNode> {
        self.branches().next()
    }

    /// The `else` keyword. `None` when it is not written.
    pub fn else_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwElse)
    }

    /// The second `ArgumentExpressionMember`: the branch taken when the condition does
    /// not hold. Present, and zero width, when no `else` is written: it is the second
    /// branch by position, not the one after an `else`.
    ///
    /// A raw `SyntaxNode` of kind `ArgumentExpressionMember`, because that kind has no
    /// view yet.
    pub fn else_branch(&self) -> Option<SyntaxNode> {
        self.branches().nth(1)
    }

    /// The `EmptyResultMember`: the result feature every operator expression owns, built
    /// last and never written.
    ///
    /// A raw `SyntaxNode` of kind `EmptyResultMember`, because that kind has no view yet.
    pub fn result(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::EmptyResultMember)
    }

    /// The node's own `ArgumentExpressionMember`s, in order.
    ///
    /// Searching descendants is not equivalent, and the sweep catches it: an expression in
    /// the condition or the then branch owns members of this kind. Taking the last for the
    /// else branch is equivalent, because the sweep asserts exactly two.
    fn branches(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() == SyntaxKind::ArgumentExpressionMember)
    }

    /// The first direct child of `kind`.
    ///
    /// Taking the last is equivalent, because the sweep asserts one `ArgumentMember` and one
    /// `EmptyResultMember`. Searching descendants is not, and the sweep catches it: the
    /// condition's own expression owns an `EmptyResultMember` that comes first in preorder.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }

    /// The first of this node's own tokens of `kind`.
    ///
    /// Taking the last is equivalent, because the sweep asserts one of each. Searching
    /// descendant tokens is **not**: a conditional nested in the condition or the then
    /// branch has an `if`, a `?` and an `else` of its own, before this node's `?` and
    /// `else` in preorder. No tree in the repository nests one there (pinned by
    /// `tests/corpus_counts.rs`; the corpus nests conditionals only in else branches, which
    /// come after), so the sweep cannot see it, and a hand-written case in
    /// `tests/positive.rs` catches it. Taking the first own token whatever its kind is
    /// caught too: it answers `if` for `?`.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
