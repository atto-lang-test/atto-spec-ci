# Reversible counter on two native DATA mailboxes

Run from experiments/rir1 on Linux x86-64 with Node 24, GCC/G++,
libLLVM-19 and the address and undefined behavior sanitizer runtimes.

    sh mailbox-counter.sh /path/to/atto-source.js /path/to/atto-source.llvm /path/to/atto-source.forge

Use local checkouts at the following revisions.

| Repository | Revision |
| --- | --- |
| atto-source.js | d19cf61f41e7f967bf83243a4d68e9673802d7fa |
| atto-source.llvm | 964b7a9e4b46eed300cf7c332b034f738c3e80b1 |
| atto-source.forge | 4653e2fd35f92f96166976f9ada748f45aa7cc8f |

The script extracts the sealed serial actor transition from the JS test
fixture. A hand-written expectation pins the two RIR2 rows. The independent
checker compares the emitted LLVM IR before LLVM 19 compiles the object.
The same object is linked twice, once with TrustedActorAdtMailboxV1 and
once with Forge ActorAdtMailboxV1. The harness supplies trusted identities,
serial dispatch, cancellation and recovery. The LLVM pool uses one extra
staging slot so a failed admission can release its temporary allocation.

Each run admits one million typed messages in batches of 32. A second
mailbox receives the regenerated inputs in reverse order. One immutable
test expectation per step is stored separately (8,000,008 bytes including
the starting state). No history buffer is passed to the transition.
Each dequeue must match the deterministic input for its ordinal before
state publication. A deliberately reordered input aborts the recovery
queue. Other controls cover saturation, wrong recipient, cancellation,
stale generation, graceful drain and a fresh mailbox after restart.
The expected live value is 769974851575993129. The branch must return to
one without changing the live value.

These are native host mailboxes and an LLVM-produced transition. The
experiment does not exercise independent Forge code generation, a full
scheduler, durable replay, distributed publication or arbitrary message
authentication. Sanitizers cover the C++ driver and mailbox translation
units. The separately compiled transition is checked at the IR boundary
and by state comparison, without sanitizer instrumentation.
