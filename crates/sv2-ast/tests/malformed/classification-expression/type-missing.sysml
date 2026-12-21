// Clause: KerML 8.2.5.8.1 --
//
//   ClassificationExpression : OperatorExpression =
//       ( ownedRelationship += ArgumentMember )?
//       ( operator = ClassificationTestOperator
//         ownedRelationship += TypeReferenceMember
//       | operator = CastOperator
//         ownedRelationship += TypeResultMember )
//       ownedRelationship += EmptyResultMember
//   ClassificationTestOperator = 'istype' | 'hastype' | '@'
//   CastOperator = 'as'
//
// The type is not optional. This file leaves it out: `attribute x = a istype ;`, then a
// whole cast `attribute y = b as C;`. No corpus file leaves it out (every pinned file
// parses with no diagnostic, which the corpus sweep requires), so the corpus never shows
// what stands in a missing type's place.
//
// Recovery (NOT a clause, and NOT an ADR): `infix_tail`
// (crates/sv2-syntax/src/parser/expression.rs) sees `istype` after `a`, opens the node
// around `a`, takes the operator, and builds the TypeReferenceMember whatever follows, by
// `type_reference_member` (crates/sv2-syntax/src/parser/primary.rs). Its QualifiedName
// finds `;`, reports it, and consumes nothing, so the member spans nothing; the
// EmptyResultMember follows, and the `;` ends the attribute as usual:
//
//   FeatureValue
//     ClassificationExpression "a istype "
//       ArgumentMember "a"                <- operand()
//       KwIstype "istype"                 <- operator()
//       TypeReferenceMember ""            <- type_member(): present, zero width
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ClassificationExpressions.
//  2. The type is reported absent rather than guessed: its member spans nothing, and the
//     `;` is not taken into it. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's operand and operator are whole, and y's cast is
//     whole in every part, its type member the cast's own kind, TypeResultMember.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = a istype ;
	attribute y = b as C;
}
