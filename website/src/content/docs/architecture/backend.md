---
title: From code to a program
description: "How the VEYR compiler turns source into a standalone Linux x86_64 executable, from tokens and assembly to a static ELF file."
category: Architecture
order: 90
---

VEYR does not rely on large external compiler libraries, a C compiler, or a
system linker. It writes assembly text itself and turns it into a program in
the same process.

## Turning code into assembly

`selfhost/asm.veyr` reads the typed program from `selfhost/hir.veyr` and writes
GNU Intel-syntax x86_64 assembly using the System V calling convention. It
keeps local values in stack slots, which keeps assignment and loops simple and
allows the runtime to scan the stack for references to managed values. Programs
define `main` in source; the runtime entry point `_start` calls `veyr_main`
after setup.

The output is ordinary GNU assembler text, so it is easy to inspect. VEYR's own
assembler understands the labels, directives, instructions, and addressing
modes that `asm.veyr` produces.

## The assembler

`selfhost/assembler.veyr` reads the assembly twice, resolves labels, encodes
x86_64 instructions and addressing modes, lays out data, and writes a
standalone program file:

- target: Linux x86_64;
- base address: `0x400000`;
- one `PT_LOAD` segment that is readable, writable, and executable;
- static output with no dynamic loader or C library dependency.

Builds are written to a temporary file beside the destination and renamed only
on success. If a build fails, no file is left behind and any previous program
is preserved.

## Runtime and system calls

`selfhost/runtime.veyr` is included in every program and talks to Linux
directly with x86_64 `syscall` instructions through helper functions such as
`__veyr_syscall6`. There is no C library dependency. Startup `_start` saves the
initial stack pointer, `argv`, and `envp`, calls `__veyr_rt_boot` to set up
global groups, and then calls `veyr_main`. When `main` returns,
`__veyr_rt_finish` flushes output and prints memory statistics when enabled.

Runtime helpers cover:

- system calls, memory reads and writes, and taking addresses;
- pointer adapters for strings and lists (`__veyr_addr_of`,
  `__veyr_str_from_addr`, `__veyr_list_from_addr`);
- bit operations and float bit conversions;
- startup stack, `argv`, `envp`, and global state access.

## How values are stored

| Value | Representation |
| --- | --- |
| `Int` | 64-bit integer |
| `Float` | IEEE-754 f64, bitcast into 64-bit slots |
| `Bool` | One byte `0` or `1`, widened in slots |
| `String` | Pointer to heap data; length stored in an 8-byte header before bytes |
| `List<T>` | Handle with length, capacity, and pointer to a collector-managed slot buffer |
| Struct | Heap block with one 8-byte slot per field at `index * 8` |
| Enum | Heap block with an `i64` tag at offset 0 and value slots from offset 8 |

Heap strings have an 8-byte byte-length header followed by bytes and a trailing
NUL. `__veyr_addr_of` adds 8 to yield the data pointer; length lives at
`data - 8`. Strings cannot be changed; joining and slicing create new strings.

## Scope and limits

- The target platform is Linux x86_64 only.
- Every built program has a single memory segment that is readable, writable,
  and executable.
- `-O` / `--release` is accepted by the command-line tool, but the code
  generator currently does not optimize anything yet.
- Whole-number edge cases (`INT64_MIN / -1`, division by zero) do not stop
  cleanly at the language level.
