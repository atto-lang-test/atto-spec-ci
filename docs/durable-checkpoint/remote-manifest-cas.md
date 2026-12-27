# Remote manifest publication obligations

Status: proposed, not mechanically verified. Companion to atto-common-source #524.

- CAS compares an opaque provider version; absence is a distinct precondition.
- Every publication includes a unique operation identity, actor identity, epoch and generation.
- A successful CAS is a linearization point only for the manifest, not for external effects or ownership.
- After an ambiguous response, matching exact bytes including operation identity establishes publication at some prior instant; it does not establish current ownership.
- A different head cannot prove the ambiguous operation never committed: it may have been superseded.
- Never retry against a newly observed version without revalidating ownership and generation.
- Chunk durability precedes publication; reclamation must preserve all reachable and in-flight objects.
- Model two concurrent writers, lost responses, superseding writes, stale epochs, crashes and delayed reads. Require explicit provider consistency assumptions.
- Prove single-writer authority separately, including fencing at external sinks.
