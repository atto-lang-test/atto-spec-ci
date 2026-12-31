# What does a failure undo after an `await`?

**PROPOSED 2026-12-31, waiting for the language owner (S-67).** The owner has not
agreed to keep a finished step's work when a later step fails.
[Chapter 18](../spec/18-runtime-guarantees.md#commit) carries the proposed text.

> An `await` splits a receive into steps. When a step finishes, its
> `handle_state` changes and its mail are saved together. If a later step fails,
> only that step is undone.

It is already decided that a successful turn commits its state and its mail
together, and a failed turn commits neither. Chapter 18 does not say whether an
`await` ends a turn. This proposal says it does: one step is one turn.

**The end of a `handle_state` block is not a save point.** It only releases access
to the state. A block cannot contain an `await`, a send or a spawn
([rule](../language/explicit-concurrency-progress-v1.md)), so its changes and the
mail about them can only be saved together at a later point. Saving at the end
of the block could keep a new count and lose the message that reports it.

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

The Cranelift and .NET backends keep the first step, so 10 is lost. The failed
message is not redelivered, so nothing puts it back. `serial` does not help: it
keeps other receives out, but the failure is the receive's own.

## Options

| | A. Save after each step (proposed) | B. Save only when the receive ends | C. B for `serial` actors, A for the rest |
|---|---|---|---|
| Failure after an `await` | Work before the `await` stays | All of it is undone | Depends on the actor |
| Ordinary actors | Overlapping receives share one committed state | Each receive needs its own copy, and a rule for two that change the same field | As A |
| Mail sent before the `await` | Delivered at the `await` | Held until the receive ends | Depends on the actor |
| Send a request, then await the reply | Works | Never finishes: the request is not delivered until the receive ends | Never finishes in a `serial` actor |
| Long receives | Progress is kept, and reserved mailbox room is released at each `await` | A slow `await` holds room in every target mailbox, so other senders see `FULL` | As B in a `serial` actor |
| Compiler and runtime work | None | A redesign of ordinary actors | Small for receives alone |

C could let a request leave early so that its reply can arrive. The other actor
would then have acted on work that may still be undone, and the language would
need a rule for which sends count as requests.

C costs more than it first appears in other ways too. A serial actor's independent methods and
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
each step is all or nothing.

## Recommendation

Choose A, and make it visible:

1. A step ends at each `await` and at the end of the receive, whether or not the
   operation really had to wait. Otherwise timing would decide what a failure
   undoes.
2. Warn when a receive changes state in more than one step. The usual fix is to
   work in locals and change state once, after the last `await`.
3. Keep `serial` about overlap only. Every actor changes state through
   `handle_state`. A serial actor may need less locking for it, or none.

If all-or-nothing receives prove necessary, add them later as their own opt-in
that rejects awaiting a reply and independent methods. That can be added without
breaking programs. Going from B or C to A cannot.

The rule for programmers is then short: **state must make sense at the
end of every step, and in an ordinary actor must be read again after it.** The proof rules
in [`lean/actors`](https://github.com/atto-lang/atto-spec/tree/main/formal/verification/lean/actors)
require exactly this, for both kinds of actor.

## Receives that run in parallel

**OPEN (S-69).** An ordinary actor's receives may
[run in parallel](../language/actor-execution-classes-v1.md). `handle_state` stops two
blocks from overlapping, but a block's changes are not saved until its step
ends. In between, another receive could:

- read a change that is then undone, and save a result based on it
- change the same field between this step's read block and its write block, so
  one of the two updates is lost

**Recommendation:** once a step has used the actor's state, no other receive of
that actor may use the state until the step ends. Work that does not touch state
can still run in parallel. A step never waits inside itself and each actor has
one state, so this cannot deadlock.

The simplest way to do this is to run one step of an actor at a time. The .NET
runtime and the C++ runtime that LLVM and Cranelift share appear to do that,
from reading their source. The Lean model assumes it, so it says nothing about
parallel steps. The alternative is to give each step a private copy and check
for conflicts when it ends, which needs a retry rule.

## Not settled here

Whether `select` and channel operations that wait also end a step. Other receives
may run then too, so the same rule is the natural one, but no backend was
checked.

## Related gap: message sequence numbers

Runtimes are adding `mail.sequence`. A send takes its number when it is
accepted, and the message arrives when the turn commits. A receiver can then see
a higher number before a lower one, and a failed turn leaves a gap. The
specification did not define `mail.sequence`, so nothing told programmers to
expect this. The rule proposed in chapter 18:

> `mail.sequence` identifies an accepted send to this mailbox. Numbers are never
> reused. They may have gaps, and mail from different turns may arrive out of
> number order. Do not use a gap to detect lost mail.

Alternatively, number messages when they are published. Order and gaps then
behave as readers expect, but `send` cannot return the number.

Mail from one sender to one mailbox arrives in the order the sender's turns
commit, and within a turn in the order it was sent. When one turn starts after
another has committed, its mail always arrives later. Two overlapping turns can
land in either order, and there is no order between senders or across mailboxes.
This is [proved for the actor model](https://github.com/atto-lang/atto-spec/tree/main/formal/verification/lean/actors),
which runs one segment of an actor at a time. A backend that runs several in
parallel ([chapter 25](../spec/25-receive-invocation-stacks.md)) must publish
turns to a mailbox in the order they commit.

## Evidence

The `actor-turns` programs in `atto-platform-conformance` were run on local
development builds of the Cranelift and .NET backends on 2026-12-31. LLVM was
not run. `await-commits.atto`, a runnable form of the example above, printed a total
of 10 before the failure and 0 after it on both. Its manifest accepts either
result until the owner decides. `failed-turn-send.atto` finishes a `handle_state`
block and a send, then fails with no `await`. Both backends undid both.
