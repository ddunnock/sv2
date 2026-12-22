// Clause: KerML 8.2.5.5.3 --
//
//   Succession = FeaturePrefix 'succession' SuccessionDeclaration TypeBody
//   SuccessionDeclaration =
//       FeatureDeclaration
//         ( 'first' ConnectorEndMember 'then' ConnectorEndMember )?
//     | ( isSufficient ?= 'all' )?
//         ( 'first'? ConnectorEndMember 'then' ConnectorEndMember )?
//
// Once `then` is written, the end after it is not optional. This file writes
// `succession first a then;`, leaving the target out, then a whole
// `succession first a then b;`.
//
// Recovery (NOT a clause, and NOT an ADR): `kerml_succession`
// (crates/sv2-syntax/src/parser/kernel.rs) calls `succession_declaration`, which sees
// `first`, takes it, the source end and the `then`, and calls `connector_end_member`
// (crates/sv2-syntax/src/parser/succession.rs). Its `end_reference` expects a name at
// the `;`, reporting there and consuming nothing. So the target end is built, zero
// width, inside the declaration, and the `;` is still the succession's body:
//
//   OwnedFeatureMember
//     Succession "succession first a then;"
//       FeaturePrefix ""
//       KwSuccession "succession"
//       SuccessionDeclaration "first a then"   <- declaration()
//         KwFirst, ConnectorEndMember "a", KwThen
//         ConnectorEndMember ""                <- the target: present, zero width
//       TypeBody ";"                           <- body(): the `;`
//   OwnedFeatureMember
//     Succession "succession first a then b;"  <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two successions.
//  2. The first succession's declaration stops at `then`, and its target end spans no
//     text: the view reports the slot the text wrote and invents no reference.
//     Something reported it: one diagnostic, at the `;`.
//  3. The neighbours still answer. The first succession's body is still its `;`, and the
//     second succession is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
behavior P {
	succession first a then;
	succession first a then b;
}
