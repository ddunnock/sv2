// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! An identification: an element's optional short name and optional name, `<v> Vehicle`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// An identification.
///
/// ```text
/// Identification : Element =
///     ( '<' declaredShortName = NAME '>' )?
///     ( declaredName = NAME )?
/// ```
///
/// `KerML` 8.2.3.1 and `SysML` 8.2.2.2, the same production in both. Built by
/// `identification` (`crates/sv2-syntax/src/parser/namespace.rs`) under every declaration
/// that names an element, and **always built, often empty**: both parts are optional, so
/// an unnamed usage carries a zero-width `Identification` and every accessor here answers
/// `None` for it.
///
/// It holds tokens only. A NAME is a `BasicName` or an `UnrestrictedName` (`KerML`
/// 8.2.2.3), told apart by `kind()`; the token is returned as written, quotes included, and
/// unquoting is the caller's.
///
/// **Which name is which is decided by position, as the parser decides it.** After `<`,
/// the parser takes a name as the short name, then expects `>`; then any name that follows
/// is the declared name. So `<A B` (no `>`) reads `A` as the short name and `B` as the
/// name, and `<> B` reads no short name and `B` as the name
/// (`tests/malformed/identification/`). The tokens are `expect`ed, so a missing `>` or
/// short name is a missing token, reported.
// node: Identification
pub struct Identification(SyntaxNode);

impl AstNode for Identification {
    const KIND: SyntaxKind = SyntaxKind::Identification;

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

impl Identification {
    /// The `<` opening a short name, when one is written.
    ///
    /// The first token, when it is `<`. Searching every token for a `<` is equivalent,
    /// because the sweep asserts the parser's order, in which `<` can only come first.
    pub fn lt_token(&self) -> Option<SyntaxToken> {
        self.tokens()
            .next()
            .filter(|token| token.kind() == SyntaxKind::Lt)
    }

    /// The short name: the NAME directly after `<`. `None` when no `<` is written, or when
    /// `<` is followed by something other than a name.
    ///
    /// Trivia is skipped: `< a >` has whitespace inside the node, and no tree in the
    /// repository writes it, so `tests/positive.rs` does (pinned by
    /// `tests/corpus_counts.rs`). Dropping the `<` guard is equivalent, because without a
    /// `<` the sweep's order admits at most one token.
    pub fn short_name(&self) -> Option<SyntaxToken> {
        self.lt_token()?;
        self.tokens().nth(1).filter(|token| is_name(token.kind()))
    }

    /// The `>` closing a short name, when one is written.
    pub fn gt_token(&self) -> Option<SyntaxToken> {
        self.tokens().find(|token| token.kind() == SyntaxKind::Gt)
    }

    /// The declared name: the last token, when it is a NAME and is not the short name.
    ///
    /// The exclusion matters for `<b` alone, where the short name is the last token; no
    /// tree in the repository writes that (pinned by `tests/corpus_counts.rs`), so
    /// `identification/gt-and-name-missing.sysml` does.
    pub fn name(&self) -> Option<SyntaxToken> {
        let last = self.tokens().last().filter(|token| is_name(token.kind()))?;
        (Some(&last) != self.short_name().as_ref()).then_some(last)
    }

    /// The node's own tokens that are not trivia, in order. Reading descendant tokens is
    /// equivalent, because the sweep asserts the node owns no child node.
    fn tokens(&self) -> impl Iterator<Item = SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .filter(|token| !sv2_syntax::is_trivia(token.kind()))
    }
}

/// Whether `kind` is a NAME token (`KerML` 8.2.2.3).
fn is_name(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::BasicName | SyntaxKind::UnrestrictedName)
}
