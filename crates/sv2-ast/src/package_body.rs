// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A package body: `;`, or a braced run of members.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// A package body.
///
/// ```text
/// PackageBody = ';' | '{' PackageBodyElement* '}'                          (SysML)
/// PackageBody = ';' | '{' ( NamespaceBodyElement | ElementFilterMember )* '}'  (KerML)
/// ```
///
/// `SysML` 8.2.2.5.1 and `KerML` 8.2.5.13. Built by `package_body`
/// (`crates/sv2-syntax/src/parser/namespace.rs`) under a `Package` or a `LibraryPackage`.
/// **It opens the node first** and reports a missing `;` or `{` inside it, so a body
/// with neither is present and zero width, not absent; and the `}` is `expect`ed, so an
/// unclosed body has its `{` and no `}`
/// (`tests/malformed/package-body/r-brace-missing.sysml`).
///
/// The members are this node's child nodes, whichever membership each is: `PackageMember`
/// in `SysML`, `NonFeatureMember` and `NamespaceFeatureMember` in `KerML`, and
/// `AliasMember`, `Import` and `ElementFilterMember` in both. Several kinds, so they come
/// back raw with `kind()` as the discriminator (decision `ast-alternative-views`), as
/// `RootNamespace::members` does. The punctuation is this node's own tokens.
// node: PackageBody
pub struct PackageBody(SyntaxNode);

impl AstNode for PackageBody {
    const KIND: SyntaxKind = SyntaxKind::PackageBody;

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

impl PackageBody {
    /// The `;` of the empty form.
    pub fn semicolon_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::Semicolon)
    }

    /// The `{` opening the braced form.
    pub fn l_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::LBrace)
    }

    /// The members, in order: every child node, whichever membership it is.
    ///
    /// Recovery nodes are members, as they are of `RootNamespace`: a `SyntaxKind::Error`
    /// is not an alternative of either body production, yet one stands here wherever the
    /// parser could not make sense of the text between the braces. ADR-0002 admits
    /// everything that parses, carrying its diagnostics, so match on `kind()` to tell a
    /// member from a wound.
    pub fn members(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0.children()
    }

    /// The `}` closing the braced form. Absent when the body is unclosed, which the parser
    /// reports.
    pub fn r_brace_token(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::RBrace)
    }

    /// This node's own token of `kind`. Own tokens only: a member's body holds braces and
    /// semicolons of its own, so searching descendants is caught by the sweep. Taking the
    /// last is equivalent, because the sweep asserts at most one of each.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
