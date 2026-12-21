// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A package declaration: `package` and the package's identification.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;
use crate::identification::Identification;

/// A package declaration.
///
/// ```text
/// PackageDeclaration = 'package' Identification
/// ```
///
/// `SysML` 8.2.2.5.1 and `KerML` 8.2.5.13, the same production in both. Built by
/// `package_declaration` (`crates/sv2-syntax/src/parser/namespace.rs`) under a `Package`
/// or a `LibraryPackage`. It is entered only once `package` has been seen, so the keyword
/// is always there, and it builds the `Identification` whether or not a name follows.
///
/// **An empty identification is well formed**: both its parts are optional, so `package;`
/// declares an unnamed package with no diagnostic. A reserved word is not a name, so
/// `package package C;` leaves the first identification empty too, but there the next
/// token cannot begin a body, which the parser reports
/// (`tests/malformed/package-declaration/name-is-a-keyword.sysml`).
///
/// The identification has a view and is returned typed. The keyword is this node's own
/// token.
// node: PackageDeclaration
pub struct PackageDeclaration(SyntaxNode);

impl AstNode for PackageDeclaration {
    const KIND: SyntaxKind = SyntaxKind::PackageDeclaration;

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

impl PackageDeclaration {
    /// The `package` keyword.
    ///
    /// This node's first own token that is not trivia. Taking the last is equivalent,
    /// because the sweep asserts the node owns exactly one; so is searching descendant
    /// tokens, because the sweep asserts the keyword is the node's first element.
    pub fn package_keyword(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| !sv2_syntax::is_trivia(token.kind()))
    }

    /// The `Identification`: the package's short name and name, either or both of which
    /// may be absent.
    ///
    /// Read from the direct children. Taking the last, or searching descendants, is
    /// equivalent, because the sweep asserts the identification is the node's one child
    /// node and an identification holds no node.
    pub fn identification(&self) -> Option<Identification> {
        self.0.children().find_map(Identification::cast)
    }
}
