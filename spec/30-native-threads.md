# 30 — Native threads

**Status: PROPOSED, 2026-12-31. Not accepted, and no compiler implements it.** The specification had no rule for starting an operating system thread, and two draft contracts in `atto-platform-conformance` disagree. This chapter proposes one answer. The open points are listed at the end.

A program normally needs no threads of its own: actors and Tasks already share the [worker pools](06-async-and-scheduling.md#worker-pools-and-boot-topology). A native thread is for long computation that should not occupy a worker, or for a library that must stay on one thread.

## Starting and joining

```atto
fnc count_primes(int limit): int {
  // runs on its own thread
}

susp fnc main(): int {
  let started = thread.spawn(count_primes, 1000000);
  match started over
    on Ok(handle) -> {
      match await handle.join() over
        on Ok(count) -> { return count; }
        on Err(failure) -> { return -1; }
      end
    }
    on Err(refusal) -> { return -1; }
  end
}
```

```text
thread.spawn(entry, argument): Result<JoinHandle<R>, ThreadError>
handle.join(): Future<Result<R, ThreadError>>
```

1. `thread.spawn` starts a real operating system thread. It MUST NOT run the work as a Task or inline instead. A target without threads returns `Err`.
2. `entry` names a function known at compile time. It takes one argument and does not suspend.
3. `argument` moves into the thread. If the thread does not start, the caller still owns it.
4. `join` waits without blocking a worker, as every `await` does. Under [the 2026-12-22 decision](../decisions/2026-12-22-suspension.md) there is no `join_blocking`, and under the [suffix rule](06-async-and-scheduling.md#asynchronous-only-io) no separate `join_async`.
5. The result is delivered once. Cancelling a wait neither stops the thread nor uses up the join.
6. A handle has one owner. It cannot be copied, sent to an actor or stored in actor state, and the compiler rejects code that drops one without joining it.
7. If the thread's function throws or panics, `join` gives `Err`. Other threads and actors go on.

## Memory

A thread has its own heap and stack. It shares nothing with the thread that started it.

- The argument and the result may be `int`, `bool`, `string`, or an owned value built only from those.
- Borrows, actor state, actor references, closures, Futures and shared values are rejected at compile time.
- All memory of the thread is released after it has ended and its result has been taken.

`Arc`, locks and thread-local values are left to a later chapter.

## Limits

- Every thread counts against the memory space's thread limit, together with the pool's workers. At the limit, `thread.spawn` returns `Err` at once. It does not wait for room.
- The default limit leaves no room for extra threads, so a program gets them only when whoever runs it allows them.
- Untrusted code cannot start threads ([chapter 08](08-isolation-and-permissions.md)). A tenant VM refuses `thread.spawn`, whatever its limit.
- No thread is ever killed. The program ends only after its threads have.

## Open points

| Question | Proposed | Alternative |
| --- | --- | --- |
| How to start one | `thread.spawn(entry, argument)` | `Thread.spawn(options, closure)` from the other draft. It could be added later as a shorter form of the first. |
| Options such as a name or stack size | None at first | A third argument |
| Dropping a handle | Compile error | Join at the end of the scope |
