// Clause: SysML 8.2.2.12 --
//
//   PortDefinition = DefinitionPrefix 'port' 'def' Definition
//                    ownedRelationship += ConjugatedPortDefinitionMember
//   ConjugatedPortDefinitionMember : OwningMembership =
//       ownedRelatedElement += ConjugatedPortDefinition
//   ConjugatedPortDefinition = ownedRelationship += PortConjugation
//   PortConjugation = { }
//
// Every port definition implicitly declares its conjugate, and the conjugate is written
// nowhere: it has no text, so it has nothing that can be missing. What can go wrong is
// the text AROUND it. This file opens A's body and never closes it, nor the package's:
// `port def A {`, then `port def B;`, then the end of the file. No corpus file leaves a
// body unclosed (the corpus sweep requires every pinned file to parse with no diagnostic), so the corpus never shows
// where the conjugate of an unfinished port definition goes.
//
// Recovery (NOT a clause, and NOT an ADR): `port_definition`
// (crates/sv2-syntax/src/parser/connection.rs) reads A's Definition, whose body loop
// (`body_elements`, crates/sv2-syntax/src/parser/namespace.rs) reads B whole and then
// meets the end of the file. `expect` (crates/sv2-syntax/src/parser/recovery.rs) reports
// the missing `}` at the end, and `port_definition` then builds A's conjugate member,
// which takes no token. The package body's own missing `}` is reported at the same
// offset, and `emit` keeps only the first. So A's body ends where B ends, and A's
// conjugate sits at the very offset B's does:
//
//   PackageBody
//     PackageMember
//       PortDefinition A "port def A {..."     <- the rest of the file
//         Definition
//           DefinitionBody "{ port def B;"
//             DefinitionMember
//               PortDefinition B "port def B;"
//                 Definition
//                 ConjugatedPortDefinitionMember
//                   ConjugatedPortDefinition ""   <- B's, at the end of `B;`
//                     PortConjugation ""
//         ConjugatedPortDefinitionMember
//           ConjugatedPortDefinition ""           <- A's, at the SAME offset
//             PortConjugation ""
//
// What that pins:
//
//  1. The parse still yields a tree, holding two ConjugatedPortDefinitions.
//  2. Neither is absent, and neither guesses: each has its PortConjugation, and each is
//     zero width. What is absent is A's `}`, and something reported it: one diagnostic,
//     at the end of the file.
//  3. The neighbours still answer, and the two conjugates are told apart by their
//     ancestors, never their ranges, which are the same: the nearest PortDefinition above
//     one is A's and above the other is B's, and B's definition declares B.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.2.12 for the recovery outcome, and do not cite ADR-0022, which is about
// deviation diagnostics and says nothing about recovery.
package P {
	port def A {
		port def B;
