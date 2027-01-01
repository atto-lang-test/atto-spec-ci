# `set a <- b` borrows, and `set a <- take! b` moves

Date: 2026-12-31. Status: **owner direction, drafted for confirmation; TARGET,
backends NOT_EXECUTED**. Replaces the `set a <- b;` rows of the
[2026-11-27 ownership arrow](../language/copyable-ownership-v1.md#explicit-binding-ownership-arrow-owner-decision-2026-11-27),
where the arrow itself transferred ownership.

## Rule

`set` gives an existing writable local a new value. What happens to the value
on the right depends on how it is written:

| Statement | Effect | `b` afterwards |
| --- | --- | --- |
| `set a <- b;`, `b` is an `int`, `bool` or `float` | Copies the value | Usable |
| `set a <- b;`, `b` is anything else, including a `string` | `a` borrows `b`, read-only. Same as `set a <- borrow! b;` | Usable, but see the limits below |
| `set a <- take! b;` | Moves the value into `a` | An error to use, until it is given a new value |
| `set a <- copy! b;` | `a` owns a checked shallow copy | Usable |
| `set a <- new T();`, a literal or a call that returns an owned value | `a` owns the new value | — |

This is the rule that ordinary arguments and read-only locals already follow:
a plain name lends, and `take!` transfers. See
[argument borrowing](../language/implicit-argument-borrow-v1.md) and
[read-only local binding](../language/implicit-local-borrow-v1.md).

```atto
let string s = "a";
let string t = "b";

set s <- t;          // s borrows t; both can be read
set s <- "c";        // the loan ends, and s owns "c"
set s <- take! t;    // s owns "b"; reading t is now an error
set t <- "d";        // t has a value again
```

## Limits while `a` borrows `b`

- `b` may be read, and lent again read-only.
- `b` may not be changed, set, moved or dropped.
- `a` may not be used after `b` goes out of scope.
- `a` is read-only, and `take! a` is an error, because `a` does not own the
  value.

The loan ends when `a` is set again or goes out of scope. A compiler may end it
at the last use of `a` if it proves this on every path.

```atto
let string s = "a";
if ready do
  let string t = "b";
  set s <- t;        // error: s is read after t is gone
fi
stdio.out.write(s);  // write `set s <- take! t;` or `set s <- copy! t;` above
```

## What backends must do

- Evaluate the right side once. If it fails, `a` keeps its old value.
- After it succeeds, drop the old value of `a` exactly once if `a` owned it. If
  `a` held a loan, end the loan and leave the lender's value alone.
- Track whether `a` owns or borrows on every path. Where paths join, allow only
  what is legal for all of them. A binding that borrows is never dropped as an
  owner.
- Reject an unproved loan before emitting an artifact. Never turn `set a <- b`
  into a move, a copy or a shared owner without saying so.
- Keep rejecting `set a <- a;` and `set a <- take! a;` as self-moves.
- Strings get no exception. An implementation may share the bytes, but the
  limits above still apply.

## Not decided here

- **`let a <- b;`** still transfers under the 2026-11-27 rule. Giving it the
  meaning above would make `let` and `set` agree.
- **Field writes**, such as `set self.f <- b;`. A field that holds a loan needs
  a named lifetime, so these probably need an explicit `take!` or `copy!`.

## Migration

This changes the meaning of `set a <- b;` for every type that is not copied.

- Code that relied on the move must say `take!`.
- Code that changes `b`, or lets it go out of scope, while `a` is still in use
  must say `take!` or `copy!`.

A compiler should name both replacements in the error.

## Backend status

Observed on 2026-12-31 with small programs; this is not conformance evidence.

| Program | Java | LLVM (`atto-llvm`) |
| --- | --- | --- |
| `set s <- t;` on strings, then read `t` | Runs | Rejected as not supported yet |
| The same, with `t` going out of scope first | Runs; must become an error | Rejected as not supported yet |
| `set a <- b;` on objects, then read `b` | Rejected | Rejected: moves `b` |
| `set a <- take! b;`, strings and objects | Runs; reading `b` is an error | Does not parse |
| `set a <- borrow! b;` | Rejected | Does not parse |
| `set prev <- take! cur; set cur <- "c";` on strings | Rejected | Not tried |
| `set a <- a;` on an int | Runs; must be an error | Not established |

Java was atto-source.java #4141 at 0f33bc057e with #4123, #4127 and #4115 merged
in. .NET, Cranelift and Rust were not tried.

## Conformance

`contracts/set-arrow-borrow-v1.json` in atto-platform-conformance lists the
required programs. It replaces the case `owned-read-after-set` in
`ownership-arrow-v1.json`, which expects reading `b` to fail.
