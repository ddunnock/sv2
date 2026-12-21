// Clause: SysML 8.2.2.5.1 --
//
//   FilterPackage : Package = ownedRelationship += FilterPackageImport
//                             ( ownedRelationship += FilterPackageMember )+
//   FilterPackageMember : ElementFilterMembership = '[' ownedRelatedElement += OwnedExpression ']'
//
// A filter package is the import it filters, then one or more bracketed conditions. This
// file leaves the first condition's `]` out: `public import A::**[@S;`, then a whole
// `public import B::**[@T];`. No corpus file leaves a filter condition unclosed, so the
// corpus never shows where the filter package ends without one. The same text is in
// condition-unclosed.kerml, since the two languages build different trees
// (ADR-0015).
//
// Recovery (NOT a clause, and NOT an ADR): `filter_package_member`
// (crates/sv2-syntax/src/parser/import.rs) reads the `[` and the condition, then
// `expect`s the `]`, which reports at the `;` and consumes nothing. `filter_package`
// reads members only while a `[` follows, so the filter package ends there with one
// member, and the `;` is still the import's body:
//
//   NamespaceImport
//     FilterPackage "A::**[@S"
//       FilterPackageImport "A::**"     <- filter_package_import(); declaration() is None
//       FilterPackageMember "[@S"       <- members(): one, holding no `]`
//
// What that pins:
//
//  1. The parse still yields a tree, holding two filter packages.
//  2. The first holds one member, and that member has no `]`: the view reports the member
//     the text wrote and does not invent a second or a close. Something reported it: one
//     diagnostic, at the `;` where the `]` was expected.
//  3. The neighbours still answer. The first Import's body is its `;`, and the second
//     filter package is whole: `B::**` and `[@T]`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
package P {
	public import A::**[@S;
	public import B::**[@T];
}
