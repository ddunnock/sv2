// Clause: SysML 8.2.2.13.2 --
//
//   BindingConnectorAsUsage =
//       UsagePrefix ( 'binding' UsageDeclaration )?
//       'bind' ownedRelationship += ConnectorEndMember
//       '=' ownedRelationship += ConnectorEndMember
//       UsageBody
//
// The `=` and both ends are mandatory. This file writes `bind a ;`, with neither the
// `=` nor a second end, then a whole `bind c = d;`.
//
// Recovery (NOT a clause, and NOT an ADR): `at_binding_connector_as_usage`
// (crates/sv2-syntax/src/parser/connection.rs) begins the usage on the `bind` keyword
// alone. `binding_connector_as_usage`, in the same file, reads the first end, then
// `expect` reports the missing `=` at `;` and takes no token; it goes on to call
// `connector_end_member` for the second end, which opens the ConnectorEndMember and its
// ConnectorEnd node first, and the reference's `qualified_name`
// (crates/sv2-syntax/src/parser/import.rs) takes no token at `;` without a second
// report. So the `=` is absent, the second end is present and zero width, and
// `usage_body` takes the `;`:
//
//   BindingConnectorAsUsage "bind a ;"
//     UsagePrefix ""
//     'bind'                          <- bind_keyword()
//     ConnectorEndMember "a"          <- source_end(): whole
//                                     <- eq_token(): None
//     ConnectorEndMember ""           <- target_end(): present, zero width
//     UsageBody ";"                   <- body(): still the `;`
//   BindingConnectorAsUsage "bind c = d;"  <- whole
//
// What that pins:
//
//  1. The parse still yields a tree, holding two bindings.
//  2. The first has no `=`: the view reports none rather than taking the next binding's,
//     and an empty second end rather than taking the `;` or the next binding's end.
//     Something reported it: one diagnostic, at the `;`.
//  3. The neighbours still answer. The first binding's first end is still `a` and its
//     body still the `;`, and the second binding is whole, `c` = `d`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
part def P {
	bind a ;
	bind c = d;
}
