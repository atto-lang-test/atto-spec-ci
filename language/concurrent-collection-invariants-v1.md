# Concurrent collection invariants v1

Status: owner-directed draft design target; grammar illustrative; implementation and guest qualification NOT_EXECUTED. Authored with OpenAI ChatGPT.

## Motivation
PostgreSQL GiST exclusion constraints demonstrate that a predicate over multiple records can be enforced atomically even when no matching record exists yet. A SELECT FOR UPDATE over an empty result is not sufficient. GiST is an index framework, not a lease service; PostgreSQL exclusion enforcement detects conflicting uncommitted entries, waits/rechecks transaction outcomes and can abort deadlocks. No FIFO or TTL ownership guarantee is implied. Atto generalizes the invariant to in-memory state without a database dependency.

## Illustrative syntax (not accepted grammar)
```atto
struct Rental {
    car_id: CarId;
    period: DateRange;
}
invariant no_double_booking over rentals {
    exclude (
        car_id with equality,
        period with overlap
    );
}
```
A constrained collection exposes typed mutation results; insert, update, delete, bulk mutation and restore must all preserve its declared invariants. Half-open date intervals [start,end) allow adjacent bookings; reject empty/reversed intervals in this example.

## Proposed requirements
- INV-001: An invariant is a typed predicate over an explicitly scoped state domain; distinguish value, collection, transition and multi-object invariants. Predicates are deterministic, pure, total and non-suspending; unsupported predicates fail closed.
- INV-002: For exclusion, no distinct committed elements may satisfy every declared conflict relation. Equality, range overlap and spatial intersection are candidate relations. Define null/optional and comparison semantics explicitly; no implicit bypass.
- INV-003: Successful mutation has an atomic publication point relative to conflicting mutations. Check and publish cannot be separated by a race. Readers see only valid published snapshots; staged state is private.
- INV-004: Concurrent insertions into an empty collection must not violate exclusion. Conflicting updates and bulk operations obey the same rule. Rejection leaves prior published state unchanged.
- INV-005: Every mutation path, including aliases, FFI, deserialization, replay, migration and index rebuild, must preserve the contract or reject admission. Index and data publication are atomic; indexes are derived accelerators, not the source of truth.
- INV-006: Preserve Atto ownership: shared readers cannot mutate; shared mutable services use explicit authority and synchronization. Actor-owned collections may serialize transitions; suspension must not expose partial state or permit unchecked reentrancy.
- INV-007: Cancellation, timeout, allocation failure and deadlock abort must release staged resources safely, with compiler-managed reclamation and no tracing guest GC. Typed errors distinguish invariant conflict, cancellation, contention and unsupported scope. No first-writer fairness promise.
- INV-008: TTL expiration alone cannot authorize a second writer. Distributed authority requires fenced epochs or equivalent proven coordination; fail closed when authority is uncertain. Actor heaps and TenantVM isolation remain distinct.
- INV-009: AOT lowering may choose direct checks, interval trees, sharded indexes, locks or optimistic validation, provided observable semantics and proof obligations are preserved. No interpreter requirement. Single-threaded and multithreaded guest modes share semantics.
- INV-010: Durable commits atomically persist state and invariant-relevant metadata before acknowledgement. Recovery/replay validates or reconstructs indexes; cross-shard invariants require an explicit atomic coordination protocol or rejection.
- INV-011: Static proof may eliminate a runtime check only when preservation is established for all admitted mutation paths. Dynamic checks remain where proof is unavailable. Backend qualification must be independent and executable.

## Initial invariant families
Uniqueness, exclusion, capacity, conservation, referential integrity, legal transitions, temporal ordering, spatial nonintersection, acyclic graphs, resource budgets and exclusive distributed authority. General predicates may require full scans or explicit transactional scopes; do not promise universal efficient incremental enforcement.

## Acceptance targets (not executed)
1. Empty collection concurrent overlapping inserts: at most one commits.
2. Adjacent half-open ranges and different cars: both may commit.
3. Same car overlapping updates, insert/update races, duplicate identity and bulk rollback.
4. Cancellation before publication, failure during index staging, deadlock/timeout and retry.
5. Readers never observe invalid state; alias and FFI bypass rejected.
6. Single-threaded guest and multithreaded actor stress; compare against sequential reference model.
7. Durable crash before/after commit, replay and migration; stale owner fenced.
8. AOT optimization preserves conflict outcomes; prove preservation and linearizability where promised.

Related: ownership MIR, effects, durable actors, event sourcing, incremental computation and correctness by construction. See roadmap companion in atto-roadmap/dreaming/concurrent-collection-invariants.md.
