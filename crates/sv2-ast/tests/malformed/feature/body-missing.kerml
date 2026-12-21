// Clause: KerML 8.2.4.3.1 --
//
//   Feature = ( FeaturePrefix ( 'feature' | PrefixMetadataMember ) FeatureDeclaration?
//             | ( EndFeaturePrefix | BasicFeaturePrefix ) FeatureDeclaration
//             ) ValuePart? TypeBody
//   TypeBody = ';' | '{' TypeBodyElement* '}'                     (KerML 8.2.4.1)
//
// Every feature ends in a TypeBody, and a TypeBody is never empty: a `;` or braces. This
// file leaves the first feature's body out: `feature f`, then a whole `feature g;`. No
// corpus file leaves a feature's body out, so the corpus never shows where the feature
// ends without one.
//
// Recovery (NOT a clause, and NOT an ADR): `type_body`
// (crates/sv2-syntax/src/parser/classifier.rs) opens the TypeBody node, finds neither a
// `;` nor a `{`, reports at the next token, `feature`, and consumes nothing. So the first
// feature ends with a ZERO-WIDTH body, and the `feature` begins the next member:
//
//   NamespaceFeatureMember
//     Feature "feature f"
//       FeaturePrefix ""
//       KwFeature "feature"
//       FeatureDeclaration "f"        <- declaration(): `f`
//       TypeBody ""                   <- body(): present, zero width, holding no token
//   NamespaceFeatureMember
//     Feature "feature g;"            <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two features.
//  2. The first has a body slot with nothing in it: body() is Some, but the node spans no
//     text and holds no `;` or `{`. The view reports the slot the parser built and does
//     not invent a terminator. Something reported it: one diagnostic, at the second
//     `feature`.
//  3. The neighbours still answer. The package body holds both members, and the second
//     feature is whole: its keyword, `g`, and its `;`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.4.1 for the recovery outcome, and do not cite ADR-0022, which is about
// deviation diagnostics and says nothing about recovery.
package P {
	feature f
	feature g;
}
