---
title: Commands
description: "Reference for the veyr command-line tool: build, run, check, version, and help commands, options, exit codes, and runtime lookup."
category: Reference
order: 110
---

The `veyr` program is the VEYR-written compiler, assembler, and runtime driver
all in one.

## Command summary

```sh
veyr build <file.veyr> [-o <output>] [--release] [--runtime <path>]
veyr run <file.veyr> [--release] [--runtime <path>] [-- args...]
veyr check <file.veyr>
veyr version
veyr help
```

## Commands

### `veyr build <file.veyr>`

Builds the entry file and every imported file into one standalone program.

- Without `-o` / `--output`, the file is written in the current directory and
  named after the source (`foo.veyr` becomes `./foo`).
- `--release` / `-O` is accepted; it does not optimize anything yet.
- A build writes to a temporary file beside the destination and renames it
  only on success. If it fails, no file is left behind and any previous output
  is kept.
- `--runtime <path>` chooses the VEYR runtime source file.

### `veyr run <file.veyr>`

Builds a temporary program, runs it, passes along its exit code, and deletes
the temporary file. Everything after `--` is passed to your program as
arguments.

```sh title="Terminal"
veyr run app.veyr -- first second
```

### `veyr check <file.veyr>`

Checks your code (reading, parsing, imports, and type checking) without loading
the runtime or building a program. `-o` and runtime options are not accepted
for this command.

### `veyr version` and `veyr help`

`version` prints `veyr 0.1.0`. `help` prints usage information and exits with
code `0`.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Missing input, compile error, build failure, or runtime failure |
| `2` | Command-line usage error: unknown command, missing input, unknown option, or an option not valid for that command |

For `veyr run`, a normal exit code from your program is returned as-is. A
panic or failed assertion stops the program with signal status `134`.

## Finding `runtime.veyr`

If `--runtime <path>` is not provided, `veyr` looks for `runtime.veyr` in:

1. the directory containing the executable (`<exe-dir>/runtime.veyr`);
2. the installed layout:
   - `<exe-dir>/../lib/veyr/runtime.veyr`
   - `<exe-dir>/../share/veyr/runtime.veyr`
   - `<exe-dir>/../selfhost/runtime.veyr`
3. `selfhost/runtime.veyr` and `./runtime.veyr` relative to the working
   directory;
4. common system paths:
   - `/usr/local/lib/veyr/runtime.veyr`
   - `/usr/local/share/veyr/runtime.veyr`
   - `/usr/lib/veyr/runtime.veyr`.

If no runtime is found, the tool prints a clear error, exits with code `1`,
and creates no output.

## Error messages

Compiler and runtime errors show the file, line, column, source line, and an
arrow at the problem:

```text
error: type mismatch: expected `Int`, found `Bool`
  --> app.veyr:2:16
   |
 2 |     let x: Int = true;
   |                  ^^^^
```

See [Working with multiple files](/docs/language/modules/) for errors that
point into imported files.
