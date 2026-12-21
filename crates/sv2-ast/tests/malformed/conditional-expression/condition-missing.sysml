// Clause: KerML 8.2.5.8.1 --
//
//   ConditionalExpression : OperatorExpression =
//       operator = 'if'
//       ownedRelationship += ArgumentMember '?'
//       ownedRelationship += ArgumentExpressionMember 'else'
//       ownedRelationship += ArgumentExpressionMember
//       ownedRelationship += EmptyResultMember
//
// The condition is not optional. This file leaves it out: `attribute x = if ? b else c;`,
// then a whole `attribute y = if d ? e else f;`. No corpus file leaves it out (every
// pinned file parses with no diagnostic, which the corpus sweep requires), so the corpus
// never shows what stands in a condition's place.
//
// Recovery (NOT a clause, and NOT an ADR): `conditional_expression`
// (crates/sv2-syntax/src/parser/expression.rs) builds the ArgumentMember whatever
// follows; the expression inside it finds `?`, reports it, and consumes nothing, so the
// member spans nothing. The `?`, both branches and the `else` are then read as written:
//
//   FeatureValue
//     ConditionalExpression "if ? b else c"
//       KwIf "if"                         <- if_keyword()
//       ArgumentMember ""                 <- condition(): present, zero width
//       Question "?"                      <- question_token()
//       ArgumentExpressionMember "b"      <- then_branch()
//       KwElse "else"                     <- else_keyword()
//       ArgumentExpressionMember "c"      <- else_branch()
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ConditionalExpressions.
//  2. The condition is reported absent rather than guessed: it spans nothing, and the `?`
//     is not taken into it. Something reported it: one diagnostic, on the `?`.
//  3. The neighbours still answer. x's `?`, branches and `else` are whole, and y's
//     conditional is whole in every part.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = if ? b else c;
	attribute y = if d ? e else f;
}
