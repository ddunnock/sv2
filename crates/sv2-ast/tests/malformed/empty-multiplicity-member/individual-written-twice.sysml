// Clause: SysML 8.2.2.9.1 --
//
//   OccurrenceDefinitionPrefix : OccurrenceDefinition =
//       BasicDefinitionPrefix?
//       ( isIndividual ?= 'individual'
//         ownedRelationship += EmptyMultiplicityMember )?
//       DefinitionExtensionKeyword*
//
// `individual`, and the one membership it brings, at most once. This file writes
// `individual individual part def A;`, then a whole `individual part def B;`.
//
// Recovery (NOT a clause, and NOT an ADR): no member begins at the first `individual`.
// The definition lookahead skips at most one `individual`
// (`skip_occurrence_definition_prefix`, crates/sv2-syntax/src/parser/definition.rs), so
// from the first it sees the second, not `part def`. `body_element`
// (crates/sv2-syntax/src/parser/namespace.rs) therefore falls to `recover_statement`
// (crates/sv2-syntax/src/parser/recovery.rs), which takes the first `individual` into an
// Error node, reports it once, and stops at the second because a member begins there
// (`at_member_keyword`). `empty_multiplicity_member` is called only where a prefix takes
// its `individual`, so the stray one brings no membership:
//
//   PackageBody
//     Error "individual"                       <- no EmptyMultiplicityMember
//     PackageMember
//       PartDefinition
//         OccurrenceDefinitionPrefix "individual"
//           KwIndividual
//           EmptyMultiplicityMember ""          <- empty_multiplicity(): its one
//             EmptyMultiplicity ""                 EmptyMultiplicity
//         ... Definition "A;"
//     PackageMember
//       PartDefinition "individual part def B;" <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two memberships, not three.
//  2. The stray `individual` brings none: the Error owns no membership, and no
//     definition carries two. Something reported it: one diagnostic, at the first
//     `individual`.
//  3. The neighbours still answer. Each prefix still says it is individual and still
//     answers its own membership, and the definitions still declare `A` and `B`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	individual individual part def A;
	individual part def B;
}
