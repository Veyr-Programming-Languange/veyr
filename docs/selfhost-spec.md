# VEYR Self-Host Specification

## Goal

Ship VEYR as a full VEYR implementation: compiler, runtime, CLI, and build
tooling are written in VEYR and run natively. The only lower-level boundary
is the operating system/process interface (Linux x86_64 syscalls).

## Product constraints

1. **Native speed.** The VEYR frontend, x86_64 backend, ELF assembler, and
   runtime are compiled to native machine code. There is no tree-walking
   interpreter for normal builds, and a VEYR build does not invoke a C
   compiler or external linker.
2. **Automatic memory management.** VEYR programs never call `free` or manage
   byte counts, and users write no ownership annotations. The VEYR runtime
   uses a conservative mark-sweep tracing collector which is cycle-safe and
   needs no compiler-side ownership tracking.
3. **No Cargo.toml for VEYR projects.** A VEYR project has no mandatory
   manifest or lockfile. The build unit is an entry file (`fun main`) plus
   relative `import "path.veyr";` declarations. The published toolchain tree
   likewise contains only the `veyr` binary and the VEYR runtime source.
4. **Friendly syntax stays in place:** `fun`, primary word operators
   `and`/`or`/`not` (symbols remain aliases), newline statements with optional
   semicolons, `for` ranges and lists, method call syntax, string
   interpolation, named or positional struct construction with shorthand,
   `group` with `@group::member` (or `group.member`), and diagnostics with
   file, line, column, source snippet, and caret. Enum `::` paths are
   rejected with a migration hint to use `.`.

## Bootstrap architecture

- **Stage0 (temporary bootstrap/dev only):** the Rust `veyrc` compiler with
  its Cranelift backend and C runtime. It remains in the repository to
  bootstrap the VEYR toolchain and run Stage0 compatibility tests, and is not
  part of the published `dist/` tree.
- **Source bootstrap sequence:**
  1. Stage0 builds `selfhost/native_main.veyr` into `veyr-native`, a VEYR
     asm emitter.
  2. `veyr-native --runtime selfhost/runtime.veyr selfhost/asm_main.veyr`
     emits assembly for the VEYR assembler; the system C compiler is used
     only here (`cc -nostdlib -static -no-pie`) to turn that assembly into
     the `veyr-asm` bootstrap binary.
  3. `veyr-native --runtime selfhost/runtime.veyr selfhost/veyr_cli.veyr`
     emits assembly for the CLI; `veyr-asm` assembles it into `veyr`
     (Stage1).
- **Fixed point (self-host gate):** Stage1 builds the CLI to produce Stage2;
  Stage2 builds the CLI again to produce Stage3. Stage2 and Stage3 are
  byte-identical; this is verified by the integration test
  `veyr_written_cli_reaches_a_byte_identical_fixed_point`.
- **Published layout:** `scripts/bootstrap-selfhost.sh` produces
  `dist/bin/veyr`, `dist/lib/veyr/runtime.veyr`, and `dist/LICENSE`. The CLI discovers its
  runtime from an explicit `--runtime <path>` or relative installation
  candidates (`bin/../lib/veyr/runtime.veyr`, `bin/../share/veyr/runtime.veyr`,
  and common system paths). Building/running a program needs only this tree;
  no Rust, Cargo, C compiler, libc, or linker is required.

## Self-hosted components

| Path | Responsibility |
| --- | --- |
| `selfhost/token.veyr` | Token kinds, token representation, payload accessors |
| `selfhost/lexer.veyr` | VEYR lexer with exact float/token literal handling |
| `selfhost/ast.veyr` | Untyped AST data model |
| `selfhost/parser.veyr` | Recursive-descent/Pratt parser with error recovery |
| `selfhost/types.veyr` | Shared semantic type representation |
| `selfhost/hir.veyr` | Typed HIR data model |
| `selfhost/sema.veyr` | Name resolution, type checking, exhaustiveness, HIR lowering |
| `selfhost/modules.veyr` | Manifestless relative import resolution and cycle checks |
| `selfhost/diag.veyr` | Diagnostic rendering with path/line/column/caret |
| `selfhost/asm.veyr` | x86_64 GNU Intel assembly backend (SysV ABI) |
| `selfhost/assembler.veyr` | Two-pass assembler and static ELF writer |
| `selfhost/runtime.veyr` | VEYR runtime, syscalls, strings, lists, GC, formatting, I/O |
| `selfhost/veyr_cli.veyr` | `veyr` CLI: `build`, `run`, `check`, `version`, `help` |
| `selfhost/native_main.veyr` | Bootstrap asm emitter driver |
| `selfhost/asm_main.veyr` | Bootstrap assembler driver |
| `selfhost/check_main.veyr`, `hir_main.veyr`, `lexer`/parser drivers | Stage0-built front-end compatibility drivers and tests |

## Runtime and memory model

- **Runtime startup:** `_start` captures the initial stack pointer, argv, and
  envp, calls `__veyr_rt_boot`, initializes global groups, then calls
  `veyr_main`; returning from `main` calls `__veyr_rt_finish`.
- **Syscall boundary:** runtime services use the raw x86_64 `syscall`
  instruction through `__veyr_syscall6`; there is no libc dependency. The
  resulting executables are static, non-PIE `ET_EXEC` ELF files based at
  `0x400000` with one RWX `PT_LOAD` segment.
- **Strings:** each heap string has an 8-byte byte-length header followed by
  bytes and a trailing NUL. `__veyr_addr_of` yields the byte data pointer
  (header + 8); length is stored at `data - 8`.
- **Collector:** conservative mark-sweep over a 16-byte-per-block header
  (`next`, payload size with low mark bit). Roots are the active machine
  stack, registered global-group ranges, and the transitive closure of
  pointer-looking words in marked payloads. Blocks are address-sorted for
  binary search, marking uses an explicit worklist, and a heap-range filter
  rejects obvious non-pointers. Unmarked blocks move to one of 64 segregated
  free bins (exact 8-byte classes through 256 bytes, power-of-two classes
  above), giving O(1) allocation reuse and avoiding long free-list scans.
  Unreachable cycles are collected.
- **Statistics:** setting `VEYR_GC_STATS=1` in a compiled program's
  environment prints `gc: collections=<n> live=<bytes> threshold=<n>` to
  stderr at normal exit.
- **Floats:** printed with `%.15g`-compatible formatting; literal bits use
  exact IEEE-754 parsing matching Stage0.

## Project and diagnostic model

- Imports are relative to the importing file, resolved textually (`..` and
  `.` normalized), loaded once, ordered dependencies-first, and rejected on
  cycles with the full chain.
- Missing entry files, missing imported files, and cycle errors are reported
  as CLI diagnostics with exit code 1 and no output artifact.
- Diagnostics carry combined-source byte offsets mapped back to the owning
  file, line, column, source line, and caret.

## Verification

`cargo test` in the repository runs:

- Stage0 unit tests for lexer, parser, diagnostics, and semantic analysis;
- Stage0 CLI integration tests (examples, diagnostics, atomic builds,
  runtime panics/asserts, file I/O, lists, automatic GC);
- VEYR self-host component parity tests for lexer/parser/modules/sema/HIR;
- VEYR CLI integration tests covering native build/run/check, runtime parity
  with Stage0 on examples and a broad language-feature program, file I/O and
  program arguments, panic/assert/bounds exit codes, diagnostics and imports,
  atomic failed builds, default output and `--release`, installed runtime
  discovery, unreachable-cycle collection, usage errors, and the Stage2/
  Stage3 byte-identical fixed point.

## Current language scope and remaining gaps

Implemented: the Phase 1 core language plus structs, enums (including
recursive/empty enums), pattern matching with guards and exhaustiveness
checking, groups (`group.member`), fields and mutable places, manifestless
imports, `List<T>`, strings/bytes, `for` ranges and list iteration, method
call syntax, string interpolation, positional struct construction, optional
semicolons and word-form logic operators, builtins for I/O/args/formatting,
and automatic memory management.

Still not implemented / known gaps:

- maps, `Option`/`Result` standard types, `for` loop step syntax, and reverse
  ranges;
- generics beyond `List<T>`, traits, inherent methods declared in types,
  closures/function values, arrays/slices beyond `List<T>`, tuples beyond
  `Unit`, and inference beyond local initializers;
- structural equality for structs/enums;
- PRD Mark System directives (`@` exists for `@group::member` group access,
  not directives), concurrency/threading, profiler, formatter, LSP, and
  package tooling;
- `-O`/`--release` is accepted by the CLI but code-generation optimization is
  currently a no-op;
- the CLI reads the VEYR runtime source at compile time from the install
  layout or `--runtime <path>`, rather than embedding it inside the binary;
- target is Linux x86_64 only; integer division edge cases (`INT64_MIN / -1`
  and division by zero) are not clean language-level panics.
