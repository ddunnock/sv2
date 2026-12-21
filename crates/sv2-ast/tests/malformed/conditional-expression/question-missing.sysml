// Clause: KerML 8.2.5.8.1 --
//
//   ConditionalExpression : OperatorExpression =
//       operator = 'if'
//       ownedRelationship += ArgumentMember '?'
//       ownedRelationship += ArgumentExpressionMember 'else'
//       ownedRelationship += ArgumentExpressionMember
//       ownedRelationship += EmptyResultMember
//
// The `?` separates the condition from the first branch. This file leaves it out:
// `attribute x = if a b else c;`, then a whole `attribute y = if d ? e else f;`. No
// corpus file leaves it out (every pinned file parses with no diagnostic, which the corpus
// sweep requires), so the corpus never shows where the condition ends without one.
//
// Recovery (NOT a clause, and NOT an ADR): `conditional_expression`
// (crates/sv2-syntax/src/parser/expression.rs) reads `a` as the condition, which ends at
// `b`, since `a b` is no expression. It then `expect`s `?`
// (crates/sv2-syntax/src/parser/recovery.rs), which reports the `b` and consumes nothing,
// and reads `b` as the first branch, so the branches are where they would have been:
//
//   FeatureValue
//     ConditionalExpression "if a b else c"
//       KwIf "if"                         <- if_keyword()
//       ArgumentMember "a"                <- condition()
//                                         <- question_token(): None
//       ArgumentExpressionMember "b"      <- then_branch()
//       KwElse "else"                     <- else_keyword()
//       ArgumentExpressionMember "c"      <- else_branch()
//       EmptyResultMember ""              <- result()
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ConditionalExpressions.
//  2. The `?` is reported absent rather than guessed: question_token() answers None, and
//     the condition does not swallow the branch. Something reported it: one diagnostic,
//     on the `b`.
//  3. The neighbours still answer. x's branches and `else` are whole, and y's conditional
//     is whole in every part.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.5.8.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	attribute x = if a b else c;
	attribute y = if d ? e else f;
}
