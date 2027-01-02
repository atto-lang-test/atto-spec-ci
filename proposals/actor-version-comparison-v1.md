# Compare a new actor version with the running one on live messages, v1

Status: **proposed**, 2027-01-02. Implemented for programs from atto-source.cranelift: the compiler (atto-source.cranelift #1426), the runtime (atto-source.llvm #3014) and the command (atto-deploy.rs #39). The other compilers do not have it. It adds no syntax.
It is not the trial of [section 3.5](../spec/27-actor-heaps-stacks-and-hot-upgrade.md), which begins after an actor has changed. A comparison comes before, and no actor changes.
Extends [chapter 27, section 3](../spec/27-actor-heaps-stacks-and-hot-upgrade.md) and comes before the steps of a [release](actor-release-plan-v1.md).

## Problem

A canary shows whether a new version works, but by then real customers run on it. A version that fails is taken back, yet the turns that failed are lost. A version that computes a wrong number without failing is not found at all.

The question before a canary is: what would the new version have done with the messages that this program gets today?

## Proposal

A **comparison** runs the new code beside the old one, on the same messages, and compares. The new code answers nobody and changes nothing. No actor switches.

For some turns of an actor, the runtime keeps a copy of the state before the turn and of the message. After the old version has finished the turn, a hidden copy of the actor runs the new version on both. The runtime then compares what the two did, counts the result and throws the copy away.

```text
$ atto-deploy compare --cohort Payment --source shop.atto --compiler atto-cranelift --samples 1000
status    DIFFERENT
compared  1000/1000
same      994
state     5
messages  0
failed    1
repaired  0
left_out  2
field     total
```

### Which actors can be compared

AT1. The new version may be compared only if its `receive`, and everything that it can call, does nothing that reaches outside the actor. Allowed are: reading and changing its state, sending messages, writing to standard output and standard error, and failing. Files, sockets, processes, threads, randomness, starting actors and stopping actors are not allowed.

AT2. The compiler decides this from the code, for each kind of actor, and writes the answer and the first operation that is not allowed into the image. An operation that the compiler does not know is not allowed. The author writes nothing.

AT3. A kind that cannot be compared is refused before the comparison starts, with the name of that operation. It can still have a canary.

AT4. In the first profile a `receive` that can suspend is not allowed either. Between the two halves of such a turn, other turns change the state, so there is no single state to start from.

AT5. Reading a clock is not allowed in the first profile either, because the two versions would read different times. A later profile can give the new version the values that the old one read.

### What the hidden copy does

AT6. It starts from the committed state before the turn. If the two versions have different state fields, the state is migrated first, by the same rules as in an upgrade (rules 16 to 18). A migration that fails counts as `failed`.

AT7. Its sends are kept until its turn ends and are then dropped. A send of the copy succeeds. A turn in which a send of the old version was refused is left out (AT18), because the copy could not have known that. No other actor can see a comparison.

AT8. What it prints is dropped. Its failures are not reported to a supervisor, do not count for a restart limit and do not reach the health check of a canary.

AT9. It has its own memory with the limit of one actor. A turn that takes more than that counts as `failed`. A turn that never ends stops the actor, as it would after the upgrade. A runtime that can end a running turn ends the one of the copy and counts it as `failed`; the shared native runtime cannot.

AT10. The next comparison of the same actor starts again from the state of the **old** version. So one difference is counted once and does not spread to all later turns.

### What is compared

AT11. After both turns, in this order, and only the first difference counts:

1. Did the turn fail? Only a failure of the new version counts. If the old one failed and the new one did not, this is `repaired`.
2. The messages sent: receivers, order and contents.
3. The state. If the fields differ between the versions, the state of the old version is migrated after its turn, and the two results are compared.

AT12. A difference is not an error. A new version is meant to do something differently. The operator reads the numbers and decides. The command ends with status 1 if there was any difference, so that a script notices it.

AT13. The result names the field of the state that differed first. It shows no values, because they can be personal data.

### Effect on the running program

AT14. The old version always runs first, and its turn commits and its messages leave before the new version runs on that turn. So a comparison cannot delay or change the turn that it copies. It can delay later turns on the same carrier.

AT15. The operator sets how many turns are compared, and one in how many. When the mailbox of an actor is more than half full, its turns are not compared.

AT16. A comparison ends after its number of turns, when the version is dropped, or when a canary starts or actors get the version. It never starts one.

AT17. Nothing is stored. Messages and states exist only until the comparison.

AT18. A chosen turn that cannot be compared is counted as `left_out`, and another one is chosen in its place. This is so for a turn of the old version that suspended, was cancelled, or had a send refused, and for a message that the new version cannot read. A turn that starts while another one of the same actor is suspended is not chosen.

AT19. State that holds an array is refused in the first profile.

## Several kinds in one release

A release compares each kind on its own, against messages that the **old** version of the other kinds sends. Messages that only the new senders produce are not covered. The canary of each step covers them.

## Other systems

| System | What it does | What is different here |
| --- | --- | --- |
| [Envoy, Istio](https://istio.io/latest/docs/tasks/traffic-management/mirroring/) | Send a copy of each request to a second service and drop the answer | The second service really writes to its database. Here the compiler refuses code that would |
| [GitHub Scientist](https://github.com/github/scientist) | Runs old and new code in one process and compares the results | The author writes the experiment, and has to know that the code has no effects |
| Akka Persistence, Orleans journaled grains | Can replay stored events into a new version | Needs stored events. Works after the fact and for any past day |
| Erlang/OTP | [`sys:get_state`](https://www.erlang.org/doc/apps/stdlib/sys.html) and tracing can give state and messages to a tool | No comparison. The author would have to build it |

## Alternatives

- **Record messages to a file and replay them on a developer's machine.** Useful for finding an error again and again. But it stores customers' data, needs a file format for all values, and the state has to be stored too. It can be added later, on the same comparison.
- **Allow effects and intercept them.** A file write could be skipped. But then the new version continues with an answer that never happened, and everything after that proves nothing.
- **Keep one hidden copy for a long time.** It would find errors that build up over many turns. But after the first intended difference, every later turn differs as well.

## What has to be tested

- Each operation of the language that is not allowed by AT1 makes its kind refused, also when it is reached through a function, an interface or an array method.
- A program behaves the same with and without a comparison: same output, same states, same order of messages.
- Versions that differ in one of: a number in the state, a text in a message, the order of two sends, a failure, a state field. Each is counted in the right place.
- A comparison while the actor is stopped, restarted or upgraded, and while the version is dropped.
- A new version that loops for ever or uses all its memory does not harm the program.

## Open questions

1. **Output.** Is it right to allow standard output and to drop it (AT8)? Nearly every actor logs, so without this few kinds could be compared. Recommended: yes.
2. **Suspending receives.** A later profile could record the results of the awaited operations and give the same ones to the new version. Recommended: only after this profile is in use.

## AI provenance

Written by Claude Code (claude-opus-5-6), self-reported. No independent review yet.
