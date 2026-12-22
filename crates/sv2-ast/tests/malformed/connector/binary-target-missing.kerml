// Clause: KerML 8.2.5.5.1 --
//
//   Connector = FeaturePrefix 'connector'
//               ( FeatureDeclaration? ValuePart? | ConnectorDeclaration ) TypeBody
//   BinaryConnectorDeclaration =
//       ( FeatureDeclaration? 'from' | isSufficient ?= 'all' 'from'? )?
//       ownedRelationship += ConnectorEndMember 'to'
//       ownedRelationship += ConnectorEndMember
//
// A binary connector relates two ends, and the one after `to` is not optional. This file
// writes `connector c from a to;`, leaving the target out, then a whole
// `connector d from a to b;`.
//
// Recovery (NOT a clause, and NOT an ADR): `kerml_connector`
// (crates/sv2-syntax/src/parser/kernel.rs) sees the `from` and calls
// `binary_connector_declaration`, which takes the `to` and calls `connector_end_member`
// (crates/sv2-syntax/src/parser/succession.rs). Its `end_reference` opens the end's
// reference and expects a name at the `;`, reporting there and consuming nothing. So the
// target end is built, zero width, inside the declaration, and the `;` is still the
// connector's body:
//
//   OwnedFeatureMember
//     Connector "connector c from a to;"
//       FeaturePrefix ""
//       KwConnector "connector"
//       BinaryConnectorDeclaration "c from a to"   <- declaration(): the binary form
//         FeatureDeclaration "c"
//         KwFrom, ConnectorEndMember "a", KwTo
//         ConnectorEndMember ""                   <- the target: present, zero width
//       TypeBody ";"                              <- body(): the `;`
//   OwnedFeatureMember
//     Connector "connector d from a to b;"        <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two connectors.
//  2. The first connector's declaration is still the binary form, and its target end
//     spans no text: the view reports the slot the text wrote and invents no reference.
//     Something reported it: one diagnostic, at the `;`.
//  3. The neighbours still answer. The first connector's body is still its `;`, and the
//     second connector is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
class P {
	connector c from a to;
	connector d from a to b;
}
