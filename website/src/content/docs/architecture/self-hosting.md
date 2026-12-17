---
title: How VEYR builds itself
description: "How the self-hosted VEYR compiler, assembler, runtime, and CLI build themselves, stage by stage, into identical output."
category: Architecture
order: 80
---

The VEYR you install is written in VEYR itself. The first compiler, written in
Rust, and its C runtime are only a starting point and a reference for
comparison. They are not included in the `dist/` folder you install.

## How a program is built

```text
source
  -> lexer        (selfhost/lexer.veyr: words + error messages)
  -> parser       (selfhost/parser.veyr: program tree + error messages)
  -> sema         (selfhost/sema.veyr: type checks, match coverage, typed tree)
  -> asm          (selfhost/asm.veyr: x86_64 assembly)
  -> assembler    (selfhost/assembler.veyr: standalone Linux program)
  -> executable   (runtime.veyr included, direct Linux system calls)
```

Every step above is VEYR code in `selfhost/`. The command-line tool is
`selfhost/veyr_cli.veyr`, and the runtime is `selfhost/runtime.veyr`.

## Building the toolchain the first time

Building the toolchain from source takes four steps:

1. **Stage 0 builds a code generator.** The temporary Rust `veyrc` compiles
   `selfhost/native_main.veyr` into `veyr-native`, a program that writes VEYR
   assembly.
2. **The code generator builds the assembler.** `veyr-native` writes assembly
   for `selfhost/asm_main.veyr`; the system C compiler turns it into
   `veyr-asm` (`cc -nostdlib -static -no-pie`). This is the only time a C
   compiler is used.
3. **The code generator builds the tool's assembly.** `veyr-native` writes
   assembly for `selfhost/veyr_cli.veyr`.
4. **The first assembler writes the tool.** `veyr-asm` turns that assembly
   into `veyr`: Stage 1.

`scripts/bootstrap-selfhost.sh` runs all four steps for you.

## Building itself identically

Once Stage 1 exists, VEYR builds itself:

```sh title="Terminal"
# Stage1 builds the CLI source into Stage2
./dist/bin/veyr build selfhost/veyr_cli.veyr \
  --runtime selfhost/runtime.veyr -o veyr-stage2

# Stage2 builds the same source into Stage3
./veyr-stage2 build selfhost/veyr_cli.veyr \
  --runtime selfhost/runtime.veyr -o veyr-stage3

cmp veyr-stage2 veyr-stage3
```

`cmp` exits silently when the two programs are identical. The integration test
`veyr_written_cli_reaches_a_byte_identical_fixed_point` checks that Stage 2 and
Stage 3 are the same non-empty file. Rebuilding also stays stable, so the
check gives the same result every time.

## Why a first compiler is needed

A compiler needs something to build it before the first VEYR program can run.
That starting point is called Stage 0. It stays in the repository for two jobs:

- compiling `native_main.veyr` during first-time setup, and
- serving as a reference for comparison in tests (reading words, parsing,
  error messages, type checks, and program output).

Normal builds through `veyr` use only the VEYR-built compiler and assembler.
They do not use Cranelift, a C compiler, or a linker.

## What lives where

| Path | What it does |
| --- | --- |
| `selfhost/token.veyr` | Token kinds, token values, and helpers for reading them |
| `selfhost/lexer.veyr` | Turns source text into tokens |
| `selfhost/ast.veyr` | Program tree data |
| `selfhost/parser.veyr` | Builds the program tree and recovers from errors |
| `selfhost/types.veyr` | Shared type data |
| `selfhost/hir.veyr` | Typed program tree |
| `selfhost/sema.veyr` | Name lookup, type checks, match coverage, typed tree building |
| `selfhost/modules.veyr` | Finds imported files and checks for cycles |
| `selfhost/diag.veyr` | Shows errors with file, line, column, and arrow |
| `selfhost/asm.veyr` | Writes x86_64 assembly |
| `selfhost/assembler.veyr` | Turns assembly into a standalone Linux program |
| `selfhost/runtime.veyr` | System calls, memory, cleanup, text, lists, formatting, I/O |
| `selfhost/veyr_cli.veyr` | `build`, `run`, `check`, `version`, `help` |

## Verification

`cargo test` runs 39 unit tests and 50 integration tests. They cover:

- Stage 0 examples, error messages, safe builds, program behavior, and memory
  cleanup;
- matching behavior between Stage 0 and the VEYR compiler;
- command-line behavior on all examples and a larger feature program;
- file input and output, program arguments, and error exit codes;
- error messages, imports, missing files, and circular imports;
- failed builds that leave no output, finding the runtime, and usage errors;
- collecting objects that refer to each other in cycles; and
- rebuilding the compiler into the same file (Stage 2 and Stage 3).

See `compiler/tests/cli.rs` for the exact checks.
