// Clause: KerML 8.2.5.8.1 --
//
//   BinaryOperatorExpression : OperatorExpression =
//       ownedRelationship += ArgumentMember
//       operator = BinaryOperator
//       ownedRelationship += ArgumentMember
//       ownedRelationship += EmptyResultMember
//   BinaryOperator = '|' | '&' | 'xor' | '..' | '==' | '!=' | '===' | '!=='
//       | '<' | '>' | '<=' | '>=' | '+' | '-' | '*' | '/' | '%' | '^' | '**'
//
// The right operand is not optional. This file leaves it out: `attribute x = a + ;`,
// then a whole `attribute y = b * c;`. No corpus file leaves it out (every pinned file
// parses with no diagnostic, which the corpus sweep requires), so the corpus never shows
// what stands in a missing operand's place.
//
// Recovery (NOT a clause, and NOT an ADR): `infix_tail`
// (crates/sv2-syntax/src/parser/expression.rs) sees `+` after `a`, opens the node around
// `a`, takes the operator, and builds the right operand's member whatever follows. The
// expression inside it finds `;`, reports it, and consumes nothing, so the member spans
// nothing; the EmptyResultMember follows, and the `;` ends the attribute as usual:
//
//   FeatureValue
//     BinaryOperatorExpression "a + "
//       ArgumentMember "a"                <- left_operand()
//       Plus "+"                          <- operator()
//       ArgumentMember ""                 <- right_operand(): present, zero width
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two BinaryOperatorExpressions.
//  2. The right operand is reported absent rather than guessed: it spans nothing, and the
//     `;` is not taken into it. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's left operand and operator are whole, and y's
//     expression is whole in every part, its operator `*`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = a + ;
	attribute y = b * c;
}
