// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A textual representation: its optional `rep` header, its `language` keyword, its
//! language name and its `/* ... */` body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;
use crate::identification::Identification;

/// One textual representation, its owner written in another language.
///
/// ```text
/// TextualRepresentation =
///     ( 'rep' Identification )?
///     'language' language = STRING_VALUE
///     body = REGULAR_COMMENT                         (SysML 8.2.2.4.3, KerML 8.2.3.3.3)
/// ```
///
/// The same production and the same tree in both languages (`textual_representation`,
/// `crates/sv2-syntax/src/parser/annotation.rs`).
///
/// The `Identification` is typed; the keywords, the language name and the body are
/// tokens. The parser reads the node with comments significant, so the body is a
/// `RegularComment` token of this node.
// node: TextualRepresentation
pub struct TextualRepresentation(SyntaxNode);

impl AstNode for TextualRepresentation {
    const KIND: SyntaxKind = SyntaxKind::TextualRepresentation;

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

impl TextualRepresentation {
    /// The `rep` keyword, `None` when the header is not written (`language "alf" /* */`).
    pub fn rep_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwRep)
    }

    /// The `Identification` after `rep`. Present exactly when `rep` is, since the clause
    /// writes it only inside the header, and zero width when `rep` names nothing
    /// (`rep language "x" /* ... */`).
    ///
    /// Reading descendants, or taking the last, cannot be observed: `tests/sweep.rs`
    /// asserts it is the node's one child node.
    pub fn identification(&self) -> Option<Identification> {
        self.0.children().find_map(Identification::cast)
    }

    /// The `language` keyword. `None` only when it is missing, which the parser reports.
    pub fn language_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwLanguage)
    }

    /// The language name, the `STRING_VALUE` after `language`, quotes included. `None`
    /// only when it is missing, which the parser reports.
    pub fn language(&self) -> Option<SyntaxToken> {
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
