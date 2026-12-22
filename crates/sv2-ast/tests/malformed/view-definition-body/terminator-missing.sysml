// Clause: SysML 8.2.2.26.1 --
//
//   ViewDefinitionBody : ViewDefinition = ';' | '{' ViewDefinitionBodyItem* '}'
//
// A view definition's body is `;` or a braced run of items; it is never empty.
// This file writes `view def R` with neither, then a whole `view def S;`.
//
// Recovery (NOT a clause, and NOT an ADR): `view_definition_body`
// (crates/sv2-syntax/src/parser/view.rs) calls `braced_body`
// (crates/sv2-syntax/src/parser/body.rs), which opens the ViewDefinitionBody node first,
// finds neither `;` nor `{` at the next `view`, reports there with `error_expected`,
// which takes no token, and closes the node empty. The package body then reads
// `view def S;` as the next member:
//
//   PackageMember
//     ViewDefinition "view def R"
//       DefinitionDeclaration "R"      <- declaration(): still `R`
//       ViewDefinitionBody ""          <- zero width: no `;`, no `{`, no `}`, no items
//   PackageMember
//     ViewDefinition "view def S;"
//       DefinitionDeclaration "S"
//       ViewDefinitionBody ";"         <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two view definition bodies.
//  2. The first is present and empty: the view reports no `;`, no braces and no items
//     rather than taking the next definition as one. Something reported it: one
//     diagnostic, at the second `view`.
//  3. The neighbours still answer. The first definition's declaration is still `R`, and
//     the second body is whole, its `;` reported.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	view def R
	view def S;
}
