// Clause: SysML 8.2.2.4.3 --
//
//   TextualRepresentation =
//       ( 'rep' Identification )?
//       'language' language = STRING_VALUE
//       body = REGULAR_COMMENT
//
// The language name is not optional. This file writes `rep r language /* x */` with no
// string, then a whole `language "y" /* y */`.
//
// Recovery (NOT a clause, and NOT an ADR): `textual_representation`
// (crates/sv2-syntax/src/parser/annotation.rs) takes `rep`, the identification and
// `language`, then `expect`s the STRING_VALUE at the body. That reports there and
// consumes nothing, so the body is still read as this representation's own, and the
// second is read whole as the next member:
//
//   DefinitionMember
//     TextualRepresentation "rep r language /* x */"
//       KwRep "rep"
//       Identification "r"       <- identification(): still `r`
//       KwLanguage "language"
//                                <- language(): None
//       RegularComment "/* x */" <- body(): still its own
//   DefinitionMember
//     TextualRepresentation "language \"y\" /* y */"   <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two textual representations.
//  2. The first one's language name is absent: the view reports none and does not take
//     the next one's. Something reported it: one diagnostic, at the first body.
//  3. The neighbours still answer. The first one's identification is still `r` and its
//     body is still `/* x */`, and the second representation is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
action def A {
	rep r language /* x */
	language "y" /* y */
}
