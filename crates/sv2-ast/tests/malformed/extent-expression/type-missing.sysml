// Clause: KerML 8.2.5.8.1 --
//
//   ExtentExpression : OperatorExpression =
//       operator = 'all'
//       ownedRelationship += TypeReferenceMember
//
// The type is not optional. This file leaves it out: `attribute x = all ;`, then a whole
// `attribute y = all C;`. No corpus file leaves it out (every pinned file parses with no
// diagnostic, which the corpus sweep requires), so the corpus never shows what stands in
// a missing type's place.
//
// Recovery (NOT a clause, and NOT an ADR): `extent_expression`
// (crates/sv2-syntax/src/parser/expression.rs) is entered on `all`, takes it, and builds
// the TypeReferenceMember whatever follows, by `type_reference_member`
// (crates/sv2-syntax/src/parser/primary.rs). Its QualifiedName finds `;`, reports it, and
// consumes nothing, so the member spans nothing, and the `;` ends the attribute as usual:
//
//   FeatureValue
//     ExtentExpression "all "
//       KwAll "all"                       <- operator()
//       TypeReferenceMember ""            <- type_member(): present, zero width
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ExtentExpressions.
//  2. The type is reported absent rather than guessed: its member spans nothing, and the
//     `;` is not taken into it. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's operator is whole, and y's expression is whole in
//     both parts.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = all ;
	attribute y = all C;
}
