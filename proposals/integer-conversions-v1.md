# Converting between integer types

Status: **PROPOSED** 2027-01-01, for the language owner to confirm (S-82).

`int` is 64 bits wide and `i32` is 32, so an `int` may not fit in an `i32`. This
proposes that a program must write that conversion, and says what happens when
the value does not fit.

## The rule

**1. A conversion between two different integer types is always written**, in
both directions. It is `value as Type`.

```atto
val int count = read_count();
val i32 a = count;           // compile-time error
val i32 b = count as i32;    // checked when it runs
val int c = b as int;        // always fits, still written
```

This holds wherever a value meets a declared type: a binding, an assignment, an
argument, a return value, a field or an element. `int`, `i64` and `int64` are
[one type](../decisions/2026-12-31-int-is-i64.md), so nothing is written between
them.

**2. A literal takes the type it is given, if it fits.** `val i32 a = 7;` needs no
conversion, and neither does the `1` in `a + 1`. A literal that does not fit is a
compile-time error. A minus sign belongs to the literal, so
`val i32 low = -2147483648;` is valid.

Only literals get this. A named constant has a type, so
`const int LIMIT = 10; val i32 a = LIMIT;` is an error, even though 10 fits.

**3. A value that does not fit throws `ArithmeticOverflowError`**, the ordinary
error that `+` on two `i32` values throws. It never wraps and never saturates.
`value as? i32` gives `None` instead, and `Some` when the value fits.

**4. Both operands of an arithmetic or comparison operator have the same integer
type.** For an `i32` named `a` and an `int` named `count`, `a + count` is a
compile-time error. The program writes `(a as int) + count` or
`a + (count as i32)`, which choose different widths for the sum. Shift counts
keep their own rule.

## Why, and the alternative

The alternative is what Forge does today for `int` to `i32`: **accept the
conversion without writing it when the compiler can prove the value fits**, and
refuse it otherwise. That is safe, and shorter. It is not proposed, for three
reasons:

- **Compilers would accept different programs.** What can be proved depends on
  how far each compiler looks. The same file could compile on one and not on
  another.
- **A distant edit could break a line.** `val i32 a = count;` stops compiling
  when `count` changes from a constant to a function's result.
- **It does not replace a written form.** Most values read at run time cannot be
  proved to fit, so `count as i32` is needed anyway.

A compiler may still use such a proof to drop the run-time check, or to warn that
a check always fails.

Writing the other direction is already decided: `i32` does not widen silently to
`int`. The cost is more typing in code that mixes widths. Code that uses only
`int` is not affected.

## What the spec says now

- [Type tests, conversion, and scoped using](../language/type-tests-casts-and-using-v1.md)
  rejects implicit widening and narrowing. It is itself only proposed.
- [Numeric semantics](../language/numeric-semantics-v1.md) forbids implicit
  promotions. It is a target, not a decision.
- **Two documents disagree on the spelling.** That first document does not admit
  `x as T` and uses `T.from` and `T.try_from`.
  [Chapter 02](../spec/02-types-and-patterns.md) defines `x as T` as a checked
  cast and `x as? T` as its `Option<T>` form. This proposal follows chapter 02,
  because Forge already compiles `a as int`.
- The [division decision](../decisions/2026-12-31-sized-integer-division.md)
  leaves open whether an `i32` may meet an `int` in one expression. Rule 4
  answers that.

## What compilers do today

Forge was run at `bbb26018` (`forge_scalar`). In each row `count` is an `int`.

| Program | Forge | This proposal |
| --- | --- | --- |
| `val i32 a = 7;` | accepted | accepted |
| `val i32 a = 3000000000;` | refused | refused |
| `val i32 a = count;`, where `count` is 9 | accepted | refused |
| `val i32 a = count;`, where `count` is 3000000000 | refused | refused |
| Passing `count`, which is 9, to an `i32` parameter | accepted | refused |
| Returning an `int` parameter from a function that returns `i32` | refused | refused |
| `a + count`, where `a` is an `i32` | refused | refused |
| `count as i32` | **refused** | accepted, checked |
| `a as int` | accepted | accepted |

So Forge has no direct way to convert an `int` it cannot prove fits. Its checked
casts to declared refinement types were not tested here.

Other compilers were not run for this proposal.

## If it is accepted

- Write the rule as a decision, and correct the `x as T` row in the type-test
  document.
- Forge accepts `count as i32`, and refuses an unwritten conversion even when it
  can prove the value fits.
- A compiler without `as` between integer types refuses the program. It must not
  convert silently.
- Add conformance cases for a value that fits, one that does not, both edges of
  the range, `as?`, a literal out of range, and mixed operands.

Conversions to and from floating-point types are not covered here.
