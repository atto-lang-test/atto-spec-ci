# Decision 2027-01-01: a loop may move an outer object if it then leaves the loop

**Status:** The language owner agreed on 2027-01-01 that a program may move an object
inside a loop if it always leaves the loop right after with `break`. The details below
follow from that and are a proposal until this page is merged.

## Rule

```atto
fnc first_match(rebind Box spare, int wanted): int {
  let int i = 0;
  while i < 10 do
    if i eq wanted do
      val int got = store(take! spare);   // moves spare ...
      break;                              // ... and no later round can see it
    fi
    i = i + 1;
  done
  return i;
}
```

1. A loop body may move an object declared outside the loop. It is an error only if
   control flow leads from the move to another round of the same loop and the object
   has not received a new value on the way.
2. `break`, `return` and an error that leaves the loop all end it. `continue` does not.
   `break` ends only the loop it belongs to: if an outer loop can run again, the move
   is still an error there.
3. The condition and the update part of a loop belong to each round.
4. After the loop the object counts as moved if any path to that point moved it.
   Using it there is an error, as after an `if` in which one branch moves it.
5. Cleanup on the way out runs after the move. A `finally` or `defer` that runs
   because of the `break` may not use the object.

```atto
while ready() do
  store(take! spare);      // error: the next round would move spare again
done

while ready() do
  while ready() do
    store(take! spare);    // error: break leaves only the inner loop
    break;
  done
done

while ready() do
  store(take! spare);
  break;
done
show(spare);               // error: spare may have moved
```

## Why

The program is safe: the object moves at most once, and nothing reads it afterwards.
It is also a common way to search for something and hand an object over when it is
found. Without the rule a program needs a flag and a second `if` after the loop.

A compiler already follows `break` and `return` to know which code can run next, so
the rule needs no new kind of analysis. It replaces "repeated positions cannot move
outer owner" in `language/ownership-lifetimes-v1.json`, which looked at where the
move is written and not at what can run after it.

## What backends must do

- Accept moves that rule 1 allows and refuse the three errors above with the usual
  use-after-move error.
- Drop the object exactly once. If only some paths move it, the cleanup at the end
  must know which path ran.
- Judge by control flow, not by the shape of the source: `if found do store(take! spare);
  break; fi` and `if not found do continue; fi store(take! spare); break;` are equal.

On 2027-01-01 Cranelift's class compiler follows the rule. Rust and Java refuse a
move that is followed by `break`. The other backends have not been checked.

## Conformance

The shared ownership programs in atto-borrow-checker.rs get a case for each accepted and
each refused form above, and every compiler runs them.
