# Resilience by Construction v1
DRAFT TARGET / NOT EXECUTED. AI-assisted. Companion: https://github.com/atto-lang/atto-roadmap/pull/11. No grammar adoption. Extend rather than replace distributed-theatre-routing-admission-v1, actor-deployment-api-v1 and event-sourced-actors-v1; semantic reconciliation required before adoption.

| ID | Proposed requirement |
|---|---|
| ARC-001 | Destructive mutations MUST reserve a bounded budget from an independent authority before effects; concurrent reservations cannot exceed the budget, including partitions. |
| ARC-002 | Rollouts MUST use versioned canary gates, bounded propagation and abort on missing health evidence. |
| ARC-003 | Recovery MUST declare dependencies and degraded modes; retry budgets are bounded. |
| ARC-004 | Emergency recovery MUST remain reachable under the declared failure model without the affected process or control plane. |
| ARC-005 | Durable writes MUST reject stale epochs at the storage authority; uncertain outcomes require operation IDs and reconciliation. |
| ARC-006 | Untrusted configuration MUST be validated and capability confined; actor heaps and TenantVMs remain distinct. |
| ARC-007 | Admission MUST bound mailbox and resource usage and expose overload. |
| ARC-008 | Recoverable deletion MUST retain authorized versioned state and dependency metadata until retention expires. Irreversible deletion requires explicit authority. |
| ARC-009 | Monitoring independence MUST be tested against declared shared dependencies. |
| ARC-010 | Runtime upgrades MUST retain a verified independently bootable recovery path. |
| ARC-011 | Hierarchical restart budgets MUST bound amplification. |
| ARC-012 | Single-writer authority MUST be enforced at the durable resource, not just by routing. |
| ARC-013 | Checkpoint integrity MUST be verified before activation. |
| ARC-014 | Migration MUST fence old authority before activating new writers; interruption cannot yield dual writers. |
| ARC-015 | Incremental plans MUST validate affected invariants against versioned inputs and recheck at commit; stale plans abort. |
| ARC-016 | Tenant resource budgets MUST be enforced outside the tenant. |
| ARC-017 | Fenced writers MUST receive typed rejection and cause no durable mutation. |
| ARC-018 | Failed rollback MUST stop propagation and escalate to independent recovery. |
| ARC-019 | Dependency cycles and cascading retries MUST be bounded or rejected. |
| ARC-020 | Recovery MUST remain idempotent under repeated failures. |

Failure categories: Transient, Permanent, Partitioned, Overloaded, Stale, Corrupted, Indeterminate, DependencyUnavailable, InvariantViolation, Fenced. Timeout is not proof of failure. Retrying external effects requires idempotency or reconciliation; snapshots cannot undo external effects. Safety takes precedence over availability when authority is uncertain. Liveness is conditional on restored quorum/dependencies. No tracing guest GC or interpreter; AOT-compatible contracts and deterministic reclamation. Trusted actors may run outside TenantVMs. Qualify model, host and guest evidence separately across applicable single/multithread guest profiles.
