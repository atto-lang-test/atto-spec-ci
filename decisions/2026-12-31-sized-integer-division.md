# Decision 2026-12-31 — `/` on any two integers gives a `double`

**Status:** Normative from 2026-12-31. The owner accepted the recommendation to
have one division rule for all integer types. Extends the
[`int / int` decision](2026-12-31-int-division.md) and closes S-71. No backend
has executed this rule yet.

## Rule

1. **`/` on two integers of the same type gives a `double`**, for `i8`, `i16`,
   `i32`, `u8`, `u16`, `u32`, `u64` and `uint` as for `int`. Each operand
   converts to the nearest `double`, then IEEE division applies.
   For the `i32` values 7 and 2 the result is `3.5`.
2. **It never raises an arithmetic error.** `1 / 0` is infinity, `0 / 0` is NaN,
   and the minimum value divided by `-1` is an ordinary `double`.
3. **The result does not silently become an integer.** `val i32 n = a / b;` is a
   compile-time type error.

This does not add mixed operands. Whether an `i32` may meet an `int` in one
expression is the same question for `/` as for `+`.

Every `u64` and `int` above 2^53 may round when it converts. The smaller types
convert exactly.

## What this leaves open

`Integer.div_trunc` takes and returns `int`. Every `i8` to `i32` and `u8` to
`u32` value fits in an `int`, so a program can widen, divide and convert back.
A `u64` above the `int` maximum does not fit. Which operation divides it into
whole numbers is S-74.

Division of quantities with units is not covered. It keeps the rules of its own
proposals.

## Backends

- A backend must implement rule 1 or reject `/` on two sized integers at compile
  time. It must not return a truncated integer.
- On 31 December 2026 the Java, .NET and Rust compilers still truncate here.

## Conformance

`LIT-12` in `conformance/arithmetic-v1.json` is new and not executed yet.
