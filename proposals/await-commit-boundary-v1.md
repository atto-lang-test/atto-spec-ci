# Does an `await` commit?

**Open question, for the language owner to decide.** Recommendation: yes, for
ordinary and `serial` actors alike.

[Chapter 18](../spec/18-runtime-guarantees.md#commit) says a successful turn
commits its state and its mail together and a failed turn commits neither. It
describes a turn as "the current message's uncommitted work". It does not say
whether an `await` ends a turn.

It matters when a receive fails after an `await`:

```atto
define serial actor Bank as
  state { let int a = 10; let int b = 0; }
  susp receive(ActorMail<int> mail): void using state.read, state.write {
    self.handle_state(critical-write |s| -> { s.a = s.a - 10; });
    await process.sleep_async(5);
    panic! new Error("between the two halves");
  }
end
```

The Cranelift and .NET backends keep the first half, so 10 is lost. The failed
message is not redelivered, so nothing puts it back. `serial` does not help: it
keeps other receives out, but the failure is the receive's own.

## Options

| | A. Every `await` commits | B. Commit only when the receive ends | C. B for `serial` actors, A for the rest |
|---|---|---|---|
| Failure after an `await` | Work before the `await` stays | All of it is undone | Depends on the actor |
| Ordinary actors | Overlapping receives share one committed state | Each receive needs its own copy, and a rule for two that change the same field | As A |
| Mail sent before the `await` | Delivered at the `await` | Held until the receive ends | Depends on the actor |
| Send a request, then await the reply | Works | Never finishes: the request is not delivered until the receive ends | Never finishes in a `serial` actor |
| Long receives | Progress is kept, and reserved mailbox room is released at each `await` | A slow `await` holds room in every target mailbox, so other senders see `FULL` | As B in a `serial` actor |
| Compiler and runtime work | None | A redesign of ordinary actors | Small for receives alone |

C costs more than it first appears. A serial actor's independent methods and
child Tasks may run while its receive is suspended
([chapter 27](../spec/27-atomics-and-receive-only-serialization.md)). Under C
they would either see uncommitted state, or change the committed copy and be
overwritten when the receive ends. C also makes `serial` mean two things: one
receive at a time, and a different failure rule. Adding the word to a working
request/reply actor would hang it.

## Other systems

| | While a handler waits | After a failure |
|---|---|---|
| Akka | A handler does not suspend. An async result comes back [as a message](https://doc.akka.io/libraries/akka-core/current/typed/interaction-patterns.html), and other messages may be handled first | A restarted actor's [state is created from scratch](https://doc.akka.io/docs/akka/current/general/actors.html). The failing message is [not put back](https://doc.akka.io/docs/akka/current/general/supervision.html) |
| Erlang | A process waits in its own `receive`, and other messages stay queued | A supervisor starts a new process, which builds its state again. [Signals are sent asynchronously](https://www.erlang.org/doc/system/ref_man_processes.html), so earlier ones stand |
| Orleans | By default a grain finishes one request before the next, like `serial`. A reentrant grain [interleaves requests at each await](https://learn.microsoft.com/en-us/dotnet/orleans/grains/request-scheduling), like an ordinary actor | Stored state changes only where the code [calls `WriteStateAsync`](https://learn.microsoft.com/en-us/dotnet/orleans/grains/grain-persistence/) |

None of these undoes work across a wait by default. Atto already promises more:
the work between two awaits is all or nothing.

## Recommendation

Choose A, and make it visible:

1. State in chapter 18 that a turn ends at each `await` and at the end of the
   receive, whether or not the operation really had to wait. Otherwise timing
   would decide what a failure undoes.
2. Warn when a receive changes state both before and after an `await`. The usual
   fix is to work in locals and write once, after the last `await`.
3. Keep `serial` about overlap only.

If all-or-nothing receives prove necessary, add them later as their own opt-in
that rejects awaiting a reply and independent methods. That can be added without
breaking programs. Going from B or C to A cannot.

The rule for programmers is then short: **state must make sense at every
`await`, and in an ordinary actor must be read again after it.** The proof rules
in [`lean/actors`](https://github.com/atto-lang/atto-spec/tree/main/formal/verification/lean/actors)
require exactly this, for both kinds of actor.

## Proposed text for chapter 18

> A turn is the work of one receive from its start, or from its last commit, to
> its next `await` or its end. Reaching an `await` commits the turn. A failure
> discards the current turn only. Work committed earlier by the same receive
> stays, and its message is not redelivered.

Printing to standard output may wait for room but is not an `await`, and does
not commit.

## Related gap: message sequence numbers

Runtimes are adding `mail.sequence`. A send takes its number when it is
accepted, and the message arrives when the turn commits. A receiver can then see
a higher number before a lower one, and a failed turn leaves a gap. The
specification does not define `mail.sequence`, so nothing forbids this, and
nothing tells programmers to expect it. Proposed text:

> `mail.sequence` identifies an accepted send to this mailbox. Numbers are never
> reused. They may have gaps, and mail from different turns may arrive out of
> number order. Mail published by one turn to one mailbox arrives in the order it
> was sent. Do not use a gap to detect lost mail.

Alternatively, number messages when they are published. Order and gaps then
behave as readers expect, but `send` cannot return the number.

If several segments of one ordinary actor may run in parallel
([chapter 25](../spec/25-receive-invocation-stacks.md)), two of its turns can
commit in either order. Per-sender order should therefore be promised per turn,
not per actor. The [ActorTargets draft](actor-targets-v1.md) assumes per-sender
FIFO and needs the same wording.

## Evidence

The `actor-turns` programs in `atto-platform-conformance` were run on local
development builds of the Cranelift and .NET backends on 2026-12-31. LLVM was
not run. `await-commits.atto`, a runnable form of the example above, printed a total
of 10 before the failure and 0 after it on both. Its manifest accepts either result until this is decided.
