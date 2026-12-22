// Clause: SysML 8.2.2.4.2 --
//
//   Comment =
//       ( 'comment' Identification
//         ( 'about' ownedRelationship += Annotation
//           ( ',' ownedRelationship += Annotation )* )? )?
//       ( 'locale' locale = STRING_VALUE )?
//       body = REGULAR_COMMENT
//
// The body is the one part a comment cannot leave out. This file writes
// `comment c about A` with no body, then a whole `comment d /* d */`.
//
// Recovery (NOT a clause, and NOT an ADR): `comment`
// (crates/sv2-syntax/src/parser/annotation.rs) reads the header, finds no `locale`, and
// `expect`s the REGULAR_COMMENT at the next `comment` keyword. That reports there and
// consumes nothing, so the first comment ends after its annotation, holding no body, and
// the second is read whole as the next member:
//
//   PackageMember
//     Comment "comment c about A"
//       KwComment "comment"
//       Identification "c"
//       KwAbout "about"
//       Annotation "A"          <- annotations(): still `A`
//                               <- body(): None
//   PackageMember
//     Comment "comment d /* d */"   <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two comments.
//  2. The first comment's body is absent: the view reports no body and does not take the
//     next comment's. Something reported it: one diagnostic, at the second `comment`.
//  3. The neighbours still answer. The first comment's identification and annotation are
//     still `c` and `A`, and the second comment is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	comment c about A
	comment d /* d */
}
