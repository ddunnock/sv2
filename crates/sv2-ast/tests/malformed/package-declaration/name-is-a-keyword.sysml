// Clause: SysML 8.2.2.5.1, KerML 8.2.5.13 --
//
//   PackageDeclaration = 'package' Identification
//   PackageBody = ';' | '{' PackageBodyElement* '}'
//
// and Identification (SysML 8.2.2.2) is `( '<' NAME '>' )? NAME?`, where a NAME is never
// a reserved word (KerML 8.2.2.3, 8.2.2.6). This file writes `package package C;`: the
// second `package` cannot be the first one's name, so the first declaration names
// nothing, and then no `;` or `{` follows it. No corpus file does this (every pinned file
// parses with no diagnostic, which the corpus sweep requires).
//
// Recovery (NOT a clause, and NOT an ADR): `package_declaration`
// (crates/sv2-syntax/src/parser/namespace.rs) takes `package` and builds its
// Identification, which finds no name (`at_name` rejects the reserved word) and spans
// nothing. `package_body` then opens its node, finds neither `;` nor `{`, reports the
// second `package`, and closes empty; the body loop above begins a second package there:
//
//   Package "package "
//     PackageDeclaration "package "
//       KwPackage "package"               <- package_keyword()
//       Identification ""                 <- identification(): present, empty
//     PackageBody ""
//   Package "package C;"
//     PackageDeclaration "package C"      <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two packages.
//  2. The name is reported absent rather than guessed: the reserved word is not taken for
//     it, and the identification answers no name. Something reported it: one diagnostic,
//     on the second `package`.
//  3. The neighbours still answer. Each package answers its declaration, the first its
//     zero-width body, and the second declaration is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clauses for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package package C;
