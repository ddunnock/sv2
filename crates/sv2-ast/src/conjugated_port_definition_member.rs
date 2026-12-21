// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! The membership by which a port definition owns its conjugate.

use sv2_syntax::{SyntaxKind, SyntaxNode};

use crate::ast_node::AstNode;
use crate::conjugated_port_definition::ConjugatedPortDefinition;

/// The membership by which a port definition owns the conjugate it implicitly declares.
///
/// ```text
/// ConjugatedPortDefinitionMember : OwningMembership =
///     ownedRelatedElement += ConjugatedPortDefinition
/// ```
///
/// `SysML` 8.2.2.12. Built by `conjugated_port_definition_member`
/// (`crates/sv2-syntax/src/parser/connection.rs`), which `port_definition` calls last and
/// nothing else calls, so it is always a [`PortDefinition`](crate::PortDefinition)'s last
/// child. Like the [`ConjugatedPortDefinition`] it holds, **it holds no token** and is zero
/// width, so which port definition owns it is read from its parent, never from its range
/// (`tests/malformed/conjugated-port-definition/body-unclosed.sysml`).
///
/// The conjugated port definition has a view and is returned typed.
// node: ConjugatedPortDefinitionMember
pub struct ConjugatedPortDefinitionMember(SyntaxNode);

impl AstNode for ConjugatedPortDefinitionMember {
    const KIND: SyntaxKind = SyntaxKind::ConjugatedPortDefinitionMember;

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

impl ConjugatedPortDefinitionMember {
    /// The `ConjugatedPortDefinition` this membership owns. Always there, because the
    /// production that builds the member builds it too and writes nothing that could be
    /// missing.
    ///
    /// Read from the direct children. Three mutations cannot be observed, each under a
    /// `tests/sweep.rs` assertion. Taking the last, and taking the first child whatever its
    /// kind, are equivalent because the sweep asserts the member's elements are exactly
    /// one `ConjugatedPortDefinition`; searching descendants is equivalent because the
    /// member's own child is the first node below it in preorder.
    pub fn conjugated_port_definition(&self) -> Option<ConjugatedPortDefinition> {
        self.0.children().find_map(ConjugatedPortDefinition::cast)
    }
}
