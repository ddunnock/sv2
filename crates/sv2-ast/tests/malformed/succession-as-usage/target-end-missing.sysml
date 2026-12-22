// Clause: SysML 8.2.2.13.3 and 8.2.2.13.1 --
//
//   SuccessionAsUsage =
//       UsagePrefix ( 'succession' UsageDeclaration )?
//       'first' ownedRelationship += ConnectorEndMember
//       'then' ownedRelationship += ConnectorEndMember
//       UsageBody
//   ConnectorEnd : ReferenceUsage =
//       ( ownedRelationship += OwnedCrossMultiplicityMember )?
//       ( declaredName = NAME REFERENCES )?
//       ownedRelationship += OwnedReferenceSubsetting
//
// Both ends are mandatory, and an end always names what it references. This file writes
// `first a then ;`, with no target, then a whole `first c then d;`.
//
// Recovery (NOT a clause, and NOT an ADR): `at_succession_as_usage`
// (crates/sv2-syntax/src/parser/succession.rs) begins the usage at `first a then`,
// deciding on the `then`. `succession_as_usage`, in the same file, then calls
// `connector_end_member` for the target, which opens the ConnectorEndMember and its
// ConnectorEnd node first; the reference's `qualified_name`
// (crates/sv2-syntax/src/parser/import.rs) reports a missing name at `;` with
// `expect_name` and takes no token. So the target end is present and zero width, and
// `usage_body` takes the `;`:
//
//   SuccessionAsUsage "first a then ;"
//     UsagePrefix ""
//     'first'                         <- first_keyword()
//     ConnectorEndMember "a"          <- source_end(): whole
//     'then'                          <- then_keyword()
//     ConnectorEndMember ""           <- target_end(): present, zero width
//     UsageBody ";"                   <- body(): still the `;`
//   SuccessionAsUsage "first c then d;"  <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two successions.
//  2. The first has no target: the view reports an empty target end rather than taking
//     the `;` or the next succession's end as one. Something reported it: one
//     diagnostic, at the `;`.
//  3. The neighbours still answer. The first succession's source is still `a` and its
//     body still the `;`, and the second succession is whole, `c` then `d`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
part def P {
	first a then ;
	first c then d;
}
