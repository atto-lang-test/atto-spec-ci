> **AI agent instructions (organization-wide):** Before working on code, issues, or pull requests, read and follow the [organization `AGENTS.md`](https://github.com/atto-lang/.github/blob/main/AGENTS.md), including its **merge-first stealth-development policy**. Honor any repository-local `AGENTS.md`, explicit holds, and GitHub-enforced rules.

# atto-source.hdl

Experimental hardware-description compilation backend for AttoLang.

## Naming and specification migration

This is the canonical [AttoLang backend repository](https://github.com/atto-lang/atto-source.hdl). Use `.atto` for portable AttoLang source and update local remotes to `https://github.com/atto-lang/atto-source.hdl.git`; do not use historical repository links or naming in new examples.

- **Normative grammar and semantics:** [atto-spec](https://github.com/atto-lang/atto-spec). Check the current versioned contracts for ownership operations (`borrow!`, `take!`, `share!`, `copy!`, `copy!!`), implicit argument borrowing, `lt!` binders, `eq`/`neq` value equality, `susp` effects and file/module `define const`. These are *specification targets*, not claims of executable support in this backend.
- **Positive and negative guest execution evidence:** [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance) and [atto-compilers-parity-testing](https://github.com/atto-lang/atto-compilers-parity-testing). Report `passed`, `failed`, `unsupported` or `not executed`, and pin exact compiler, source tree, target and toolchain.
- **Portable shared sources and target constraints:** [atto-common-source](https://github.com/atto-lang/atto-common-source) and [atto-target-profiles](https://github.com/atto-lang/atto-target-profiles). Keep backend-specific gaps explicit, and do not infer guest parity from host tests or zero-step CI runs.

## Scope

This repository is the AttoLang ecosystem home for:

- Hardware-target exploration, synthesizable subset definition, and capability-gated compilation.
- Compatibility with the [canonical language specification](https://github.com/atto-lang/atto-spec) where applicable.
- Evidence-based tests, benchmark results, and cross-backend conformance reporting.

## Architecture and compatibility

AttoLang is designed around actors, explicit ownership, and portable concurrency semantics. Backend-specific optimizations must not silently change the shared language contract. Runtime capabilities, target restrictions, and unsupported features should be documented explicitly.

## Building and testing

Consult the checked-in source tree and CI workflows for verified commands and supported targets. Add target-specific build instructions and exact-head execution results as they become available; do not treat a passing host-unit test as proof of guest-language conformance.

### Virtual device simulator

Run the memory-mapped [timer example](examples/virtual-timer.atto) with Node 22 or newer.

```sh
node examples/run-virtual-timer.mjs
```

[`compileVirtualDevice(source)`](src/virtual-device.mjs) returns a JavaScript class with private per-instance state. Use booleans for `bool` ports and `BigInt` for unsigned data ports. Unsupplied data inputs start at `false` or zero. `VirtualClock.attach(device)` places the instance on a clock, `connect` links matching ports on that clock, and `step()` advances one rising edge.

`setInput(name, value)` sets a steady level and `readOutput(name)` reads the settled value. `pulseInput(name, levels)` accepts a boolean strobe and an optional record of steady input levels as one operation. The strobe remains active through the next successful edge, then returns to the underlying level. `cancelPulse(name)` clears the strobe and leaves the steady levels in place. After a rejected edge, the host can change inputs or cancel the strobe and retry at the same cycle.

The [timer adapter](examples/virtual-timer.mjs) uses aligned 32-bit word transfers at base `0x1000`. `LOAD` (`0x00`) contains the reload count. Write `1` to `CONTROL` (`0x04`) to capture `LOAD` and arm, or `2` to acknowledge. Read `STATUS` (`0x08`) for the level interrupt and `COUNT` (`0x0c`) for the remaining count. The arm edge loads the count and clears the interrupt. Later edges decrement a positive count, with the transition from `1` to `0` asserting the interrupt. Reset takes priority over arm, and expiry takes priority over acknowledgment on the same edge.

Successive arm writes before an edge use the last captured `LOAD`. Multiple acknowledgments before an edge act as one strobe. The reset input clears the device's internal count and interrupt. The bus adapter retains its `LOAD` value.

`MmioBus.map` accepts an own-property record of trusted, synchronous callbacks. Each callback receives a region-relative byte offset, and a write also receives a `u32` word. Reads return `u32` words and writes return `undefined`. The bus rejects nested access or remapping on the same bus during a transfer. Device state atomicity applies to simulated edges. Each adapter is responsible for keeping its own host-side state consistent when a callback fails.

## Project status

This README describes the repository's intended responsibilities. Feature support and release readiness must be established from implementation, tests, and CI evidence rather than this description alone.

## Related repositories

- [AttoLang organization](https://github.com/atto-lang)
- [Language specification](https://github.com/atto-lang/atto-spec)
- [Platform conformance](https://github.com/atto-lang/atto-platform-conformance)
- [Commercial infrastructure](https://github.com/atto-co)

## Repository ownership and contribution routing

**Belongs here:** HDL-target language subset, high-level-to-RTL lowering, hardware ABI, synthesis constraints and negative compile fixtures.

**Belongs elsewhere:** FPGA board deployment belongs in atto-platform.fpga; ASIC implementation constraints in atto-platform.asic; portable language rules in atto-spec.

**Security and portability boundary:** Do not silently reinterpret dynamic/actor semantics as synthesizable; reject unsupported allocations, host I/O and unschedulable concurrency.

AttoLang is the canonical project identity. Use `.atto` source and `atto-*` naming for all new documentation and portable library code. This README defines scope, not feature readiness.

**Acceptance:** name exact source SHA/tree, runtime/toolchain, positive and negative checks and execution receipt before claiming support. Host-only tests and empty CI steps do not prove guest execution.
