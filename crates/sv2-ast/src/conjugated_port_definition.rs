// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! The conjugated port definition every port definition implicitly declares.

use sv2_syntax::{SyntaxKind, SyntaxNode};

use crate::ast_node::AstNode;

/// The conjugated port definition of a port definition: the `~P` that `port def P;` gives
/// you without writing it.
///
/// ```text
/// ConjugatedPortDefinitionMember : OwningMembership =
///     ownedRelatedElement += ConjugatedPortDefinition
/// ConjugatedPortDefinition = ownedRelationship += PortConjugation
/// PortConjugation = { }
/// ```
///
/// `SysML` 8.2.2.12. Built by `conjugated_port_definition_member`
/// (`crates/sv2-syntax/src/parser/connection.rs`), which `port_definition` calls last,
/// after the port definition's `Definition`, and nowhere else. **It holds no token:** the
/// production writes nothing, so the node is zero width, and its one child, the
/// `PortConjugation`, is zero width too and holds nothing at all. The parser builds it so
/// that the tree carries the elements the abstract syntax puts there, rather than leaving
/// a consumer to synthesise them.
///
/// Zero width means **position does not identify it.** A port definition whose body is
/// never closed ends where a port definition nested in that body ends, so the two
/// conjugates sit at the same offset
/// (`tests/malformed/conjugated-port-definition/body-unclosed.sysml`). Which port
/// definition a conjugate belongs to is read from its ancestors, never from its range.
///
/// `port p : ~P;` builds none of this. The `~` there is a `ConjugatedPortTyping`
/// (8.2.2.12), which names this definition and does not declare one.
///
/// `PortConjugation` has a kind of its own and no view yet, so it is returned raw until it
/// does.
// node: ConjugatedPortDefinition
pub struct ConjugatedPortDefinition(SyntaxNode);

impl AstNode for ConjugatedPortDefinition {
    const KIND: SyntaxKind = SyntaxKind::ConjugatedPortDefinition;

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

impl ConjugatedPortDefinition {
    /// The `PortConjugation`: the relationship to the port definition this one conjugates
    /// (8.2.2.12). Always there, and zero width, because the production that builds it
    /// writes nothing; the definition it relates to is the enclosing port definition,
    /// which is sv2-resolve's to connect.
    ///
    /// A raw `SyntaxNode` of kind `PortConjugation`, because that kind has no view yet.
    ///
    /// Read from the direct children. Three mutations cannot be observed, each under a
    /// `tests/sweep.rs` assertion. Taking the last of the kind, and taking the first child
    /// whatever its kind, are equivalent because the sweep asserts the node's elements are
    /// exactly one `PortConjugation`; searching descendants is equivalent because it also
    /// asserts the `PortConjugation` holds nothing.
    pub fn conjugation(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::PortConjugation)
    }
}
