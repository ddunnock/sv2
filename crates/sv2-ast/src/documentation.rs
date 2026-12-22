// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A documentation comment: its `doc` keyword, its identification, its locale and its
//! `/* ... */` body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;
use crate::identification::Identification;

/// One documentation comment, a comment documenting the element that owns it.
///
/// ```text
/// Documentation =
///     'doc' Identification ( 'locale' locale = STRING_VALUE )?
///     body = REGULAR_COMMENT                         (SysML 8.2.2.4.2, KerML 8.2.3.3.2)
/// ```
///
/// The same production and the same tree in both languages (`documentation`,
/// `crates/sv2-syntax/src/parser/annotation.rs`). Unlike `Comment`, it writes no `about`:
/// what it documents is its owner, not something it names.
///
/// The `Identification` is typed; the keywords, the locale and the body are tokens. The
/// parser reads the node with comments significant, so the body is a `RegularComment`
/// token of this node.
// node: Documentation
pub struct Documentation(SyntaxNode);

impl AstNode for Documentation {
    const KIND: SyntaxKind = SyntaxKind::Documentation;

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

impl Documentation {
    /// The `doc` keyword. Present whenever the node is built: the parser opens the node
    /// only at `doc`.
    pub fn doc_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwDoc)
    }

    /// The `Identification` after `doc`. Always built, and zero width when nothing is
    /// named (`doc /* ... */`).
    ///
    /// Reading descendants, or taking the last, cannot be observed: `tests/sweep.rs`
    /// asserts it is the node's one child node.
    pub fn identification(&self) -> Option<Identification> {
        self.0.children().find_map(Identification::cast)
    }

    /// The `locale` keyword, `None` when no locale is written.
    pub fn locale_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwLocale)
    }

    /// The locale, the `STRING_VALUE` after `locale`, quotes included. `None` when no
    /// locale is written, or when `locale` is written without its string, which
    /// `locale` in the parser reports.
    pub fn locale(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::StringValue)
    }

    /// The body, the `REGULAR_COMMENT` token, delimiters included. `None` only when the
    /// body is missing, which the parser reports.
    pub fn body(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::RegularComment)
    }

    /// This node's first direct token of `kind`.
    ///
    /// Reading descendant tokens cannot be observed: `tests/sweep.rs` asserts the
    /// identification, the one child node, holds no token of any slot's kind. Taking the
    /// last cannot either, since it asserts each token slot is written at most once.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
