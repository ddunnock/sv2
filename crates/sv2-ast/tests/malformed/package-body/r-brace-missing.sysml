// Clause: SysML 8.2.2.5.1, KerML 8.2.5.13 --
//
//   PackageBody = ';' | '{' PackageBodyElement* '}'
//
// A braced body closes with `}`. This file opens one and never closes it: `package A {`,
// then two whole members, `package B;` and `part x;`, then end of file. No corpus file
// does this (every pinned file parses with no diagnostic, which the corpus sweep
// requires).
//
// Recovery (NOT a clause, and NOT an ADR): `package_body`
// (crates/sv2-syntax/src/parser/namespace.rs) takes `{` and hands the rest to
// `body_elements`, which loops until the `}` or the end of the file; it meets the end,
// and `expect` reports the missing `}` there, consuming nothing. The trailing newline is
// trivia after the body, outside it:
//
//   Package "package A {...part x;"
//     PackageBody "{...part x;"
//       LBrace "{"                        <- l_brace_token()
//       PackageMember "package B;"        <- members(), first
//       PackageMember "part x;"           <- members(), second
//                                         <- r_brace_token(): absent
//
// What that pins:
//
//  1. The parse still yields a tree, the body holding both members.
//  2. The `}` is reported absent rather than guessed. Something reported it: one
//     diagnostic, at the end of the file.
//  3. The neighbours still answer. A's declaration names it, B is still a package whose
//     own body is its `;`, and x is still a member.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clauses for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package A {
	package B;
	part x;
