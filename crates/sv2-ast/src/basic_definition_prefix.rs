// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! The basic prefix of a definition: `abstract` or `variation`.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// The one keyword a definition may open with before its extension keywords.
///
/// ```text
/// BasicDefinitionPrefix =
///     isAbstract ?= 'abstract' | isVariation ?= 'variation'      (SysML 8.2.2.6.1)
/// ```
///
/// Held by `DefinitionPrefix`, `OccurrenceDefinitionPrefix`, `IndividualDefinition` and
/// `ExtendedDefinition`. The node is one keyword and nothing else: every caller of
/// `basic_definition_prefix` (`crates/sv2-syntax/src/parser/definition.rs`) opens it only
/// at `abstract` or `variation`, so exactly one of the two accessors below answers. Both
/// written (`variation abstract part def`) is not this node holding two: the parser
/// leaves the first outside the member as an error and the second is the prefix.
// node: BasicDefinitionPrefix
pub struct BasicDefinitionPrefix(SyntaxNode);

impl AstNode for BasicDefinitionPrefix {
    const KIND: SyntaxKind = SyntaxKind::BasicDefinitionPrefix;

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

impl BasicDefinitionPrefix {
    /// The `abstract` keyword, `None` when the prefix is `variation`.
    pub fn abstract_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwAbstract)
    }

    /// The `variation` keyword, `None` when the prefix is `abstract`.
    pub fn variation_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwVariation)
    }

    /// This node's first direct token of `kind`.
    ///
    /// The node has no child node and one token, which `tests/sweep.rs` asserts, so
    /// reading descendants or taking the last cannot be observed.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
