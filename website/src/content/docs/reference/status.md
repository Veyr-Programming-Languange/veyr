---
title: What works today
description: "What VEYR 0.1.0 supports today, which language features are missing, and where the self-hosted toolchain differs from its design plan."
category: Reference
order: 120
---

VEYR `0.1.0` is a complete toolchain written in VEYR for the features listed
below. It does not yet include every feature planned for the next version.

## Available today

- Functions with `fun`, recursion, forward references, and a `main` entry
  point.
- `let` / `var` values, blocks, shadowing, assignment, and changing fields.
- Basic types: `Int`, `Float`, `Bool`, `String`, and `Unit`.
- Structs, enums (including recursive and empty enums), fields, named and
  positional struct construction (`Point { x: 1, y: 2 }` and `Point(1, 2)`),
  and struct literal and pattern shorthand.
- Pattern matching with values, names, conditions, and complete coverage
  checking.
- Groups with `@group::member` access (or `group.member`), global setup
  order, local groups, and changeable members.
- Relative imports without a project file; each file loaded once, imported
  files first, and cycles rejected.
- Growable `List<T>` with `list`, `push`, `list_get`, `list_set`, `list_pop`,
  `join`, and `len`, plus method-call syntax such as `xs.push(1)` and
  `xs.get(0)`.
- `for` loops over integer ranges (`0..n`, `0..=n`) and lists, plus `while`
  loops with `break` and `continue`.
- Readable word operators `and`, `or`, and `not` as the primary spellings,
  with `&&`, `||`, and `!` as aliases.
- String interpolation such as `"count: {n}"` for `Int`, `Float`, `Bool`,
  and `String`, with literal braces escaped as `{{` / `}}` or `\{` / `\}`.
- Optional semicolons: statements end at a newline, `;`, or the closing `}`,
  and commas can be replaced by line breaks inside lists of fields, variants,
  match arms, arguments, and struct initials.
- Built-in functions for output, formatting, checks, panics, file access,
  program arguments, byte and string operations, and float conversion.
- Automatic memory cleanup: VEYR's collector finds unused values, handles
  cycles, and keeps 64 free lists by size.
- A VEYR-written compiler, x86_64 code generator, program assembler, runtime,
  and command-line tool (`build`, `run`, `check`, `version`, `help`,
  `--runtime`, `-o`, `--release`).
- A VS Code extension (`editors/vscode/`) with syntax highlighting, snippets,
  `.veyr` file icons, `veyr check` diagnostics, and Check/Run/Build commands.
- Safe builds and error messages with file, line, column, source line, and an
  arrow.
- Building the compiler twice produces the same file, and 39 unit tests plus
  50 integration tests.

## Not available yet

- Maps, `Option` / `Result` standard types, and `for` loop steps or reverse
  ranges (`for i in 0..n` counts upward by one).
- Generics beyond `List<T>`, traits, closures, function values, inherent
  methods declared inside types, arrays/slices, and tuples beyond `Unit`.
- Type inference beyond local starting values.
- Comparing structs and enums with `==` or `!=`.
- Or-patterns, rest patterns (`..`) in patterns, and range patterns.
- Iterator helpers such as `map` / `filter`, list slicing, and list patterns.
- Design plan items that are not in yet: compiler directives (`#`),
  concurrency and threading, a profiler, formatter tools, a language server
  (LSP), and package tools. Enum `::` paths such as `Shape::Circle` are
  rejected with a hint to use `.`.

## Where it differs from the design plan

- **Function keyword:** VEYR uses `fun` instead of the design plan's `fn`;
  `fn` and `func` are rejected with a hint about `fun`.
- **Group and enum access:** group members use the signature
  `@group::member` form (`@settings::count`), with `group.member` also
  accepted. Fields and enum variants use a dot (`p.x`, `Shape.Circle(r)`);
  enum `::` paths are rejected with a hint.
- **Readable syntax:** statements end at a newline by default and semicolons
  are optional; `and` / `or` / `not` are the primary logic spellings; strings
  support `{expr}` interpolation; any function can be called as a method.
- **Code generator:** the published toolchain uses VEYR's own x86_64 code
  generator and assembler with no LLVM, Cranelift, C compiler, or linker. The
  temporary first-stage `veyrc` still uses Cranelift and `cc`, and is not
  shipped.
- **Memory management:** conservative mark-and-sweep tracing, automatic and
  safe for cycles. A more precise scheme may come later.
- **Optimization:** `-O` / `--release` is accepted but does nothing yet.
- **Runtime loading:** the command-line tool reads `runtime.veyr` when
  compiling, from the install layout or `--runtime <path>`; it is not built
  into the program.
- **Platform:** Linux x86_64 only.
- **Number edge cases:** `INT64_MIN / -1` and dividing by zero do not stop
  cleanly at the language level.
- **Text:** UTF-8 text, `len` counts bytes, no indexing syntax, and NUL bytes
  are rejected in literals and `read_file`. Interpolation covers `Int`,
  `Float`, `Bool`, and `String`; other types need a helper function.
- **Unit:** `Unit` parameters and group members are rejected; `Unit` values
  have no runtime representation.

## License

VEYR is released under the MIT License. See the repository's `LICENSE` file.
