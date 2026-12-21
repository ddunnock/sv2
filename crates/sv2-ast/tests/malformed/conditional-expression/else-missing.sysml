// Clause: KerML 8.2.5.8.1 --
//
//   ConditionalExpression : OperatorExpression =
//       operator = 'if'
//       ownedRelationship += ArgumentMember '?'
//       ownedRelationship += ArgumentExpressionMember 'else'
//       ownedRelationship += ArgumentExpressionMember
//       ownedRelationship += EmptyResultMember
//
// The `else` and its branch are not optional. This file leaves both out: `attribute x =
// if a ? b;`, then a whole `attribute y = if c ? d else e;`. The pinned corpus writes
// `else` in every conditional; the one written without, in
// tests/rejection/conditional-expression-requires-an-else.sysml, is a rejection file,
// which says the text is wrong and not what the tree looks like.
//
// Recovery (NOT a clause, and NOT an ADR): `conditional_expression`
// (crates/sv2-syntax/src/parser/expression.rs) reads the condition, `?` and the first
// branch, then `expect`s `else` (crates/sv2-syntax/src/parser/recovery.rs), which reports
// the `;` and consumes nothing. It builds the second branch regardless, over nothing, and
// the EmptyResultMember after it; the `;` then ends the attribute as usual:
//
//   FeatureValue
//     ConditionalExpression "if a ? b"
//       KwIf "if"                         <- if_keyword()
//       ArgumentMember "a"                <- condition()
//       Question "?"                      <- question_token()
//       ArgumentExpressionMember "b"      <- then_branch()
//                                         <- else_keyword(): None
//       ArgumentExpressionMember ""       <- else_branch(): present, zero width
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ConditionalExpressions.
//  2. The `else` is reported absent rather than guessed: else_keyword() answers None and
//     the else branch spans nothing. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. x's condition, `?` and then branch are whole, and y's
//     conditional is whole in every part.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = if a ? b;
	attribute y = if c ? d else e;
}
