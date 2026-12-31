# Decision 2026-12-31 — A plain module can be imported inside its own package

**Status:** Proposed. The rule in the first section is the language owner's
direction of 2026-12-31: "only within same pkg, across packages only import
namespaces from pkg root, or like `<namespace>.*` or `<namespace>.foo.*`". The
sections after it are proposed readings of that sentence.

## Rule

1. **Inside a package**, a file may import a module declared without `pub` from
   another file by its path.
2. **Across packages**, imports name namespaces: from the package root, or in
   the forms `<namespace>.*` and `<namespace>.foo.*`. A module declared without
   `pub` cannot be reached.

```atto
// src/arena.atto
define module arena as
  pub fnc remaining(int used, int capacity): int { return capacity - align(used); }
  fnc align(int used): int { return used; }
end

// src/main.atto, same package
import module arena from "./arena.atto";   // accepted
pub fnc main(): int { return arena.remaining(2, 44); }
```

## Proposed details

- `define module m` and `define pub[pkg] module m` mean the same thing: visible
  to the files of the package.
- "Its own package" means the authenticated package identity of both files. An
  equal namespace name in another package does not count. A quoted `./`, `../` or
  `+` path cannot leave its package, so such an import always qualifies.
- **Members do not change.** A function, class or constant without `pub` stays
  private to its module, also for importers in the same package. In the example,
  `arena.align` is an error in `main.atto`.
- The unit files of `core`, `alloc` and `std` form one package for this rule, so
  they may import each other by selector. Programs reach a unit through its
  registered selector, as [core/alloc/std libraries v1](../language/core-alloc-std-libraries-v1.md)
  already says. This is why those files need no `pub` on the module.

## What this leaves open

See S-72 in [chapter 12](../spec/12-open-questions.md):

- Which names `<namespace>.*` and `<namespace>.foo.*` bind in the importing file.
  [Static imports v2](../language/static-imports-v2.md) admits no wildcard today.
- Whether imports of one declaration from another package remain, such as
  `import module router from pkg '...'` and `import actor Worker from pkg '...'`.
  Read strictly, the direction removes them. Programs and examples use them, so
  this decision does not reject them yet.

## Backends

A compiler that refuses every module without `pub` must accept it when both
files are in one package, and must keep refusing it from another package.

## Conformance obligations

- Accept a plain module imported by a relative path and by a `+` path in one package.
- Reject the same module imported through `pkg` from another package.
- Reject a call to a member without `pub` in both cases.

Host-only models are not guest evidence.
