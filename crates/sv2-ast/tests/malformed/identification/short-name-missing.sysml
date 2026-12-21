// Clause: KerML 8.2.3.1, SysML 8.2.2.2 --
//
//   Identification : Element =
//       ( '<' declaredShortName = NAME '>' )?
//       ( declaredName = NAME )?
//
// Inside the group the NAME is not optional: a `<` is followed by a short name. This file
// writes `package <> B;`, then a whole `package <c> C;`. No corpus file writes an empty
// short name (every pinned file parses with no diagnostic, which the corpus sweep
// requires).
//
// Recovery (NOT a clause, and NOT an ADR): `identification`
// (crates/sv2-syntax/src/parser/namespace.rs) takes `<`, asks `expect_name` for the short
// name, which reports `>` and consumes nothing, takes `>`, and then takes `B` as the
// declared name:
//
//   PackageDeclaration
//     KwPackage "package"
//     Identification "<> B"
//       Lt "<"                            <- lt_token()
//                                         <- short_name(): absent
//       Gt ">"                            <- gt_token()
//       BasicName "B"                     <- name(): the declared name, not the short one
//
// What that pins:
//
//  1. The parse still yields a tree, holding both packages.
//  2. The short name is reported absent rather than guessed: `B` is not taken for it.
//     Something reported it: one diagnostic, on the `>`.
//  3. The neighbours still answer. The root namespace still has both packages as its
//     members, and C's identification is whole in all four parts.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clauses for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package <> B;
package <c> C;
