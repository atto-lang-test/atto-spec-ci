# Decision 2027-01-01: an actor may call the functions of its own file

**Status:** Normative from 2027-01-01. Decided by the language owner. The details below
were written by Claude, and the owner can change them.

## The question

May an actor call a plain function that is declared in its own file? Compilers disagreed.
Some refused it as access to the surrounding file, and others compiled it.

```atto
fnc half(int n): int { return Integer.div_trunc(n, 2); }

define actor Counter as
  state { let int total = 0; }
  receive(ActorMail<int> mail): void using state.read, state.write {
    val int h = half(mail.value);
    self.handle_state(critical-write |s| -> { s.total += h; });
  }
end
```

## Rule

**Yes, on every backend and for every kind of actor.** The function needs no import and no
special mark. An actor in a file of a [shared namespace](2026-12-31-same-namespace-access.md)
may also call the functions that its file can see without an import.

This is the capability decision that
[implicit-receiver-qualified-calls-v1](../language/implicit-receiver-qualified-calls-v1.md)
asks for, next to the one for [plain-data enums](2026-12-31-plain-data-enums-in-actors.md).

## Why

A function is code and holds nothing. Calling one gives an actor no value of another actor, and
a file has no changeable variables that it could reach. Without this rule, people copy
the same helper into each actor.

## Details

- The function runs as part of the turn, with the actor's stack, limits and cancellation.
  If it panics, the actor fails.
- It cannot use `self`, the state, or the mail, unless a value is passed to it. A value from the
  mail or the state is passed under the same rules as in any other call in the actor.
- Its effects count as effects of the caller. So a function that is refused in an actor, or in an
  `untrusted` actor, because of what it does, stays refused when it is called through others.
- An actor still cannot capture a local variable from around its declaration.

## Conformance

- The example compiles and runs on every backend, for general, serial and `untrusted` actors.
- A function that calls another function of the file works too.
- A function with an effect that the actor may not have is refused, also two calls deep.
- A panic in the function fails only the actor that called it.
