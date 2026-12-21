// Clause: KerML 8.2.5.8.1 --
//
//   UnaryOperatorExpression : OperatorExpression =
//       operator = UnaryOperator
//       ownedRelationship += ArgumentMember
//       ownedRelationship += EmptyResultMember
//   UnaryOperator = '+' | '-' | '~' | 'not'
//
// The operand is not optional. This file leaves it out: `attribute x = - ;`, then a whole
// `attribute y = not b;`. No corpus file leaves it out (every pinned file parses with no
// diagnostic, which the corpus sweep requires), so the corpus never shows what stands in
// a missing operand's place.
//
// Recovery (NOT a clause, and NOT an ADR): `unary_operator_expression`
// (crates/sv2-syntax/src/parser/expression.rs) is entered on `-`, takes it, and builds
// the operand's member whatever follows. The expression inside it finds `;`, reports it,
// and consumes nothing, so the member spans nothing; the EmptyResultMember follows, and
// the `;` ends the attribute as usual:
//
//   FeatureValue
//     UnaryOperatorExpression "- "
//       Minus "-"                         <- operator()
//       ArgumentMember ""                 <- operand(): present, zero width
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two UnaryOperatorExpressions.
//  2. The operand is reported absent rather than guessed: it spans nothing, and the `;`
//     is not taken into it. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's operator is whole, and y's expression is whole in
//     every part, its operator `not`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = - ;
	attribute y = not b;
}
