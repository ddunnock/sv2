// Clause: KerML 8.2.3.1, SysML 8.2.2.2 --
//
//   Identification : Element =
//       ( '<' declaredShortName = NAME '>' )?
//       ( declaredName = NAME )?
//
// Inside the group the `>` is not optional. This file writes `package <a A;`, then a
// whole `package <c> C;`. No corpus file leaves the `>` out; one rejection file does
// (tests/rejection/short-name-unclosed.sysml), swept as a whole file.
//
// Recovery (NOT a clause, and NOT an ADR): `identification`
// (crates/sv2-syntax/src/parser/namespace.rs) takes `<` and the short name `a`, expects
// `>`, which reports `A` and consumes nothing, and then takes `A` as the declared name,
// because a name is what may follow the group:
//
//   PackageDeclaration
//     KwPackage "package"
//     Identification "<a A"
//       Lt "<"                            <- lt_token()
//       BasicName "a"                     <- short_name()
//                                         <- gt_token(): absent
//       BasicName "A"                     <- name()
//
// What that pins:
//
//  1. The parse still yields a tree, holding both packages.
//  2. The `>` is reported absent rather than guessed, and the two names keep their places:
//     the first is the short name, the second the declared name. Something reported it:
//     one diagnostic, on `A`.
//  3. The neighbours still answer. The root namespace still has both packages as its
//     members, and C's identification is whole in all four parts.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clauses for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package <a A;
package <c> C;
