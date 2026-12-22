// Clause: SysML 8.2.2.19 --
//
//   CalculationDefinition =
//       OccurrenceDefinitionPrefix 'calc' 'def'
//       DefinitionDeclaration CalculationBody
//   CalculationBody : Type = ';' | '{' CalculationBodyPart '}'
//
// A calculation body is mandatory, and it is one of its two alternatives. This file
// writes `calc def R` with neither `;` nor `{`, then a whole `calc def S;`.
//
// Recovery (NOT a clause, and NOT an ADR): `calculation_body`
// (crates/sv2-syntax/src/parser/calculation.rs), finding neither `;` nor `{`, opens the
// CalculationBody node, reports with `error_expected` at the next token, takes nothing,
// and closes the node. So the first body is present and zero width, and the second
// definition begins at the `calc` the first body found:
//
//   CalculationDefinition "calc def R"
//     DefinitionDeclaration "R"
//     CalculationBody ""              <- body(): present, zero width, no tokens, no part
//   CalculationDefinition "calc def S;"
//     DefinitionDeclaration "S"
//     CalculationBody ";"             <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two calculation definitions.
//  2. The first has no terminator: its body reports no `;`, `{`, `}` or body part,
//     rather than taking the next definition's `;` or the definition itself as a part.
//     Something reported it: one diagnostic, at the second `calc`.
//  3. The neighbours still answer. The first definition is still named `R`, and the
//     second is whole, `S` with a `;` body.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	calc def R
	calc def S;
}
