// Clause: SysML 8.2.2.6.1 --
//
//   BasicDefinitionPrefix =
//       isAbstract ?= 'abstract' | isVariation ?= 'variation'
//
// One keyword or the other, never both. This file writes `variation abstract part def
// B;`, then a whole `abstract part def C;`.
//
// Recovery (NOT a clause, and NOT an ADR): no member begins at `variation`. The
// definition lookahead skips at most one basic-prefix word (`skip_basic_definition_prefix`,
// crates/sv2-syntax/src/parser/definition.rs), so from `variation` it sees `abstract`, not
// `part def`. `body_element` (crates/sv2-syntax/src/parser/namespace.rs) therefore falls to
// `recover_statement` (crates/sv2-syntax/src/parser/recovery.rs), which takes `variation`
// into an Error node, reports it once, and stops at `abstract` because that is a keyword
// that begins a member. The member is then read from `abstract`:
//
//   PackageBody
//     Error "variation"                      <- outside the member
//     PackageMember
//       PartDefinition
//         OccurrenceDefinitionPrefix
//           BasicDefinitionPrefix "abstract"  <- abstract_keyword(): `abstract`
//                                             <- variation_keyword(): None
//         ... Definition "B;"
//     PackageMember
//       PartDefinition "abstract part def C;" <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two basic definition prefixes.
//  2. The first prefix does not claim the `variation` it was not given: the view reports
//     no `variation`. Something reported it: one diagnostic, at `variation`.
//  3. The neighbours still answer. The first part definition is still named `B` and its
//     prefix still holds this prefix, and the second part definition is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	variation abstract part def B;
	abstract part def C;
}
