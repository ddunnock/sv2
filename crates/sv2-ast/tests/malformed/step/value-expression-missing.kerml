// Clause: KerML 8.2.5.6.2 --
//
//   Step = FeaturePrefix 'step' FeatureDeclaration ValuePart? TypeBody
//   ValuePart = ownedRelationship += FeatureValue
//   FeatureValue = ( '=' | ':=' | 'default' ( '=' | ':=' )? ) OwnedExpression
//                                                                 (SysML 8.2.2.6.2)
//
// A value part is its `=` and an expression; the expression is not optional. This file
// writes the `=` and leaves the expression out: `step s : B =;`, then a whole
// `step t : B;`. No corpus file writes a step with a value part at all (pinned by
// tests/corpus_counts.rs), so the corpus never shows one without its expression.
//
// Recovery (NOT a clause, and NOT an ADR): `kerml_step`
// (crates/sv2-syntax/src/parser/kernel.rs) sees the `=` and calls `value_part`
// (crates/sv2-syntax/src/parser/feature.rs), whose `feature_value` takes the `=` and
// then reads an OwnedExpression. That reports at the `;` and consumes nothing, so the
// value part holds the `=` alone, and the `;` is still the step's body:
//
//   OwnedFeatureMember
//     Step "step s : B =;"
//       FeaturePrefix ""
//       KwStep "step"
//       FeatureDeclaration "s : B"   <- declaration()
//       ValuePart "="                <- value_part(): present, holding no expression
//       TypeBody ";"                 <- body(): the `;`
//   OwnedFeatureMember
//     Step "step t : B;"             <- whole, with no value part
//
// What that pins:
//
//  1. The parse still yields a tree, holding two steps.
//  2. The first step's value part is the `=` alone: the view reports the slot the text
//     wrote, and nothing beneath it is an expression. Something reported it: one
//     diagnostic, at the `;`.
//  3. The neighbours still answer. The first step's body is still its `;`, and the second
//     step is whole, with no value part.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
behavior P {
	step s : B =;
	step t : B;
}
