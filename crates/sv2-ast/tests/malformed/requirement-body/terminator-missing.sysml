// Clause: SysML 8.2.2.21.1 --
//
//   RequirementBody : Type = ';' | '{' RequirementBodyItem* '}'
//
// A requirement definition's body is `;` or a braced run of items; it is never empty.
// This file writes `requirement def R` with neither, then a whole `requirement def S;`.
//
// Recovery (NOT a clause, and NOT an ADR): `requirement_body`
// (crates/sv2-syntax/src/parser/requirement.rs) opens the RequirementBody node first,
// finds neither `;` nor `{` at the next `requirement`, reports there with
// `error_expected`, which takes no token, and closes the node empty. The package body
// then reads `requirement def S;` as the next member:
//
//   PackageMember
//     RequirementDefinition "requirement def R"
//       DefinitionDeclaration "R"      <- declaration(): still `R`
//       RequirementBody ""             <- zero width: no `;`, no `{`, no `}`, no items
//   PackageMember
//     RequirementDefinition "requirement def S;"
//       DefinitionDeclaration "S"
//       RequirementBody ";"            <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two requirement bodies.
//  2. The first is present and empty: the view reports no `;`, no braces and no items
//     rather than taking the next definition as one. Something reported it: one
//     diagnostic, at the second `requirement`.
//  3. The neighbours still answer. The first definition's declaration is still `R`, and
//     the second body is whole, its `;` reported.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	requirement def R
	requirement def S;
}
