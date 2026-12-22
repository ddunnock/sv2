// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A case body: `;`, or a braced run of case body items and an optional result
//! expression.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A case body.
///
/// ```text
/// CaseBody : Type =
///     ';'
///   | '{' CaseBodyItem* ( ownedRelationship += ResultExpressionMember )? '}'
///                                                                 (SysML 8.2.2.22)
/// ```
///
/// Built by `case_body` (`crates/sv2-syntax/src/parser/case.rs`) under the case,
/// analysis case, verification case and use case definitions and usages, and include use
/// case usages; of those, `AnalysisCaseDefinition`, `VerificationCaseDefinition` and
/// `UseCaseDefinition` have views so far. **It opens the node first** and reports a missing
/// `;` or `{` inside it, so a body with neither is present and zero width, not absent; and
/// the `}` is `expect`ed, so an unclosed body has its `{` and no `}`
/// (`tests/malformed/case-body/unclosed.sysml`).
///
/// `CalculationBody`'s shape with the part inlined: the grammar names no `CaseBodyPart`,
/// so the items and the result expression are this node's own children. The items come
/// back raw with `kind()` as the discriminator (decision `ast-alternative-views`), since
/// `CaseBodyItem` is an alternation that builds no node of its own. The result expression
/// is told apart by its kind, `ResultExpressionMember`, which `case_body` builds only
/// after the item run has ended, so it is the last child node; it has no view yet and
/// comes back raw. The punctuation is this node's own tokens.
// node: CaseBody
pub struct CaseBody(SyntaxNode);

impl AstNode for CaseBody {
    const KIND: SyntaxKind = SyntaxKind::CaseBody;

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

impl CaseBody {
    /// The `;` of the first alternative.
    pub fn semicolon_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Semicolon)
    }

    /// The `{` opening the braced alternative.
    pub fn l_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::LBrace)
    }

    /// The items, in order: every child node but the result expression, whichever
    /// membership each is.
    ///
    /// Filtered because the production separates them: `CaseBodyItem*` and then the
    /// `ResultExpressionMember`, which is no alternative of `CaseBodyItem`. Nothing else is
    /// filtered. Unlike the other braced bodies, no recovery `SyntaxKind::Error` stands
    /// here: `at_result_expression` (`crates/sv2-syntax/src/parser/calculation.rs`) ends
    /// the item run at anything that cannot start an item and hands it to the result
    /// expression, so text the parser cannot read lands in that member or after the body.
    /// The sweep asserts this, which is what makes filtering `Error` out an equivalent
    /// mutation; if it ever fails, an `Error` here is an item like any other (ADR-0002).
    pub fn items(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() != SyntaxKind::ResultExpressionMember)
    }

    /// The trailing `ResultExpressionMember`, a raw node because that kind has no view yet.
    /// `None` when the braces end on an item, or the body is a `;`. Taking the last of the
    /// kind is equivalent: the sweep asserts there is at most one.
    pub fn result_expression_member(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::ResultExpressionMember)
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
