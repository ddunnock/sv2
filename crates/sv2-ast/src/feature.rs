// SPDX-License-Identifier: MIT
// Copyright (c) 2026 David Dunnock <dunnoda@gmail.com>
//! A `KerML` feature: its prefix, its keyword or the `#` in the keyword's place, its
//! declaration, its value and its body.

use sv2_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::ast_node::AstNode;

/// One `KerML` feature.
///
/// ```text
/// Feature : Feature =
///     ( FeaturePrefix ( 'feature' | ownedRelationship += PrefixMetadataMember )
///       FeatureDeclaration?
///     | ( EndFeaturePrefix | BasicFeaturePrefix ) FeatureDeclaration
///     ) ValuePart? TypeBody                                       (KerML 8.2.4.3.1)
/// ```
///
/// `KerML` only: `SysML` has no `Feature` production, and no `.sysml` tree holds this
/// kind. Its parents are the feature memberships (`OwnedFeatureMember`,
/// `TypeFeatureMember`, `NamespaceFeatureMember`, `ReturnFeatureMember`) and `KerML`'s
/// `RelationshipBody`, which admits owned related elements (8.2.3.1).
///
/// **One prefix node for both alternatives.** This parser reads the second alternative's
/// `EndFeaturePrefix | BasicFeaturePrefix` inside a `FeaturePrefix` too (`feature`,
/// `crates/sv2-syntax/src/parser/feature.rs`), so every feature holds a `FeaturePrefix`
/// first, possibly empty, and the alternative is told by what follows it: the `feature`
/// keyword, a `PrefixMetadataMember`, or neither. With neither, the declaration is
/// required, since it is then the only thing that says a feature is here.
///
/// None of the five slots has a view yet, so the nodes come back raw and the keyword as a
/// token. A feature's body may hold features of its own, and its prefix may hold a cross
/// feature with a declaration of its own (`end [0..1] feature cart`), so every accessor
/// reads this node's direct children and nothing below them.
// node: Feature
pub struct Feature(SyntaxNode);

impl AstNode for Feature {
    const KIND: SyntaxKind = SyntaxKind::Feature;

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

impl Feature {
    /// The `FeaturePrefix`, a raw node because that kind has no view yet. Built in every
    /// feature, empty when nothing is written before the keyword or the declaration.
    ///
    /// Reading descendants rather than children cannot be observed: `tests/sweep.rs`
    /// asserts the prefix is the node's first child, so it is the first node found in
    /// preorder too.
    pub fn prefix(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeaturePrefix)
    }

    /// The `feature` keyword, in the first alternative's keyword form. `None` when a
    /// `PrefixMetadataMember` stands in its place, and in the second alternative.
    pub fn feature_keyword(&self) -> Option<SyntaxToken> {
        self.0
            .children_with_tokens()
            .filter_map(SyntaxElement::into_token)
            .find(|token| token.kind() == SyntaxKind::KwFeature)
    }

    /// The `PrefixMetadataMember` standing in the `feature` keyword's place, in the first
    /// alternative's other form: `abstract #Classified z2;`. A raw node, having no view yet.
    ///
    /// Only that one. The `#`s before it are the prefix's own (`FeaturePrefix`'s
    /// `PrefixMetadataMember*`), and in `#Classified #Security feature z1;` both are: the
    /// keyword is written, so the second alternative is not the one taken, and the
    /// first takes no `#` beside its keyword.
    pub fn prefix_metadata_member(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::PrefixMetadataMember)
    }

    /// The `FeatureDeclaration`, a raw node because that kind has no view yet. `None` only
    /// in the first alternative, where the declaration is optional: `#M;` declares nothing.
    pub fn declaration(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::FeatureDeclaration)
    }

    /// The `ValuePart`, `= e`, `:= e` or `default e`. A raw node, having no view yet.
    pub fn value_part(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::ValuePart)
    }

    /// The `TypeBody`, `;` or braces. A raw node, having no view yet.
    ///
    /// `Some` even when no body is written: `type_body`
    /// (`crates/sv2-syntax/src/parser/classifier.rs`) opens the node before it looks for
    /// a `;` or a `{`, so `feature f` followed by another member leaves a zero-width
    /// body, and `Parse::errors()` is the only signal
    /// (`tests/malformed/feature/body-missing.kerml`).
    pub fn body(&self) -> Option<SyntaxNode> {
        self.child(SyntaxKind::TypeBody)
    }

    /// This node's first child of `kind`.
    ///
    /// Taking the last instead cannot be observed: `tests/sweep.rs` asserts each slot is
    /// written at most once, in the clause's order. Every slot read through here reading
    /// descendants instead is caught by the sweep, the prefix's alone excepted (see
    /// [`prefix`](Self::prefix)): a body holds features with slots of their own, and a
    /// prefix may hold a cross feature with a declaration of its own.
    fn child(&self, kind: SyntaxKind) -> Option<SyntaxNode> {
        self.0.children().find(|child| child.kind() == kind)
    }
}
