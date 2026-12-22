// Clause: KerML 8.2.5.5.2 --
//
//   BindingConnector = FeaturePrefix 'binding' BindingConnectorDeclaration TypeBody
//   BindingConnectorDeclaration =
//       FeatureDeclaration
//         ( 'of' ConnectorEndMember '=' ConnectorEndMember )?
//     | ( isSufficient ?= 'all' )?
//         ( 'of'? ConnectorEndMember '=' ConnectorEndMember )?
//
// Once `=` is written, the end after it is not optional. This file writes
// `binding of a =;`, leaving the second end out, then a whole `binding of a = b;`.
//
// Recovery (NOT a clause, and NOT an ADR): `kerml_binding_connector`
// (crates/sv2-syntax/src/parser/kernel.rs) calls `binding_connector_declaration`, which
// sees `of`, takes it, the first end and the `=`, and calls `connector_end_member`
// (crates/sv2-syntax/src/parser/succession.rs). Its `end_reference` expects a name at
// the `;`, reporting there and consuming nothing. So the second end is built, zero
// width, inside the declaration, and the `;` is still the binding connector's body:
//
//   OwnedFeatureMember
//     BindingConnector "binding of a =;"
//       FeaturePrefix ""
//       KwBinding "binding"
//       BindingConnectorDeclaration "of a ="   <- declaration()
//         KwOf, ConnectorEndMember "a", Eq
//         ConnectorEndMember ""                <- the second end: present, zero width
//       TypeBody ";"                           <- body(): the `;`
//   OwnedFeatureMember
//     BindingConnector "binding of a = b;"     <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two binding connectors.
//  2. The first one's declaration stops at `=`, and its second end spans no text: the
//     view reports the slot the text wrote and invents no reference. Something reported
//     it: one diagnostic, at the `;`.
//  3. The neighbours still answer. The first one's body is still its `;`, and the
//     second binding connector is whole.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
class P {
	binding of a =;
	binding of a = b;
}
