# Try sharing regex AST node allocation

**2027-01-02 · Trial in progress**

The step 140 x86-64 regex link still contains 4,664 B of `Parser::atom`,
1,759 B of `Expander::copy`, and separate literal, repetition and join
bodies. All of them can add the same initialized AST node. Outline
`Ast::add` on x86-64 to share the checked ID, initialization and append.
Keep the Arm inlining policy and the typed buffer growth proof unchanged.
This is not a change to match-time tag writes or buffer growth.

Measure the linked compile/execute root rather than assuming the caller
sizes are all duplicated allocation. Preserve allocation and error order.
Pair short and mixed compile/free as well as match controls; no new trust
or public ABI change is intended.
