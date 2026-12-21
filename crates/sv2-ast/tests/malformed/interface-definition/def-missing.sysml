// Clause: SysML 8.2.2.14.1, 8.2.2.14.2 --
//
//   InterfaceDefinition = OccurrenceDefinitionPrefix 'interface' 'def'
//                         DefinitionDeclaration InterfaceBody
//   InterfaceUsage      = OccurrenceUsagePrefix 'interface'
//                         InterfaceUsageDeclaration InterfaceBody
//
// Both open with `interface`; only the definition writes `def` after it. This file writes
// the `def` after the name, where neither production has it: `interface A def B;`, then
// `interface def C;`. No corpus file writes a `def` after an interface's name (`grep -rlE
// '\binterface\s+[A-Za-z_][A-Za-z0-9_]*\s+def\b' vendor/corpus` finds none), so the
// corpus never shows what an `interface` with no `def` after it becomes.
//
// Recovery (NOT a clause, and NOT an ADR): `at_interface_definition`
// (crates/sv2-syntax/src/parser/connection.rs) decides on `interface` FOLLOWED BY `def`
// and on nothing less, so no InterfaceDefinition is begun. `interface A` is read as an
// InterfaceUsage, whose body is missing and reported on the `def`; `recover_statement`
// (crates/sv2-syntax/src/parser/recovery.rs) wraps `def B;` in an Error beside it, and
// `emit` keeps only the first of the two diagnostics that start there:
//
//   PackageBody
//     PackageMember
//       InterfaceUsage "interface A "          <- not an InterfaceDefinition: cast() refuses it
//     Error "def B;"
//     PackageMember
//       InterfaceDefinition "interface def C;" <- C is whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding one InterfaceDefinition, C's.
//  2. A is no InterfaceDefinition, half-built or otherwise: the absence is a missing
//     node, not a definition missing its `def`. Something reported it: one diagnostic, on
//     the `def`.
//  3. The neighbours still answer. The first member's element is an InterfaceUsage, and
//     C's definition is whole, with its own keywords, a declaration of C, and its `;`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.2.14.1 for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	interface A def B;
	interface def C;
}
