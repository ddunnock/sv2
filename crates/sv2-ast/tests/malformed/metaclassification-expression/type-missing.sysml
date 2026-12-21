// Clause: KerML 8.2.5.8.1 --
//
//   MetaclassificationExpression : OperatorExpression =
//       ownedRelationship += MetadataArgumentMember
//       ( operator = MetaclassificationTestOperator
//         ownedRelationship += TypeReferenceMember
//       | operator = MetaCastOperator
//         ownedRelationship += TypeResultMember )
//       ownedRelationship += EmptyResultMember
//   MetaclassificationTestOperator = '@@'
//   MetaCastOperator = 'meta'
//
// The type is not optional. This file leaves it out: `attribute x = a meta ;`, then a
// whole test `attribute y = b @@ C;`. No corpus file leaves it out (every pinned file
// parses with no diagnostic, which the corpus sweep requires), so the corpus never shows
// what stands in a missing type's place; nor does it write `@@`.
//
// Recovery (NOT a clause, and NOT an ADR): `metaclassification_expression`
// (crates/sv2-syntax/src/parser/expression.rs) is entered because `at_metaclassification`
// sees `a` followed by `meta`. It reads `a`, takes `meta`, and builds the TypeResultMember
// whatever follows, by `type_reference_member` (crates/sv2-syntax/src/parser/primary.rs).
// Its QualifiedName finds `;`, reports it, and consumes nothing, so the member spans
// nothing; the EmptyResultMember follows, and the `;` ends the attribute as usual:
//
//   FeatureValue
//     MetaclassificationExpression "a meta "
//       MetadataArgumentMember "a"        <- operand()
//       KwMeta "meta"                     <- operator()
//       TypeResultMember ""               <- type_member(): present, zero width
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two MetaclassificationExpressions.
//  2. The type is reported absent rather than guessed: its member spans nothing, and the
//     `;` is not taken into it. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's operand and operator are whole, and y's test is
//     whole in every part, its type member the test's own kind, TypeReferenceMember.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = a meta ;
	attribute y = b @@ C;
}
