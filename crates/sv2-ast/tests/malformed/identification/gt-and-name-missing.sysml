// Clause: KerML 8.2.3.1, SysML 8.2.2.2 --
//
//   Identification : Element =
//       ( '<' declaredShortName = NAME '>' )?
//       ( declaredName = NAME )?
//
// Inside the group the `>` is not optional. This file writes `package <b;`, which leaves
// it out and writes no declared name either, then a whole `package <c> C;`. No tree in
// the repository writes a short name with nothing after it (pinned by
// tests/corpus_counts.rs), and it is the one shape where the short name is the LAST
// token, so the one where reading "the last NAME" as the declared name would take the
// short name twice.
//
// Recovery (NOT a clause, and NOT an ADR): `identification`
// (crates/sv2-syntax/src/parser/namespace.rs) takes `<` and the short name `b`, expects
// `>`, which reports `;` and consumes nothing, and finds no name to take:
//
//   PackageDeclaration
//     KwPackage "package"
//     Identification "<b"
//       Lt "<"                            <- lt_token()
//       BasicName "b"                     <- short_name()
//                                         <- gt_token(): absent
//                                         <- name(): absent, `b` is not taken twice
//
// What that pins:
//
//  1. The parse still yields a tree, holding both packages.
//  2. The `>` is reported absent rather than guessed, and so is the declared name: `b` is
//     the short name only. Something reported it: one diagnostic, on the `;`.
//  3. The neighbours still answer. The root namespace still has both packages as its
//     members, and C's identification is whole in all four parts.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clauses for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package <b;
package <c> C;
