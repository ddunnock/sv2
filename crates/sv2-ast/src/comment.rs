// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A comment element: its optional `comment` header, its locale and its `/* ... */` body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;
use crate::identification::Identification;

/// One comment element, an annotating element whose body is a regular comment.
///
/// ```text
/// Comment =
///     ( 'comment' Identification
///       ( 'about' ownedRelationship += Annotation
///         ( ',' ownedRelationship += Annotation )* )? )?
///     ( 'locale' locale = STRING_VALUE )?
///     body = REGULAR_COMMENT                         (SysML 8.2.2.4.2, KerML 8.2.3.3.2)
/// ```
///
/// The same production and the same tree in both languages (`comment`,
/// `crates/sv2-syntax/src/parser/annotation.rs`). Its shortest form is a bare `/* ... */`,
/// which is a `Comment` element by the clause, not trivia: the parser reads it with
/// comments significant, so the body is a `RegularComment` token of this node.
///
/// The `Identification` is typed; `Annotation` has no view yet, so the annotations come
/// back raw; the keywords, the locale and the body are tokens. Nothing below a child of
/// this node is one of its slots: an identification holds names and an annotation a
/// qualified name (8.2.2.2, 8.2.2.4.1).
// node: Comment
pub struct Comment(SyntaxNode);

impl AstNode for Comment {
    const KIND: SyntaxKind = SyntaxKind::Comment;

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

impl Comment {
    /// The `comment` keyword, `None` in a comment written without the header.
    pub fn comment_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwComment)
    }

    /// The `Identification` after `comment`. Built whenever the header is written, and
    /// zero width when it names nothing (`comment about A /* ... */`); `None` only when no
    /// header is written.
    ///
    /// Reading descendants, or taking the last, cannot be observed: `tests/sweep.rs`
    /// asserts the identification is written at most once and is the first child node.
    pub fn identification(&self) -> Option<Identification> {
        self.0.children().find_map(Identification::cast)
    }

    /// The `about` keyword, `None` when the header names no annotated element.
    pub fn about_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwAbout)
    }

    /// The `Annotation`s after `about`, in the order written, each a raw node because that
    /// kind has no view yet. Empty when `about` is not written.
    ///
    /// No tree in the repository writes more than one annotation (pinned by
    /// `tests/corpus_counts.rs`), so reversing the order, or keeping only the first,
    /// survives the sweep; the hand-written case in `tests/positive.rs` catches both.
    /// Reading descendants cannot be observed, under the fact the sweep asserts: no child
    /// of a comment holds an annotation.
    pub fn annotations(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() == SyntaxKind::Annotation)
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
    /// Reading descendant tokens cannot be observed: `tests/sweep.rs` asserts no child
    /// node holds a token of any slot's kind. Taking the last cannot either, since it
    /// asserts each token slot is written at most once.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
