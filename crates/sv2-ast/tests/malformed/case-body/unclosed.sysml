// Clause: SysML 8.2.2.22 and 8.2.2.23 --
//
//   AnalysisCaseDefinition =
//       OccurrenceDefinitionPrefix 'analysis' 'def'
//       DefinitionDeclaration CaseBody
//   CaseBody : Type =
//       ';'
//     | '{' CaseBodyItem* ( ownedRelationship += ResultExpressionMember )? '}'
//
// A braced case body closes with `}`. This file writes an analysis definition at the
// root whose body holds a subject and a result expression and is never closed, so there
// is no later `}` for it to take.
//
// Recovery (NOT a clause, and NOT an ADR): `case_body`
// (crates/sv2-syntax/src/parser/case.rs) takes the `{`, reads the subject in its item
// run, reads the result expression when the run ends short of a `}`, and then `expect`s
// the `}`, which reports at the end of the file and takes nothing:
//
//   AnalysisCaseDefinition
//     DefinitionDeclaration "R"
//     CaseBody
//       '{'                           <- l_brace_token()
//       SubjectMember                 <- items(): the one item
//       ResultExpressionMember "v.m"  <- result_expression_member()
//                                     <- r_brace_token(): None
//
// What that pins:
//
//  1. The parse still yields a tree, holding the definition and its body.
//  2. The body is unclosed: the view reports no `}` rather than inventing one.
//     Something reported it: one diagnostic, at the end of the file.
//  3. The neighbours still answer. The body's `{`, its subject and its result expression
//     are all still read, the result expression not counted among the items, and the
//     definition is still named `R`.
//
// ADR-0004 supports only the shape: every byte reaches the tree, so this round-trips.
// Do not cite the clause for the recovery outcome, and do not cite ADR-0022, which is
// about deviation diagnostics and says nothing about recovery.
analysis def R {
	subject v : V;
	v.m
