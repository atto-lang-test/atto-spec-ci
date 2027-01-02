# Decision 2027-01-01: an error from `finally` while another is on its way

**Status:** Normative from 2027-01-01. Decided by the language owner. The details below
were written by Claude, and the owner can change them.

## The question

A `finally` block runs because an error is leaving its `try`. Then the block throws or
raises an error itself. Which of the two goes on?

```atto
try {
  throw! new Error("first");
} finally {
  throw! new Error("second");
}
```

## Rule

1. **Inside an actor the second error is a panic.** No `catch`, `trap!` or `recover` takes
   it. As for every [panic inside an actor](../language/defer-recover-unwind-v1.md#panic-cleanup-scope-normative),
   no further `defer` or `finally` runs, the actor fails, and its supervisor is told.
2. **Outside an actor the second error replaces the first.** It goes on as what it is, a
   throw or a raise, and a `catch` around the `try` can take a throw. A raise that is on its
   way is stronger than a throw, by the order in
   [chapter 07](../spec/07-errors-and-failure.md), so a throw does not replace it. The cleanup around it runs
   as usual.

"Inside an actor" has the meaning it has for a panic: a receive, a lifecycle hook, a
constructor, or a task that belongs to the actor. A plain function that an actor calls is
inside the actor.

Details:

- The first error is not lost. It is kept as a suppressed cause of the second one, or of the
  panic, as far as the backend records causes.
- This is only about two errors at once. If nothing was on its way, an error from `finally` is an
  ordinary one, inside and outside actors. This follows the effect rule
  `E(try b catch h finally g)`, which adds the effects of `g`.
- A fault of arithmetic that `catch` would take counts as a throw here.
- A panic or a cancellation that is already on its way stays the outcome. An error from
  `finally` never makes it weaker.
- An error that `finally` catches itself never leaves it, so there is no second error.
- `defer` does not change: an error that leaves a `defer` or `recover` callback is a panic
  everywhere, as in [chapter 07](../spec/07-errors-and-failure.md).

## What backends must do

Every compiler gives the same result. Before this decision Cranelift made every error from a
cleanup a panic, also outside an actor and also when nothing else was on its way.

## Conformance

- Outside an actor, a `catch` around the example takes "second", and never "first".
- In a receive, the same program does not reach the `catch`, and the actor fails.
- The same in a function that the actor calls, and in a task of the actor.
- With nothing on its way, a `catch` takes the error from `finally` in both places.
- An error that `finally` catches itself leaves the first one unchanged.
