# Decision 2026-12-31 — Import from files inside a package, from namespaces across packages

**Status:** Proposed. The rule in the first section is the language owner's
direction of 2026-12-31. The sections after it fill in details and are proposed.

## Rule

1. **Inside a package**, an import may name a specific file. It may select a
   module declared without `pub`.
2. **Across packages**, an import names a package and selects from its published
   namespaces, never from a file. Every kind works this way: `module`, `class`,
   `trait`, `interface`, `actor`, `enum`, `fnc`, `const` and `type`.
3. A declaration in the default namespace is selected by its name, and one in a
   named namespace by the namespace and its name, as in `ns1.foo`.
4. Another package cannot reach a declaration without `pub`.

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

## Selecting from another package

```atto
import module foo from pkg '@acme.demo.tools';          // default namespace
import module ns1.foo from pkg '@acme.demo.tools';      // namespace ns1
import module ns1.foo as foo from pkg '@acme.demo.tools';
import class ns1.Client from pkg '@acme.demo.tools';
import trait ns1.Readable from pkg '@acme.demo.tools';
```

- The namespace must be published in the package manifest. For the default
  namespace that means a [`default` entry](../language/default-namespace-and-reexports-v1.md#3-declaring-the-default-namespace).
- A name without a prefix never searches named namespaces. If only `ns1` has a
  `foo`, `import module foo` fails, and the message should name `ns1.foo`.
- Local names follow the existing rules. A module binds its whole path, so a call
  is `ns1.foo.run()` ([dotted module names](2026-12-31-dotted-module-names.md)).
  Other kinds bind the last part, here `Client` and `Readable`
  ([unified static imports v1](../language/unified-static-imports-v1.md)). `as`
  binds only the alias.
- Module names may contain dots, so `ns1.foo` could mean module `foo` in `ns1` or
  a module named `ns1.foo` in the default namespace. A package that publishes
  both is rejected when it is built.
- An exported subpath such as `pkg '@acme.demo.tools/public/router'` names a
  published namespace, not a file, and stays valid.

`import foo.* as f from pkg '...'` in
[import selectors v1](../language/import-selectors-v1.md#1-aliased-wildcards)
reaches the public members of a namespace through the required alias. Nothing
enters the file's own scope.

## Backends

A compiler that refuses every module without `pub` must accept it when both
files are in one package, and must keep refusing it from another package.

## Conformance obligations

- Accept a plain module imported by a relative path and by a `+` path in one package.
- Reject the same module imported through `pkg` from another package.
- Reject a call to a member without `pub` in both cases.
- Accept `import module foo` for the default namespace and `import module ns1.foo`
  for `ns1`, and reach the right module when both exist.
- Do the same for a class and a trait.
- Reject `import module foo` when only `ns1` has it, and reject a package in which
  two public modules have the same full name.

Host-only models are not guest evidence.
