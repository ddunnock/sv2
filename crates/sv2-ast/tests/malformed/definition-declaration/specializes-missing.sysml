// Clause: SysML 8.2.2.6.1 and 8.2.2.6.5 --
//
//   DefinitionDeclaration : Definition = Identification SubclassificationPart?
//   SubclassificationPart : Classifier =
//       SPECIALIZES ownedRelationship += OwnedSubclassification
//       ( ',' ownedRelationship += OwnedSubclassification )*
//   SPECIALIZES = ':>' | 'specializes'                         (KerML 8.2.2.7)
//
// A supertype is named only after SPECIALIZES. This file writes `part def A Vehicle;`,
// the supertype with no `:>`, then a whole `part def B :> C;`.
//
// Recovery (NOT a clause, and NOT an ADR): `definition_declaration`
// (crates/sv2-syntax/src/parser/definition.rs) builds a SubclassificationPart only at
// `:>` or `specializes`, so after `A` it builds none. `definition_body`, in the same file,
// finds neither `;` nor `{` at `Vehicle`, reports there, and leaves a zero-width body. The
// package body then reads `Vehicle;` as the next member:
//
//   PackageMember
//     PartDefinition "part def A"
//       Definition
//         DefinitionDeclaration "A"
//           Identification "A"         <- identification(): still `A`
//                                      <- subclassification_part(): None
//         DefinitionBody ""            <- zero width
//   PackageMember "Vehicle;"           <- a member of its own, not A's supertype
//   PackageMember
//     PartDefinition "part def B :> C;" <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two definition declarations.
//  2. The first declares no specialization: the view reports no subclassification part
//     rather than taking `Vehicle` as one. Something reported it: one diagnostic, at
//     `Vehicle`.
//  3. The neighbours still answer. The first declaration's identification is still `A`,
//     and the second declaration is whole, `B` specializing `C`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	part def A Vehicle;
	part def B :> C;
}
