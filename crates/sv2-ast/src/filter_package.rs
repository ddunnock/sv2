// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A filter package: the import it filters, and the filter conditions in brackets.

use sv2_syntax::{SyntaxKind, SyntaxNode};

use crate::ast_node::AstNode;
use crate::import_declaration::ImportDeclaration;

/// The package a filtered import makes: `vehicle::**[@Safety]`.
///
/// ```text
/// SysML:  FilterPackage : Package =
///             ownedRelationship += FilterPackageImport
///             ( ownedRelationship += FilterPackageMember )+         (SysML 8.2.2.5.1)
///         FilterPackageImport : Import = ImportDeclaration { visibility = 'public' }
/// KerML:  FilterPackage : Package =
///             ownedRelationship += ImportDeclaration
///             ( ownedRelationship += FilterPackageMember )+         (KerML 8.2.3.4.2)
/// ```
///
/// Its parent is a `NamespaceImport`, its second alternative, which holds it and nothing
/// else (`importedNamespace = FilterPackage`).
///
/// **The two languages build different trees from the same text** (ADR-0015), as they do
/// for `Dependency`. `SysML` wraps the filtered import's declaration in a
/// `FilterPackageImport`, which the specification uses without defining (deviation
/// `FilterPackageImport`, `follow_spec`); `KerML` holds the `ImportDeclaration` directly.
/// The view answers for its own children only (`.claude/rules/ast.md`, "A kind whose tree
/// depends on the language"), so [`declaration`](Self::declaration) answers in `KerML`
/// and is `None` in `SysML`, and [`filter_package_import`](Self::filter_package_import)
/// answers in `SysML` and is `None` in `KerML`. A caller holding a `SysML` filter package
/// asks the `FilterPackageImport` for its declaration.
///
/// This parser opens the node around an import it has already read (`filter_package`,
/// `crates/sv2-syntax/src/parser/import.rs`), so the filtered import's name and `**` are
/// inside the first child and are not this node's. The node holds no token of its own
/// except trivia between two members; the brackets are the members'.
// node: FilterPackage
pub struct FilterPackage(SyntaxNode);

impl AstNode for FilterPackage {
    const KIND: SyntaxKind = SyntaxKind::FilterPackage;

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

impl FilterPackage {
    /// The `ImportDeclaration` of the import filtered: in `KerML` only, where it is this
    /// node's first child. `None` in `SysML`, where it is the `FilterPackageImport`'s.
    ///
    /// Read from the direct children. Reading descendants is not equivalent and is
    /// caught: in `SysML` the declaration lies one level down, inside the
    /// `FilterPackageImport`, and would be answered here. Taking the last matching child
    /// rather than the first cannot be observed, because `tests/sweep.rs` asserts the node
    /// holds one import and then members only, so there is never a second.
    pub fn declaration(&self) -> Option<ImportDeclaration> {
        self.0.children().find_map(ImportDeclaration::cast)
    }

    /// The `FilterPackageImport` wrapping the import filtered: in `SysML` only. `None` in
    /// `KerML`, which writes no such production.
    ///
    /// A raw `SyntaxNode` of kind `FilterPackageImport`, because that kind has no view
    /// yet. It holds the `ImportDeclaration` alone: its action sets the visibility to
    /// `public` and consumes no token (`SysML` 8.2.2.5.1).
    ///
    /// Read from the direct children. Reading descendants cannot be observed, under a
    /// fact `tests/sweep.rs` asserts: a filter package of the `KerML` form holds no
    /// `FilterPackageImport` beneath it, the production being `SysML`'s alone. So in
    /// `SysML` the first found in preorder is the first child, and in `KerML` there is
    /// none to find.
    pub fn filter_package_import(&self) -> Option<SyntaxNode> {
        self.0
            .children()
            .find(|child| child.kind() == SyntaxKind::FilterPackageImport)
    }

    /// The `FilterPackageMember`s, one per `[...]`, in source order.
    ///
    /// Raw `SyntaxNode`s, because that kind has no view yet. Each holds its own `[`, its
    /// condition and its `]`. The grammar requires at least one, and this parser opens a
    /// filter package only at a `[`, so a filter package with none is not built.
    ///
    /// Read from the direct children. Reading descendants is not equivalent: a condition
    /// may hold a filter package of its own. In `SysML` a `CollectExpression`'s body
    /// (`KerML` 8.2.5.8.2) is read as a `CalculationBody` (deviation `ExpressionBody`),
    /// whose items reach `Import` through `ActionBodyItem` and `NonBehaviorBodyItem`
    /// (8.2.2.19, 8.2.2.17.1). No tree in the repository writes a filter package inside
    /// another's condition (pinned by `tests/corpus_counts.rs`), so the mutation survives
    /// the sweep, and `tests/positive.rs` writes one by hand to catch it.
    pub fn members(&self) -> impl Iterator<Item = SyntaxNode> {
        self.0
            .children()
            .filter(|child| child.kind() == SyntaxKind::FilterPackageMember)
    }
}
