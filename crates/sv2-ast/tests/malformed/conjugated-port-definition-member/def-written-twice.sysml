// Clause: SysML 8.2.2.12 --
//
//   PortDefinition = DefinitionPrefix 'port' 'def' Definition
//                    ownedRelationship += ConjugatedPortDefinitionMember
//   ConjugatedPortDefinitionMember : OwningMembership =
//       ownedRelatedElement += ConjugatedPortDefinition
//
// The member is written nowhere: it has no text, so it has nothing that can be missing.
// What this file breaks is the port definition that owns it, by writing `def` twice:
// `port def def A;`, then `port def B;`. No corpus file writes `def` twice (`grep -rlE
// '\bdef\s+def\b' vendor/corpus` finds none), so the corpus never shows whether a port
// definition that names nothing still owns a conjugate, nor whether the name the
// recovery leaves behind gets one.
//
// Recovery (NOT a clause, and NOT an ADR): `at_port_definition`
// (crates/sv2-syntax/src/parser/connection.rs) sees `port def` and `port_definition`
// takes both keywords. The second `def` is no identification, so the Definition's
// declaration is empty, and `definition_body` (crates/sv2-syntax/src/parser/definition.rs)
// finds neither `;` nor `{` and reports the `def`. `port_definition` then builds the
// conjugate member regardless, after the empty Definition. The package body hands `def
// A;` to `recover_statement` (crates/sv2-syntax/src/parser/recovery.rs), which wraps it
// in an Error beside the member, with a diagnostic at the same offset that `emit` drops:
//
//   PackageBody
//     PackageMember
//       PortDefinition "port def "
//         DefinitionPrefix ""
//         KwPort "port"
//         KwDef "def"
//         Definition ""                        <- declares nothing
//         ConjugatedPortDefinitionMember ""    <- still built, last
//           ConjugatedPortDefinition ""
//     Error "def A;"                           <- A: a name, and no port definition
//     PackageMember
//       PortDefinition "port def B;"
//         ...
//         ConjugatedPortDefinitionMember ""    <- B's
//
// What that pins:
//
//  1. The parse still yields a tree, holding two conjugate members.
//  2. The port definition that names nothing still owns its member, last, with its
//     conjugate inside: the member is not absent, because nothing that builds it was.
//     What is absent is the name, and something reported it: one diagnostic, on the
//     second `def`.
//  3. The neighbours still answer. The Error holding A has no member, so no conjugate is
//     invented for a name that declares no port definition, and B's port definition
//     answers B's member.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite 8.2.2.12 for the recovery outcome, and do not cite ADR-0022, which is about
// deviation diagnostics and says nothing about recovery.
package P {
	port def def A;
	port def B;
}
