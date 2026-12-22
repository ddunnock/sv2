// Clause: SysML 8.2.2.17.1 --
//
//   ActionDefinition =
//       OccurrenceDefinitionPrefix 'action' 'def'
//       DefinitionDeclaration ActionBody
//   ActionBody : Type = ';' | '{' ActionBodyItem* '}'
//
// An action body is mandatory, and it is one of its two alternatives. This file writes
// `action def R` with neither `;` nor `{`, then a whole `action def S;`.
//
// Recovery (NOT a clause, and NOT an ADR): `action_body`
// (crates/sv2-syntax/src/parser/action.rs) opens the ActionBody node first, finds
// neither `;` nor `{`, reports with `error_expected` at the next token, takes nothing,
// and closes the node. So the first body is present and zero width, and the second
// definition begins at the `action` the first body found:
//
//   ActionDefinition "action def R"
//     DefinitionDeclaration "R"
//     ActionBody ""                   <- body(): present, zero width, no tokens, no items
//   ActionDefinition "action def S;"
//     DefinitionDeclaration "S"
//     ActionBody ";"                  <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two action definitions.
//  2. The first has no terminator: its body reports no `;`, `{` or `}` and no items,
//     rather than taking the next definition's `;` or the definition itself as an item.
//     Something reported it: one diagnostic, at the second `action`.
//  3. The neighbours still answer. The first definition is still named `R`, and the
//     second is whole, `S` with a `;` body.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	action def R
	action def S;
}
