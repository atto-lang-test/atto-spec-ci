# RIR1 translation validation

PARTIAL host experiment under atto-spec#1042. Use an independent checkout of each
backend. From this directory, with Node 24, G++17 and GCC C11 plus UBSan, run

    node --jitless qualify.mjs /path/to/atto-source.js /path/to/atto-source.llvm

Tested inputs are atto-source.js 00911c9f8f443d0dbdfb4e0432276d3e091f6018 and
atto-source.llvm 8b93fc4c57a26c2e169b8feeecc4f6a24b4bdc45. Use trusted build
tools and checkouts. The test runs the build tools themselves. No cross-repo
credentials are required. Run the checker alone with

    cc -std=c11 -O2 -Wall -Wextra -Werror check.c -o check
    ./check step.rir step.inv step.c step.mjs

Only status zero accepts. Supply the intended RIR independently, then the exact
certificate and both complete source artifacts. Use immutable regular files and
compile only the checked bytes. Do not replace the expected RIR with an emitter
output. The checker consumes at most 256 fixed-width instructions, with no solver,
recursive proof terms, guest code execution or dependence on either emitter.

Each row is a permutation on four u64 slots. An unchanged second operand lets
subtraction cancel addition modulo 2^64 and conversely. XOR cancels itself, as
does exchange. The checker pops the source stack to validate the unique
canonical inverse derivation and both renderings. Induction on the stack then
gives both round trips. This reasoning assumes exclusive disjoint ordinary
storage, initialized uint64_t[4] on the tested C target or a private four-entry
BigUint64Array with trusted JS intrinsics. Inputs have to satisfy this ABI.
This is a syntactic proof rule for a restricted IR. Trust includes the checker,
its build and host semantics. The final binary, full Atto frontend, CPU and JS
engine remain outside the proof boundary. The existing RUP experiment is separate.

Local run covered four programs (2, 4, 48 and 256 steps), 1,024 deterministic
vectors each, both composition orders and 621 invalid bundles. The 48-row
program covers every legal opcode/ordered operand pair. Each module also ran
10,000 forward then 10,000 inverse calls on one state. The wrong-program test
substitutes a coherent alternative certificate and both alternative renderings.
The independent RIR must reject even though that pair would round-trip.
Printed SHA-256 values identify RIR, certificate, C and ESM in that order.

Run the typed XOR integration test separately from this directory with

    sh guest.sh /path/to/atto-source.js /path/to/atto-source.llvm

The JS checkout adds typed extraction and a worker execution test to the original
differential emitter revision acaa383c97e1ec9642c278fd04d9688664445411.
The checked region begins after initialization and ends before return.
The hand-derived RIR for tests/rir1.atto is compared before validation. The
signed worker return of -9223372036854775807 is the bit pattern
9223372036854775809 at slot 3. The native driver tests all four slots after
each call. This is one frontend example with signed XOR, not general proof
of source lowering or independent parsing by the LLVM frontend.
