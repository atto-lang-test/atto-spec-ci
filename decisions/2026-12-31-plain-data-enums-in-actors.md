# Decision 2026-12-31 — An actor may use a plain-data enum from its own file

**Status:** Normative from 2026-12-31. The language owner was asked S-73 and said to
go ahead with the recommendation. The details were chosen to complete it, and the
owner can change them. Resolves S-73. On 2027-01-01 the owner agreed that a payload may
also be an `ActorRef`.

## Rule

An actor may use an enum declared in its own file, as state or in its code, when the
enum is **plain data**: each payload is `int`, `bool`, `String`, the `ActorRef` of a
declared actor, another plain-data enum, or a record of these.

```atto
define enum Level { Low, High { by: int } }

define actor Meter as
  let Level level = Level.Low;
  receive(ActorMail<int> mail): void {
    val next = Level.High { by: mail.value };
    self.handle_state(critical-write |s| -> { s.level = next; });
    return;
  }
end
```

## Why

A plain-data enum is only a type. It gives the actor no function, no state and no
authority. It is also what an actor needs to
[convert an enum whose cases changed](../proposals/actor-upgrade-from-syntax-v1.md)
in a live upgrade.

An `ActorRef` in an enum gives an actor nothing that a field of type `ActorRef` does
not already give it.

## Ownership

An `ActorRef` is a handle. Copying it does not copy the actor, and losing it does not
end the actor. So an enum is owned like its payloads:

- If every payload may be copied, the enum may be copied, and a `match` copies a
  reference out of it. The copy stays usable after the enum was moved or replaced.
- If any payload of any case has an owner, for example a `List`, the whole enum has
  one. It moves, and using it after `take!` is an error.
- `take!` ends the use of a name also when its value may be copied.
- Everything that is refused for a plain `ActorRef` is refused for an enum that can
  hold one, also through an alias or a nested enum: making one from a value of a type
  parameter, moving it into a thread, and saving it with the state of an actor that
  outlives its process.

## Details

- This is the capability decision that
  [implicit-receiver-qualified-calls-v1](../language/implicit-receiver-qualified-calls-v1.md)
  asks for, and only for these enums. A backend that isolates an actor from other
  declarations of its file still does so for functions, modules, classes, interfaces,
  aliases and every other enum.
- What an actor may send or receive does not change. An enum can be legal as state
  and still be refused as mail.
- Whether an `untrusted` actor may use such an enum is not decided. Java refuses it.
- A compiler must not expand an enum again for each use, because a small file can
  nest enums so that the expansion doubles at every level.

## Conformance obligations

- Accept an actor that holds a plain-data enum as state, matches on it, and nests one
  plain-data enum in a record payload of another.
- Keep an `ActorRef` in an enum in state, send through it after a `match`, and keep it
  across a live upgrade, a migration block and the way back.
- Accept two uses of a copied enum that holds an `ActorRef`. Reject a use after `take!`,
  and reject a second use of an enum that also holds a `List` after it moved.
- Reject a value of a type parameter where an enum that can hold an `ActorRef` is
  expected, also inside `Option` and `List`.
- On a backend with same-file isolation, reject the same actor when a payload is a
  class or a `List`.
- Reject mail of an enum that the mail rules refuse, also when the actor may hold it.
- Convert one enum into another in an `upgrade from` block and back in `downgrade to`.

Host-only models are not guest evidence.
