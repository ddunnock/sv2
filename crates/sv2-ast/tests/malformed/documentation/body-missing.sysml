// Clause: SysML 8.2.2.4.2 --
//
//   Documentation =
//       'doc' Identification ( 'locale' locale = STRING_VALUE )?
//       body = REGULAR_COMMENT
//
// The body is not optional. This file writes `doc d` with no body, then a whole
// `doc e /* e */`.
//
// Recovery (NOT a clause, and NOT an ADR): `documentation`
// (crates/sv2-syntax/src/parser/annotation.rs) takes `doc` and the identification, finds
// no `locale`, and `expect`s the REGULAR_COMMENT at the next `doc`. That reports there
// and consumes nothing, so the first documentation comment ends after its name, holding
// no body, and the second is read whole as the next member:
//
//   PackageMember
//     Documentation "doc d"
//       KwDoc "doc"
//       Identification "d"       <- identification(): still `d`
//                                <- body(): None
//   PackageMember
//     Documentation "doc e /* e */"   <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two documentation comments.
//  2. The first one's body is absent: the view reports no body and does not take the
//     next one's. Something reported it: one diagnostic, at the second `doc`.
//  3. The neighbours still answer. The first one's identification is still `d`, and the
//     second documentation comment is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	doc d
	doc e /* e */
}
