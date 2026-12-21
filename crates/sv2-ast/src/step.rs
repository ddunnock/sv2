// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `KerML` step: its prefix, its `step` keyword, its declaration, its value and its body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One `KerML` step, a feature typed by behaviors.
///
/// ```text
/// Step : Step = FeaturePrefix 'step' FeatureDeclaration ValuePart? TypeBody
///                                                                 (KerML 8.2.5.6.2)
/// ```
///
/// `KerML` only: `SysML`'s steps are action usages (8.2.2.17), and no `.sysml` tree holds
/// this kind. The shape is `Feature`'s first alternative with its own keyword, and no
/// `PrefixMetadataMember` can stand in the keyword's place.
///
/// The declaration is optional here although the clause writes it bare: deviation `Step`
/// (`follow_xtext`), under which `step;` parses with a `PARSE-DEVIATION` note
/// (`kerml_step`, `crates/sv2-syntax/src/parser/kernel.rs`).
///
/// None of the four child slots has a view yet, so the nodes come back raw and the keyword
/// as a token. A step's body may hold steps and features of their own, so every accessor
/// reads this node's direct children and nothing below them.
// node: Step
pub struct Step(SyntaxNode);

impl AstNode for Step {
    const KIND: SyntaxKind = SyntaxKind::Step;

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

impl Step {
    /// The `FeaturePrefix`, a raw node because that kind has no view yet. Built in every
    /// step, empty when nothing is written before the keyword.
    ///
    /// Reading descendants rather than children cannot be observed: `tests/sweep.rs`
    /// asserts the prefix is the node's first child, so it is the first node found in
    /// preorder too.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeaturePrefix)
    }

    /// The `step` keyword. `None` only when the parser was brought here without one, which
    /// `expect_keyword` reports.
    ///
    /// Reading descendant tokens cannot be observed, under a fact `tests/sweep.rs`
    /// asserts: the prefix, the only slot before the keyword, holds no `step` keyword
    /// (a cross feature and a multiplicity bound can write none, `KerML` 8.2.4.3.1 and
    /// 8.2.5.11).
    pub fn step_keyword(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == SyntaxKind::KwStep)
    }

    /// The `FeatureDeclaration`, a raw node because that kind has no view yet. `None` in
    /// `step;`, which only deviation `Step` admits.
    ///
    /// Read from the direct children. Reading descendants is not equivalent: a prefix may
    /// hold a cross feature whose declaration comes first in preorder (`end x[1] step s :
    /// B;`). No tree in the repository writes one (pinned by `tests/corpus_counts.rs`), so
    /// the mutation survives the sweep, and `tests/positive.rs` writes one by hand.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeatureDeclaration)
    }

    /// The `ValuePart`, `= e`, `:= e` or `default e`. A raw node, having no view yet.
    ///
    /// No tree in the repository writes a step with a value part (pinned by
    /// `tests/corpus_counts.rs`), so an accessor returning nothing here would pass the
    /// sweep; the hand-written case in `tests/positive.rs` catches it.
    pub fn value_part(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ValuePart)
    }

    /// The `TypeBody`, `;` or braces. A raw node, having no view yet. `Some` even when no
    /// body is written, as `Feature::body` is: `type_body` opens the node first.
    ///
    /// Read from the direct children. Reading descendants is not equivalent: a value's
    /// expression may own a feature with a body of its own, which comes first in preorder
    /// (`step t : B = x.{in y; y};`, `KerML` 8.2.5.8.3). The same hand-written case
    /// catches it, for the same reason.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::TypeBody)
    }

    /// This node's first child of `kind`.
    ///
    /// Taking the last instead cannot be observed: `tests/sweep.rs` asserts each slot is
    /// written at most once, in the clause's order.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
