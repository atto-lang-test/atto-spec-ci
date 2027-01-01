# Decision 2026-12-31 — How a `double` prints, and `int` next to `double`

**Status:** Proposed. The language owner agreed on 2026-12-31 to rules 1 and 4.
Rules 2, 3, 5 and 6 complete them and wait for review.

## Text

1. **A `double` prints as the shortest text that reads back as the same number,
   always with a decimal point.** `4 / 2` prints `2.0` and `0.1 + 0.2` prints
   `0.30000000000000004`. Of several texts of that length, the nearest to the
   number is used. This holds for `to_string`, `stdio` output and string
   templates.
2. **There is no exponent from `1.0e-4` up to, but not including, `1.0e16`.**
   Outside that range the text is one digit, a point, the other digits or `0`,
   then `e` and the exponent without `+` or leading zeros: `1.0e16`, `1.25e-7`.
3. The other values print as `Infinity`, `-Infinity`, `NaN` and `-0.0`. NaN has
   no sign. The locale of the host program never changes the text.

## `int` next to `double`

4. **In `+`, `-`, `*` and `/`, an `int` operand next to a `double` converts to
   the nearest `double`**, and the result is a `double`: `1 + 2.5` is `3.5`.
5. **A comparison must give the exact answer.** The `int` 9007199254740993 and
   the `double` 9007199254740992.0 are different numbers, although converting the
   first gives the second. A backend compares the exact values, or it
   rejects the comparison unless the `int` is a constant that a `double` holds
   exactly, as in `x > 0`. This follows
   [numeric semantics](../language/numeric-semantics-v1.md).
6. Nothing else converts. `val double x = 1;` and passing an `int` to a `double`
   parameter are compile-time type errors, and so is every step from `double` to
   `int`.

## Backends

- A backend must give exactly this text or reject the program. Java's
  `Double.toString` and .NET's `ToString` use other rules for the exponent, so
  neither can be used unchanged.
- Floating-point operations must not be fused or reordered, because every backend has to
  give the same bits.

## What this leaves open

- Whether `eq` between an `int` and a `double` variable must be accepted
  everywhere (the rest of S-56).
- The text of a `float`, and how source turns a `double` into an `int`.

## Conformance

- `LIT-13`: the text of a `double`.
- `LIT-14`: an `int` next to a `double` in arithmetic and comparisons.
