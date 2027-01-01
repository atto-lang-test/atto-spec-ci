# Clocked hardware actors v1

**Status: owner decisions recorded 2026-12-31 (section 1); the rest is a PROPOSED DRAFT,
2026-12-26. Not normative, and no grammar is ratified here.** The experimental Rust compiler in
`atto-lang/atto-source.hdl` implements sections 3 to 5 for `bool`, `int` and the sized integers.
Section 8, pipelines, was added on 2026-12-31 and is under implementation.

This proposal says what an Atto actor means when it is compiled to synchronous hardware:
how clocks, reset, mailbox capacity, turns, failures and arithmetic behave. It gives the
HDL backend rules to implement and test.

It fills in the clock, reset and sequential-logic topics listed in
[#1047](https://github.com/atto-lang/atto-spec/pull/1047), for actors only. #1047 warns that
CPU actor semantics do not map directly to gates. This proposal agrees: it admits a small
subset and rejects everything else.

It builds on [chapter 05](../spec/05-actors-and-state.md) (actors),
[chapter 18](../spec/18-runtime-guarantees.md) (turns and restart) and the
[arithmetic decision](../decisions/2026-12-22-arithmetic.md).

## 1. Decisions

The owner decided Q1 to Q6 on 2026-12-31: Q3 first, then the other recommendations as written.
Q7 followed the same day.

| # | Question | Decision |
|---|---|---|
| Q1 | Where do clocks and resets appear? | Not in source. One clock and one synchronous, active-high reset per compiled module, supplied by the target profile |
| Q2 | Where is mailbox capacity declared? | On the actor declaration, using the existing name `mailbox_capacity`. Required, with no default |
| Q3 | What happens to `+` and `-` on overflow? | Checked by default, with wrapping requested by name (section 6) |
| Q4 | What does a failed turn do? | The actor stops, keeps its committed state and queued mail, and waits for `restart` |
| Q5 | Must hardware actors be declared `serial`? | Yes, in v1 |
| Q6 | How does an actor produce output? | As the reply to a unary request, or by Q7. Other sends come later |
| Q7 | How do actors pass messages to each other? | In a fixed pipeline, with `emit` and `Actor.pipe`. A full receiver makes the sender wait (section 8) |

## 2. Example

```atto
#[mailbox_capacity(2)]
define serial actor Accumulator as
  state {
    let u8 total: 0
  }

  receive(ActorMail<Add> mail): void ::
    val total = self.handle_state(critical-write |s| -> {
      s.total = s.total + mail.value.amount;
      return s.total
    });
    mail.respond_with(total).or_throw();
  end
end
```

`Add` is a message class that implements `UnaryRequest<u8>`, with one field, `u8 amount`.
`receive` returns `void` and answers with `mail.respond_with(...)`, as the
[open surface forms decision](../decisions/2026-12-31-open-surface-forms.md) (Q9) rules.

This is illustrative, not a passing fixture. The attribute's argument form depends on a
proposal that is not yet ratified
([annotations v1](../language/unified-annotations-attributes-v1.md)).

## 3. What v1 admits

- One actor type compiles to one hardware module. Each instance is fixed at build time.
- State fields, message fields and replies have a fixed bit width: `bool` and the sized
  integers of [chapter 17](../spec/17-primitives-and-core-types.md), including `int` as signed
  64-bit.
- State initializers are compile-time constants.
- No message field is called `valid` or `ready`, because `in_valid` and `in_ready` are ports.
- `receive` is non-suspending, and its work has a bound known at compile time.

The compiler rejects everything else before writing any output. That includes `susp`, `await`,
tasks, dynamic `spawn`, heap allocation, strings and dynamic collections, recursion, unbounded
loops, `send` to another actor (section 8 has the alternative), and a missing `mailbox_capacity`. It never falls back to software.

**Why `serial` (Q5).** Ordinary actors may run several receives at once. This hardware runs one
turn at a time, so requiring `serial` makes the source say so. A later version could admit an
ordinary actor when the compiler can show the difference is unobservable.

**Why no default capacity (Q2).** Capacity becomes physical storage, so its cost should be
visible in source. A deployment may pick a different capacity only by changing the declaration.

## 4. Interface

| Port | Direction | Meaning |
|---|---|---|
| `clk`, `rst` | in | Clock (rising edge) and synchronous, active-high reset |
| `in_valid`, `in_<field>` | in | A message is offered |
| `in_ready` | out | The mailbox has room |
| `out_valid` | out | A reply is waiting |
| `out_error` | out | The reply is a failure; `out_reply` is then zero |
| `out_reply` | out | The reply value |
| `out_ready` | in | The receiver takes the reply |
| `fault` | out | The actor has failed and is waiting |
| `restart` | in | Resume after a failure |

A transfer happens on a rising edge where both `valid` and `ready` are high. Outputs depend only
on registers and `rst`, never on other inputs in the same cycle. This lets modules be connected
without creating combinational loops through these ports.

**Clocks (Q1).** Source does not name clocks, because a clock is a property of the device and
board, like a thread pool on a CPU. Everything in one module shares one clock. Connecting modules
on different clocks needs an explicit crossing component, which v1 does not provide. The
integrator must not connect them directly.

## 5. Behavior

**Sending.** A message is accepted on the edge where `in_valid` and `in_ready` are both high. That
edge is the admission point in chapter 05, the hardware equivalent of `Ok(ack)`. While `in_ready`
is low nothing has been accepted, and the sender keeps the message.

**Turns.** A turn starts when a message is queued, the actor is not faulted, and the reply slot is
empty or being emptied on that edge. The whole turn completes on that one edge: it takes the
oldest message, updates state and stages the reply. Reserving the reply slot first means a turn
never finishes with nowhere to put its result.

A message accepted on one edge can run on the next, so its reply appears two edges after it is
offered. With no stalls, the actor completes one message per cycle. If a turn's logic is too slow
for the target clock, the build fails timing. v1 does not split a turn across cycles.

**Failure (Q4).** A turn that throws an unhandled error, such as overflow, follows chapter 18's
restart rules:

| Chapter 18 | Hardware |
|---|---|
| Uncommitted work is discarded | State registers keep their previous values |
| The running message is not redelivered | It has left the mailbox |
| A waiting caller gets a typed failure | A reply with `out_error` high |
| The supervisor is told on CONTROL | `fault` goes high, whether or not the mailbox is full |
| Queued mail carries over, in order | The mailbox is untouched and still accepts mail up to capacity |
| Restart loads the last committed state | `restart` clears `fault`, and turns resume on the following edge |

The logic that drives `restart` is the supervisor, and it owns the restart budget. Tying `restart`
high gives automatic recovery with **no** limit. That is the integrator's choice and not a
conforming supervisor. `restart` has no effect on a turn failing on the same edge.

The error is one bit in v1. A typed error code would need a wider port.

**Reset.** While `rst` is high, `in_ready`, `out_valid` and `fault` are low, so no transfer can
happen. The next edge restores every state initializer and empties the mailbox and reply slot.

Reset ends the actor instance, like losing the process that hosts it. Accepted mail and any
undelivered reply are lost. Chapter 18 forbids losing accepted mail *silently*, so whoever drives
`rst` must treat it as ending all outstanding requests. Use `restart` to recover from a failure
without losing mail. An asynchronous external reset must be synchronized before it reaches `rst`.

### Worked trace

Capacity is 2. `200 + 100` overflows `u8`, so the second message fails. Values are shown just
before each edge.

| Cycle | in_valid / amount | in_ready | queued | total | out_valid | reply | fault | restart |
|---|---|---|---|---|---|---|---|---|
| 0 | 200 | 1 | 0 | 0 | 0 | - | 0 | 0 |
| 1 | 100 | 1 | 1 | 0 | 0 | - | 0 | 0 |
| 2 | 5 | 1 | 1 | 200 | 1 | 200 | 0 | 0 |
| 3 | - | 1 | 1 | 200 | 1 | error | 1 | 0 |
| 4 | - | 1 | 1 | 200 | 0 | - | 1 | 1 |
| 5 | - | 1 | 1 | 200 | 0 | - | 0 | 0 |
| 6 | - | 1 | 0 | 205 | 1 | 205 | 0 | 0 |

`out_ready` is high throughout. The 5 was already queued when the actor failed. It survives the
restart and is added to 200, the last committed total.

## 6. Arithmetic (Q3)

**Decided by the owner, 2026-12-31:** `+` and `-` are checked by default in hardware, as the
[arithmetic decision](../decisions/2026-12-22-arithmetic.md) requires everywhere else. Wrapping
is requested by name. This applies to pure functions as well as actors.

The rest of this section is the proposed detail:

- `wrapping_add(a, b)` and `wrapping_sub(a, b)` reduce the result modulo the operand width and
  never fault. [Virtual hardware v1](virtual-hardware-v1.md) uses the same names.
- A pure function that uses `+` or `-` compiles to a module with an extra one-bit output,
  `out_fault`. On overflow it is high and `out_result` is zero. Other modules keep their ports.
- An intermediate overflow is a fault, even when the final value would fit.
- Only the selected arm of a conditional can fault.
- An expression whose value is discarded may not contain checked arithmetic. Removing it would
  hide the overflow, so the compiler rejects it.

In an actor, a fault is a failed turn, as section 5 describes.

The widths `u1`–`u64` that the HDL backend accepts also go beyond chapter 17's `u8`, `u16`, `u32`
and `u64`. Odd widths matter in hardware, so chapter 17 should either admit them or the backend
should mark them as an extension.

## 7. Checking an implementation

An implementation must preserve these properties, for every input sequence:

- **P1.** Each accepted message starts exactly one turn, in acceptance order.
- **P2.** Each turn produces exactly one reply, in order, and none is lost or overwritten.
- **P3.** Committed state always equals that of an actor running the same messages one at a time,
  with failed turns changing nothing.
- **P4.** The mailbox never exceeds its capacity, and nothing accepted is dropped.
- **P5.** No turn runs while the actor is faulted.
- **P6.** A reply that is not taken stays valid and unchanged.
- **P7.** Reset from any state gives the initial state, with no transfer during reset.

P1 to P6 assume `rst` stays low. P1 says a message starts at most once by any given time; that it
*eventually* starts also needs the receiver to keep taking replies and the supervisor to restart.

[`verification/clocked-hardware-actor-v1.mjs`](../verification/clocked-hardware-actor-v1.mjs) is a
model of the example with 2-bit values. It tries every 5-cycle input sequence at capacities 1 and 2
(497,664 sequences), resets from every reachable state, and confirms that 8 deliberately wrong
variants are caught. It also prints the trace above. **It is a bounded host model only:** it does
not parse Atto, and it says nothing about generated hardware.

Before the HDL backend claims support it needs:

1. Compiled positive fixtures: the example at capacities 1, 2 and 3, a multi-field message, and a
   signed `int` state.
2. Rejected fixtures, each with no output written: missing capacity, zero capacity, a non-`serial`
   actor, a suspending `receive`, a non-constant initializer, and `send` to another actor.
3. Generated RTL checked for P1 to P7 by simulation and by bounded model checking or induction,
   with wrong variants that must fail.
4. The mailbox checked against `rtl/atto_fifo.sv`. That FIFO also accepts a message when full if
   one leaves on the same edge, which makes `in_ready` depend on `out_ready`. The rules here are
   stricter, so the comparison must account for that difference.
5. Synthesis and timing results for a named device, reported separately.

## 8. Pipelines (Q7)

**Decided by the owner, 2026-12-31:** hardware actors pass messages along a pipeline whose order
is fixed at compile time. The rest of this section is the proposed detail.

```atto
define class Sample implements OneWayMessage as
  val int amount;
end

define class Scaled implements OneWayMessage as
  val int amount;
end

#[mailbox_capacity(2)]
define serial actor Doubler receives Sample emits Scaled as
  receive(ActorMail<Sample> mail): void ::
    emit(Scaled(mail.value.amount + mail.value.amount));
  end
end

#[mailbox_capacity(2)]
define serial actor Totals receives Scaled emits Scaled as
  state { let int total: 0 }

  receive(ActorMail<Scaled> mail): void ::
    val total = self.handle_state(critical-write |s| -> {
      s.total = s.total + mail.value.amount;
      return s.total
    });
    if total > 9 {
      emit(Scaled(total));
    }
  end
end

define const running_total = Actor.pipe(Doubler(), Totals());
```

The forms come from existing proposals, which this section does not ratify: `receives`, `emits`
and `emit` from [pipe ports v1](../language/actor-pipe-port-contracts-v1.md), `Actor.pipe` from
[chapter 14](../spec/14-actor-pipeline-factories.md), and `OneWayMessage` from
[typed replies v1](TYPED_ACTOR_REPLY_PROTOCOL_V1.md).

**What is admitted**

- A pipeline is a top-level constant with 2 to 16 stages, and becomes one hardware module of that
  name. The hardware runs from reset, so there is no `.start()`. Chapter 14's builder describes the
  graph, and the chip is the started graph.
- A stage is an actor in the same file, without constructor arguments. An actor may be used at
  several positions. Each position is its own instance, with its own state.
- Each stage declares `receives` and `emits`, and receives exactly the class the stage before it
  emits. Both classes are `OneWayMessage`: nothing in a pipeline waits for a reply.
- A turn emits at most one message, as its last statement. It may emit none, so a stage can filter.
- `handle_state`, if used, comes first, and its result can be used in what follows. `emit` is not
  allowed inside it, because a turn may not wait while it holds the state.

Branches, merges, loops, nested pipelines and replies between stages are rejected.

**Who owns the handshake.** The receiver owns its mailbox. The stage before it is its only sender.
Each link uses the ports of section 4: a message moves on a rising edge where the sender's
`out_valid` and the receiver's `in_ready` are both high.

**Waiting.** Each stage has one output slot, in place of the reply slot of section 5. A turn starts
only when that slot is empty or being emptied on that edge, even if it then emits nothing. So a full
receiver makes its sender wait *before* a turn, with the message still queued and no state changed.
This is how `emit` waits for room, which pipe ports v1 permits. It differs from `send`, which returns
`FULL` at once ([chapter 05](../spec/05-actors-and-state.md)).

**Failure.** A turn's state change and its message happen on the same edge, as
[chapter 18](../spec/18-runtime-guarantees.md) requires, and a failed turn does neither. The failed
message has left the mailbox, and there is no caller to tell, so `fault` is the only report.

Each stage has its own `fault_<n>` and `restart_<n>`, numbered from 0. Other stages keep working. A
failed stage still accepts mail until its mailbox is full, then the stage before it waits. Nothing
after the failed message is lost. One `rst` resets every stage.

**No deadlock.** A stage waits only for the next stage, its own `restart`, or the output to be
taken. Stages are in a line, so no stage can wait for itself through others. If the output is taken
and failed stages are restarted, every message is eventually handled.

**What must hold.** For every input sequence, including stalls, failures and restarts, and while
`rst` stays low:

- **P8.** The messages a pipeline puts out are those of its stages run one message at a time, in the
  order the inputs were accepted. None is lost, repeated or reordered.
- **P9.** Every failed turn raises that stage's `fault` exactly once.
- **P10.** Once input stops, with the output taken and every `restart` high, the pipeline empties
  within a fixed number of cycles. For two stages that is 7 cycles at capacity 1 and 11 at
  capacity 2.

P10's numbers come from trying every state of a small model of the handshake. Generated hardware
must be checked separately.

## 9. Left for later

Sending to an actor by reference, replies between actors, branching and merging pipelines, turns
that take several cycles or emit several messages, memories, multiple clocks and crossings, typed
error codes, streaming replies, and persistent state.
