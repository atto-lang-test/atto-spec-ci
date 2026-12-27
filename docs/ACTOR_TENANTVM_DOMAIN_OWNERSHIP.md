# Actor- and TenantVM-domain ownership and borrow checking

Status: proposed; AI-assisted draft for maintainer review. This document does not establish implementation parity.

## Model
An actor is a logical ownership domain independent of its scheduler thread. Private actor heaps are not inherently security boundaries. Trusted actors may run outside TenantVMs; untrusted guest actors are confined to their TenantVM incarnation. Distinguish logical owner, physical allocation region, allocator provenance, lifetime, borrow state, access capability, mobility and security domain. Thread migration does not change actor ownership. Same-thread execution does not relax isolation.

Rust Send and Sync address safe thread transfer and shared access, respectively; neither implies cross-heap relocation, serialization or authority to cross a sandbox. Proposed compiler properties (names provisional): Send, Sync, Transferable, Shareable, ActorLocal, HeapIndependent, Relocatable, Serializable, Migratable, Checkpointable, Pinned. Infer structurally over reachable fields, captures and resources; opaque FFI requires verified contracts. These are independent predicates, not synonyms.

## Boundary rules
| Boundary | Required checks |
|---|---|
| Thread to thread | thread safety and lifetime |
| Actor to actor | ownership, reachable graph, allocator compatibility, mailbox lifetime |
| Host to TenantVM | authorized typed import, validation, quota, guest representation |
| TenantVM to host | authorized typed export, validation, resource accounting |
| TenantVM to TenantVM | explicit mediation and independent authorization of both sides |
| Machine to machine | wire schema, capability policy, reconstruction, failure protocol |

No raw host pointer or private heap reference may cross an untrusted boundary. A handle is not authority unless validated for rights, domain, incarnation and lifetime. Revocation, stale handles, bounds, quotas and malicious payloads must be checked. Shared memory across a sandbox is optional, explicitly authorized and bounded, never an implicit consequence of ownership transfer.

## Operations
- Move: consume source ownership, reject incompatible outstanding borrows, transfer the reachable owned graph or reject unsupported edges. Logical move need not physically relocate memory. Preserve allocator provenance; never free through the wrong allocator.
- copy!: shared readable view; no writer while readers exist. Require accessible backing storage and independent retention; a private heap cannot implicitly become shared. Reject or require explicit conversion if sharing is unsupported.
- copy!!: independent deep copy with owned storage; define graph alias preservation and reject unsupported resources or cycles rather than silently duplicating authority.
- Scoped borrow: ordinary asynchronous mailbox messages cannot contain arbitrary borrowed references. A separately specified structured protocol may permit a borrow only if lifetime, cancellation, termination and suspension are proven safe.
- Remote move: encode and reconstruct; local pointers are never wire values. Logical ownership and delivery semantics are distinct; retry must not duplicate exclusive authority.
- Pinned resources cannot be relocated; transfer of an authorized stable handle may be separately allowed without moving its referent.

## Invariants
DOW-001: at most one exclusive mutable accessor, or multiple readable accessors with no writer.
DOW-002: every reference is live and authorized for its domain.
DOW-003: ownership transfer preserves reachability and allocator provenance; source use after move is rejected.
DOW-004: mailbox/in-flight state retains ownership until accepted, returned or reclaimed exactly once; cancellation and receiver death cannot leak or double-free.
DOW-005: sandbox crossing requires explicit authority and validated representation independent of thread safety.
DOW-006: checkpoint, fork, migration and hot replacement cannot retain invalid domain-local references or duplicate exclusive capabilities.
DOW-007: single-thread and multithread execution preserve identical ownership semantics.
DOW-008: full AOT and compiler-managed reclamation, no interpreter or tracing GC dependency.

## Transfer protocol
Source-owned -> prepared -> in-flight/mailbox-owned -> receiver-owned, or rejected/returned/reclaimed. Define linearization point and failure ownership for enqueue, backpressure, cancellation, receiver crash and shutdown. A failed send must specify whether ownership returns or is consumed. For distributed transfer, durable transaction IDs, deduplication and fencing are needed where exclusive authority survives failures; do not promise exactly-once network delivery. Model supervisor restart and incarnation changes. Shared backing must survive source termination until final authorized reader retires.

## Implementation principles
Track domains, ownership, lifetimes, effects, capabilities and mobility in ownership MIR and verify before backend lowering. Use static analysis and AOT-generated codecs/destructors; runtime checks for dynamic identities, quotas and authorization. Small inline values, detachable allocations/regions and immutable shared buffers may enable zero-copy where legal; deep copy or serialization otherwise. Optimization must preserve observable ownership, failure and security semantics. No mandatory runtime metadata when static proof suffices.

## Proposed normative obligations
Use DOW-001 through DOW-008 as candidate requirements subject to reconciliation with existing ownership, copy, actor, FFI and TenantVM specifications. Define typing judgments over owner, region, lifetime and capability environments; transfer consumes the source binding and produces receiver ownership only after the protocol commits. Reject escaping local references, borrowed closure captures, unsafe interior mutability, invalid region edges and unauthorized capability duplication. Distinguish logical domain transfer from physical relocation and thread scheduling. Syntax for move/send and property names remains provisional. Cross-VM transfer is mediated by host policy even when both guests are trusted; no implicit promotion of guest rights. Formalize failure and cancellation before stabilizing syntax.

Related repositories: https://github.com/atto-lang/atto-spec and https://github.com/atto-lang/atto-platform-conformance.
