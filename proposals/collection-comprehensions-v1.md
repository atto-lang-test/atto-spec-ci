# Collection comprehensions v1

Status: PROPOSAL; all compiler execution NOT_EXECUTED. Tracks #860 and atto-platform-conformance#51. This does not amend normative grammar until reviewed.

## Reconciliation
Reuse inline-collection-literals-v1, unit-tuple-record-v3, collection-storage-contract-v1, current ownership and lifetime contracts, and chapter 23 pull/push collections. Preserve existing List identity; persistent versus growable List remains unresolved in the storage contract. Do not infer a new representation. Map entries use =>, not identifier-colon Record fields. Set and lazy-generator syntax remain separate follow-ups.

## Syntax decision

The projection-first form is withdrawn. A bare list element followed by
`for` is a syntax error, including across newlines. Do not treat this form
as an alias, a formatter target or a positive AOT fixture. Existing list
literals, indexing, conditional expressions and iterator statements retain
their meanings. The replacement below is a draft.

## Qualified comprehension

Use `std.comp` as a short alias of `std.comprehension`. Both names denote the
same proposed intrinsic. Neither introduces a global keyword or an ordinary
runtime callback. Both spellings accept these forms.

```atto
val List<int> squares = std.comp(for x in numbers, when x > 3, -> x * x);

val List<int> other = std.comprehension!
    for x in numbers,
    when x > 3,
    -> x * x;
```

```ebnf
head = "std", ".", ("comp" | "comprehension") ;
expression_form = head, "(", body, ")" ;
local_initializer_form = head, "!", body, ";" ;
body = generator, ",", { (generator | guard), "," }, "->", expression ;
generator = "for", identifier, "in", expression ;
guard = "when", expression ;
```

The bang must touch the member name. In this initial profile the bang
form occupies a complete local initializer after `=`. Its semicolon belongs
to the declaration. Use parentheses for nesting. The first token after
the opening delimiter must be `for` to enter this grammar. Ordinary
`std.comp(1, -> 2)` keeps its zero-argument lambda. Within the body only
a clause boundary consumes the projection arrow. Nested calls and list
literals own their internal commas. Require exactly one final projection,
no trailing comma and no fat arrow. A guard applies to the bindings in
scope at its position. Normalize aliases before type checking. Require
resolution to the actual standard intrinsic before lowering. Shadowed
names must never gain intrinsic privileges.

Before adopting a spelling, show how the parser selects it using tokens
alone, without type information, whitespace heuristics or speculative
execution. Check nested expressions, ordinary list and array literals,
indexing, conditional expressions, loop scopes, function types, lambdas,
map entries and generator boundaries. Test strict and compatibility modes
and require parse–format–parse equivalence for every admitted form.

Compile through the normal checked AOT pipeline. A rejected program must
produce no executable. For positive cases run the emitted guest without
source access or interpreter fallback and compare with an explicit loop,
including side effects and cleanup. Parser acceptance alone proves neither
guest execution nor grammar uniqueness.

## Typed semantics
Evaluate each source exactly once per activation of its enclosing clauses, obtain its iterator once, then advance in source order. Each generator binds a fresh lexical variable; its own source is evaluated in the preceding scope. Each guard requires bool and runs only when preceding clauses succeed. Projection runs once per accepted tuple. No implicit parallelism, sorting, deduplication, cloning, or truthiness. Infer element type statically, even when zero elements are produced; contextual type must be compatible. Reject unresolved types. Preserve existing collection identity and expected-type rules.

## Storage and effects
Use the existing destination construction protocol. Array<T,N> requires exactly N outputs; FixedVector<T,N> at most N. A filtered source cannot assume exact cardinality. Checked arithmetic for extent, capacity, bytes and logical length even for zero-sized elements. Do not pre-traverse an effectful iterator to count elements. Reserve only when permitted by allocation effects and observable failure semantics. No implicit heap fallback. Eager unbounded sources require a finite bound or explicit limiting operation under the proposed v1 profile; the compiler must not claim termination solely from a finite output cap. Lazy sources remain subject to chapter 23 demand rules.

Use existing take!/borrow!/copy! rules, not implicit copies. Reject escaping loans, invalidated iterators and use after move. On failure or cancellation destroy initialized destination elements, current owned temporaries and owned iterator state exactly once according to existing cleanup ordering. Never drop uninitialized slots or consume unvisited elements by invoking their projection. Preserve error kind and scheduler cooperation. No suspension while incompatible loans are live. Initial profile is synchronous; async and GPU execution require separate contracts.

## Lowering
Typed ComprehensionExpr retains source spans, clause scopes, destination type, effects and ownership. Lower into ordinary typed loop/control-flow IR with explicit cleanup edges before backend code generation. Full AOT, no runtime source evaluation. Fusion/vectorization must preserve observable order, errors, ownership, allocation effects and cancellation/cooperation obligations.

## Acceptance
Shared fixtures must cover empty sources, nested dependent sources, interleaved guards, once-only source evaluation, side-effect ordering, shadowing, non-bool guards, non-iterables, incompatible output types, malformed/mixed literals, move/borrow failures, exact and exceeded capacity, zero-sized elements, overflow, partial cleanup, and scheduler cooperation. Compare real compiled guests to explicit-loop oracles. Negative fixtures require relevant diagnostics and no executable artifact where compilation must fail. Record exact source/compiler tree and actual guest results per backend. Host models never count as guest proof.

Mini: only existing supported allocation-free profiles; no mandatory new runtime machinery. All backend claims remain NOT_EXECUTED until independently verified.
