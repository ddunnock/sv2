// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! An interface definition: its prefix, its `interface def` keywords, its declaration and
//! its body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;
use crate::definition_declaration::DefinitionDeclaration;
use crate::occurrence_definition_prefix::OccurrenceDefinitionPrefix;

/// An interface definition.
///
/// ```text
/// InterfaceDefinition = OccurrenceDefinitionPrefix 'interface' 'def'
///                       DefinitionDeclaration InterfaceBody
/// ```
///
/// `SysML` 8.2.2.14.1. Built by `interface_definition`
/// (`crates/sv2-syntax/src/parser/connection.rs`). It takes the declaration and the body
/// directly, so there is **no `Definition` node** here, and the two are this view's own
/// children. The body is an `InterfaceBody`, whose items are `InterfaceBodyItem`s
/// (8.2.2.14.1); a `DefinitionMember` is one, so the body may nest another definition.
///
/// **Both keywords are always there.** `at_interface_definition` begins an interface
/// definition only on `interface` followed by `def`, so `interface A def B;` is an
/// `InterfaceUsage` and builds no interface definition at all
/// (`tests/malformed/interface-definition/def-missing.sysml`). A missing `def` is therefore
/// a missing node, never a node missing its keyword, and the keyword accessors answer
/// `None` on no tree this parser builds.
///
/// The prefix and the declaration have views and are returned typed. `InterfaceBody` has a
/// kind of its own and no view yet, so it is returned raw until it does. The keywords are
/// this node's own tokens.
// node: InterfaceDefinition
pub struct InterfaceDefinition(SyntaxNode);

impl AstNode for InterfaceDefinition {
    const KIND: SyntaxKind = SyntaxKind::InterfaceDefinition;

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

impl InterfaceDefinition {
    /// The `OccurrenceDefinitionPrefix`: `abstract` or `variation`, `individual`, and the
    /// user-defined keywords. Built even when nothing is written, so usually present and
    /// zero width (`OccurrenceDefinitionPrefix`).
    ///
    /// Read from the direct children. Reading descendants cannot be observed: the sweep
    /// asserts the prefix is the node's first element, so preorder reaches it first.
    pub fn prefix(&self) -> Option<OccurrenceDefinitionPrefix> {
        self.0.children().find_map(OccurrenceDefinitionPrefix::cast)
    }

    /// The `interface` keyword.
    pub fn interface_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwInterface)
    }

    /// The `def` keyword: the one written straight after `interface`. A second `def` is
    /// not this node's. It is left in an `Error` beside the member, as a name
    /// (`tests/malformed/interface-definition/def-written-twice.sysml`).
    pub fn def_keyword(&self) -> Option<SyntaxToken> {
        self.token(SyntaxKind::KwDef)
    }

    /// The `DefinitionDeclaration`: the identification and the subclassification part.
    /// Built even when nothing is written, so present and zero width after a `def` with
    /// no name.
    ///
    /// Typed: its identification and its subclassification part belong to that node, so
    /// ask it.
    pub fn declaration(&self) -> Option<DefinitionDeclaration> {
        self.child(SyntaxKind::DefinitionDeclaration)
            .and_then(DefinitionDeclaration::cast)
    }

    /// The `InterfaceBody`: `;`, or `{` and its items and `}`. Zero width when neither
    /// `;` nor `{` follows the declaration, which the parser reports.
    ///
    /// A raw `SyntaxNode` of kind `InterfaceBody`, because that kind has no view yet.
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::InterfaceBody)
    }

    /// The first direct child of `kind`.
    ///
    /// Two mutations of this cannot be observed, each under a `tests/sweep.rs` assertion.
    /// Taking the last is equivalent because the sweep asserts the node's elements are
    /// exactly `OccurrenceDefinitionPrefix 'interface' 'def' DefinitionDeclaration
    /// InterfaceBody`, one of each. Searching descendants is equivalent because it also
    /// asserts the prefix holds neither kind and the declaration holds no body, so each is
    /// the first of its kind in preorder; the body, which may nest another interface
    /// definition, comes after both.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }

    /// The first of this node's own tokens of `kind`.
    ///
    /// Two mutations of this cannot be observed, and each names the `tests/sweep.rs`
    /// assertion that holds it up. Taking the last token of the kind is equivalent because
    /// the sweep asserts the node's elements are exactly the production's, one of each.
    /// Searching descendant tokens is equivalent because it also asserts the prefix, the
    /// only element before the keywords, holds neither; an interface definition nested
    /// in the body comes after them in preorder. Taking the first own token whatever its
    /// kind is not equivalent, and is caught: it answers `interface` for `def`.
    fn token(&self, kind: SyntaxKind) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == kind)
    }
}
