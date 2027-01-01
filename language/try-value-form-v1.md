# `try` as a value, `do try` as a statement (v1 proposal)

Status: **PROPOSED, not accepted.** No compiler implements it. Until the owner
accepts it, [imperative try blocks](imperative-try-blocks-v1.md) stays in force,
where `try … end` and `try { … }` mean the same.

The owner raised the idea on 2027-01-01: without braces, `try` could produce a
value, to fit the other forms.

## The pattern it follows

| Statement | Value |
| --- | --- |
| `do match … end` | `match … end` |
| `do select … end` | `select … end` (a `Future<T>`) |
| `if … do … fi` | `if … then … else … fi` |
| `do try … end`, `try { … }` | `try … end` |

Erlang, Elixir and Gleam treat this kind of block as a value too.

## Example

```atto
let int port = try
  parse_port(text);
catch (Error e)
  8080;
finally
  log_done();
end;

do try
  save(order);
catch (Error e)
  report(e);
end
```

## Rules for the value form

1. The value is the last expression of the `try` body, or of the `catch` body
   when an error was caught. Both must have the same type. A body that always
   throws has no value and fits any type.
2. `finally` gives no value. It runs exactly once, after the value is computed,
   and cannot change it. This is the existing rule for `return`.
3. `catch` takes the same errors as today. `raise`, panic and cancellation pass
   through, and the value is then never produced.
4. `return` inside the value form follows the rule for value `match`: it gives
   the value of the `try`, and does not leave the function. `break` and
   `continue` cannot leave it either.
5. Ownership follows value `match`. Both bodies hand over an object they own, or
   the program is refused.
6. A value that nobody uses is an error, with a hint to write `do try`.
7. `try { … }` with braces stays a statement. It never gives a value.

`do try` has exactly the meaning that `try … end` has today. `return` in it
leaves the function.

`try` directly before `readch`, `writech` or `select` keeps its present
meaning, a channel operation that does not wait. Question 3 below asks how a
body that starts with one of these words is written.

`maybe` is unchanged. It matches values such as `Ok` and `Err`, and never
catches an error.

## Effect on existing code

`try … end` is a statement today, so a program that uses it has to change to
`do try … end`. The formatter can do this, because the two are the same tree.
On 2027-01-01 three programs in the conformance repository use the form without
braces, and 63 use braces. Programs with braces need no change.

Suggested order: compilers accept `do try` first, then programs move, and only
then does `try … end` become a value. No program changes its meaning silently,
because rule 6 refuses an old statement instead of running it differently.

## Questions for the owner

1. Is the form accepted, with `do try` as the statement?
2. Should `return` in the value form give the value (rule 4), or be refused, so
   that only the last expression counts?
3. How should a body that starts with `readch`, `writech` or `select` be told
   apart from `try readch`? One choice is that `try` at the end of a line opens a
   block. Another is that such a body must be written in parentheses.

## Tests it needs

Accepted: a value from the body; a value from `catch`; `finally` that changes a
variable used in the value; nested value forms; an object from each body; a body
that always throws; `do try` with `return`, `break` and `continue`.

Refused, with no output: bodies of different types; an unused value; `break` out
of the value form; a `catch` body without a value; a borrowed value that would
outlive its owner.
