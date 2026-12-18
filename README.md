# VEYR

VEYR is a small programming language with a native, self-hosted toolchain.
This repository contains the compiler, x86_64 backend, assembler, runtime, CLI,
examples, website docs, and editor support.

The toolchain implements the Phase 1 core of the v0.2 PRD plus structs, enums,
and pattern matching from Phase 2. Most of it is written in VEYR itself under
[`selfhost/`](selfhost); a small Rust compiler and C runtime remain as a
development bootstrap (Stage0).

> **Status:** self-hosted and ready to publish for the implemented language
> scope, but not a complete implementation of the PRD. See
> [Status and deviations](#status-and-deviations).

## Contents

- [Quick start](#quick-start)
- [VS Code extension](#vs-code-extension)
- [CLI](#cli)
- [Language guide](#language-guide)
- [Status and deviations](#status-and-deviations)
- [How the toolchain works](#how-the-toolchain-works)
- [Testing](#testing)
- [License](#license)

## Quick start

### Install the published toolchain (Linux x86_64)

```sh
curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh
veyr version
```

The installer puts `veyr` in `~/.local/bin` and its runtime source in
`~/.local/lib/veyr/runtime.veyr`. It also adds `~/.local/bin` to your shell
setup if needed.

It downloads the latest GitHub release when one exists. If no release has been
published yet, it builds the toolchain from source instead, which needs `git`,
Rust, Cargo, and a C compiler available as `cc`.

The compiled `veyr` produces static Linux x86_64 programs directly. Building
your programs needs no C compiler, linker, or libc.

### Build from source

To build the self-hosted toolchain from a checkout:

```sh
sh scripts/bootstrap-selfhost.sh
./dist/bin/veyr version
./dist/bin/veyr run examples/hello.veyr
./dist/bin/veyr build examples/shapes.veyr -o shapes
./shapes
```

The bootstrap needs Rust/Cargo (tested with 1.99) and a C compiler (`cc`;
override with `VEYR_CC=/path/to/cc`). The resulting `dist/` tree needs neither:

```
dist/bin/veyr                 # CLI, compiler, and assembler (static executable)
dist/lib/veyr/runtime.veyr    # runtime source, found automatically
dist/LICENSE                  # MIT license
```

### Develop the bootstrap compiler

The Rust compiler `veyrc` is a temporary Stage0 tool used for bootstrapping and
compatibility tests. It also needs Rust/Cargo and `cc`, and runs on 64-bit Unix
systems (developed on Linux x86_64).

```sh
cargo build --release
./target/release/veyrc run examples/hello.veyr
./target/release/veyrc build examples/shapes.veyr -o shapes
./shapes
cargo test
```

## VS Code extension

[`editors/vscode/`](editors/vscode) contains the VEYR extension for Visual
Studio Code:

- syntax highlighting for `.veyr` files;
- snippets for common declarations and control flow;
- a `.veyr` file icon in light and dark themes;
- `veyr check` errors in the Problems panel on open and save, including errors
  in imported files;
- **VEYR: Check File**, **VEYR: Run File**, and **VEYR: Build File** commands.

The extension looks for `veyr` in this order: the `veyr.executablePath`
setting, `dist/bin/veyr` in the workspace, `~/.local/bin/veyr`, then `PATH`.

Package and install it from a checkout:

```sh
cd editors/vscode
npm test
npx @vscode/vsce package
code --install-extension veyr-0.1.0.vsix
```

More detail is in [`editors/vscode/README.md`](editors/vscode/README.md) and on
the docs page [`getting-started/vscode.md`](website/src/content/docs/getting-started/vscode.md).

## CLI

Published `veyr` commands:

| Command | What it does |
| --- | --- |
| `veyr build <file.veyr> [-o <output>] [--release] [--runtime <path>]` | Compile to a native executable. |
| `veyr run <file.veyr> [--release] [--runtime <path>] [-- args...]` | Compile, run, and pass through the exit code. |
| `veyr check <file.veyr>` | Run the lexer, parser, and type checker only. |
| `veyr version` | Print the version. |
| `veyr help` | Print usage. |

- Without `-o`, `build` writes the executable in the current directory, named
  after the source file (`foo.veyr` becomes `./foo`).
- Arguments after `--` in `run` are passed to the program.
- `--release` (`-O`) is accepted, but optimization is currently a no-op.
- `--runtime <path>` chooses the `runtime.veyr` file. Otherwise the CLI checks
  its install layout (`bin/../lib/veyr/runtime.veyr`,
  `bin/../share/veyr/runtime.veyr`, and common system paths) and local files.
- Builds write to a temporary file next to the destination and rename it on
  success. A failed build creates no output and leaves any previous build
  intact.

The Stage0 `veyrc` supports the same commands, except that it has no
`--runtime` option and links through Cranelift, `cc`, and its embedded C
runtime.

## Language guide

### A first look

```veyr
struct Point {
    x: Float
    y: Float
}

enum Shape {
    Circle(Point, Float)
    Rect(Point, Float, Float)
    Empty
}

fun area(shape: Shape) -> Float {
    match shape {
        Shape.Circle(_, radius) => 3.14159 * radius * radius
        Shape.Rect(_, width, height) => width * height
        Shape.Empty => 0.0
    }
}

fun main() {
    let origin = Point(0.0, 0.0)
    let square = Shape.Rect(origin, 4.0, 5.0)
    println("area: {area(square)}")
}
```

A few conveniences:

- Statements end at a newline, `;`, or `}`, so semicolons are optional.
- `and`, `or`, and `not` are the main logic operators. `&&`, `||`, and `!`
  also work as aliases.
- Any function can be called as a method on its first argument:
  `points.push(...)`, `xs.get(0)`, `s.len()`.
- Strings interpolate `{expr}` for `Int`, `Float`, `Bool`, and `String`.
- `for` walks integer ranges (`start..end`, `start..=end`) and lists.

```veyr
struct Point {
    x: Int
    y: Int
}

group settings {
    let label = "squares"
    var limit = 4
}

fun main() {
    let points: List<Point> = list()
    for i in 0..@settings::limit {
        points.push(Point(i, i * i))
    }
    var total = 0
    for p in points {
        total = total + p.y
    }
    let ok = not (total == 0) and total < 100
    println("{@settings::label}: {total} ok={ok}")
}
```

More complete programs are in [`examples/`](examples).

### Items and types

- **Functions:** `fun name(param: Type, ...) -> ReturnType { ... }`
  - Functions may be declared in any order and may call themselves.
  - `main` takes no parameters and returns `Unit` (the default when no return
    type is written).
  - Parameters cannot be changed.
- **Structs:** `struct Name { field: Type, ... }`
  - Fields may be separated by commas or newlines, with an optional trailing
    comma.
  - Build values with named fields (`Point { x: 1, y: 2 }`), field shorthand
    (`Point { x, y }`), or positional arguments (`Point(1, 2)`).
  - Struct patterns require every field and also support `{ x }` shorthand.
- **Enums:** `enum Name { Variant, Variant(Type, ...), ... }`
  - Variants may have zero or more payload values. Empty enums are allowed.
  - Access variants with a dot: `Shape.Circle(p, r)` or `Color.Red`.
    The old `::` form is rejected with a hint to use `.`.
- **Imports:** `import "relative/path.veyr"` (the semicolon is optional)
  - Loads another file into the same program, relative to the importing file.
  - Each file is loaded once. Dependencies load before their importers, and
    import cycles are rejected.
  - There is no manifest, workspace file, or lockfile: a project is just an
    entry file and the files it imports.
- **Primitive types:** `Int` (signed 64-bit), `Float` (IEEE-754 double),
  `Bool`, `String` (immutable UTF-8 bytes), and `Unit` (`()`).
- **Lists:** `List<T>` is a growable heap list, such as `List<Int>`,
  `List<String>`, `List<List<Int>>`, or `List<Point>`. `List<Unit>` is not
  allowed.
- Structs, enums, and lists live on the heap, so recursive types work.
- Memory is managed for you: the runtime finds unreachable values and frees
  them. There is no manual `free`.

### Variables and statements

- `let x = expr` creates a binding that cannot be assigned. The type is
  inferred from the initializer; an annotation such as `let x: Int = 1` is
  optional.
- `var x = expr` creates a binding that can be assigned.
- `x = expr` changes a mutable local. Struct fields can be assigned when the
  value is reachable from a mutable place: a `var` local or a `var` group
  member (`p.x = 1`, `p.inner.x = 1`, `g.p.x = 1`). Fields reached through a
  `let` binding, a `let` group member, or a temporary are rejected.
- Statements end at a newline, `;`, or the closing `}` of a block, so
  semicolons are optional. A final expression without `;` becomes the block's
  value; a `;` makes it an ordinary statement.
- Long expressions continue on the next line when a line ends with an operator,
  or when the next line starts with a binary operator or `.`.
- Block-like expressions (`if`, `match`, `while`, `for`, `{ ... }`) need no
  trailing separator when used as statements.
- Two ordinary statements on the same line need `;` between them.
- Pattern bindings and parameters cannot be changed, like `let`.
- `for i in start..end { ... }`, `for i in start..=end { ... }`, and
  `for value in list { ... }` visit ranges and lists. Range bounds are `Int`
  and evaluated once; the loop variable is a new immutable binding.
- `return expr`, `break`, and `continue` may also omit `;`.
- Method calls route to functions or builtins with the receiver as the first
  argument: `value.name(args)` means `name(value, args)`. The list shortcuts
  `get`, `set`, and `pop` map to `list_get`, `list_set`, and `list_pop` unless
  a user function with that name exists.

### Groups

A `group` gives related variables one name. Members are declared with `let`
(read-only) or `var` (assignable) and read with the `@` signature:
`@group_name::member_name`. The dotted `group_name.member_name` form also
works.

```veyr
struct Student {
    berat: Int
}

enum Status {
    Active
    Graduated
}

// Top-level group: global, initialized before main in source order.
group siswa {
    let name = "Ada"
    var berat = 40
    var info = Student { berat: 52 }
    var status = Status.Active
}

fun reward(points: Int) {
    @siswa::berat = @siswa::berat + points
}

fun main() {
    reward(5)
    println("{@siswa::name}: {@siswa::berat}")
    println(@siswa::info.berat)

    // Local group: visible from here to the end of the block.
    group round {
        var total = @siswa::berat * 2
        let label = "round"
    }
    @round::total = @round::total + 1
    println("{@round::label}: {@round::total}")

    @siswa::status = Status.Graduated
    println(match @siswa::status {
        Status.Active => "active"
        Status.Graduated => "graduated"
    })
}
```

- **Global groups** are top-level items. They initialize in source order before
  `main` and can be read or changed from any function. Initializers may call
  functions and refer to earlier global groups, but not to the group being
  defined or to groups declared later.
- **Local groups** are statements inside a block. Their members live in the
  function's stack frame, follow normal lexical scoping, and initialize each
  time their declaration runs (for example, on every loop iteration). A local
  group may hide an outer group with the same name in a nested block.
- `let` members cannot be assigned. `var` members can be reassigned, and
  struct fields held in `var` members can be updated
  (`@group::member.field = ...`). Assigning a field inside a `let` member is
  rejected.
- Member types come from the initializer unless annotated (`var count: Int = 0`).
  Members may hold any value type, including structs and enums. `Unit` members
  are not supported.
- Group access has a distinctive `@group::member` form. The dotted
  `group.member` form is also accepted. Fields, enum variants, and methods
  use `.`.
- Group names are unique in their scope and may not collide with variables,
  functions, types, builtins, or primitive type names.
- A group is a namespace, not a value. It cannot be passed, returned, or
  assigned as a whole.
- Global groups use static storage and local groups use stack storage, so
  groups do not add heap allocations.

### Expressions and control flow

- **Literals:** decimal, hex, binary, and octal integers with `_`; floats with
  exponents (`1.5`, `1e3`); strings with escapes (`\n`, `\r`, `\t`, `\\`,
  `\"`, `\'`, `\{`, `\}`); `true`; `false`; `()`.
- **Operator precedence,** highest first:
  1. unary `-`, `not` (`!`)
  2. `*`, `/`, `%`
  3. `+`, `-`
  4. `<`, `<=`, `>`, `>=`
  5. `==`, `!=`
  6. `and` (`&&`), short-circuiting
  7. `or` (`||`), short-circuiting
- `+` joins `String` values into a new string.
- `%` works on `Int` only. Division and remainder by zero stop the program at
  runtime.
- String interpolation formats `Int`, `Float`, `Bool`, and `String` values
  with `{expr}`. Use `{{` and `}}` or `\{` and `\}` for literal braces.
- `if cond { ... } else { ... }` is an expression. An `if` without `else` must
  have type `Unit`.
- `while cond { ... }` and `for` loops support `break` and `continue`.
- `{ let x = 1; x + 1 }` introduces a new scope; shadowing is allowed.
- `return expr` or `return` exits the current function.
- Calls, method calls, field access (`value.field`), positional struct values
  (`Point(1, 2)`), named struct values (`Point { x: 1, y: 2 }`), and enum
  variants (`Shape.Circle(p, r)`, `Color.Red`) are expressions.
- Group members use `@group::member` (or `group.member`); fields, enum
  variants, and methods use `.`.

### Pattern matching

```veyr
match value {
    Enum.Variant(binding) if guard => result
    Struct { field: 0, other } => result
    "literal" => result
    42 => result
    _ => result
}
```

- Patterns include `_`, identifier bindings, integer/float/string/bool
  literals, negative number literals, `()`, enum variants, and structs.
  Struct patterns require every field and support `{ x }` shorthand.
- Arms may be separated by commas or newlines. The comma after the last arm is
  optional, and block-like arm bodies (`{ ... }`, `if`, `match`, `while`,
  `for`) need no comma.
- Arms may have guards (`if expr`). Bindings from the pattern are visible in
  the guard and the result.
- The compiler checks that matches cover every value. Guards do not count
  toward coverage. A missing case is a compile error that names the missing
  enum variants or `Bool` values when possible.
- Or-patterns, rest patterns (`..`), and range patterns are not supported yet.
- Enum patterns and values use `.`, as in `Shape.Circle(r)`.

### Builtins

| Builtin | Signature | Notes |
| --- | --- | --- |
| `print(x)` | `Int`/`Float`/`Bool`/`String` -> `Unit` | Writes without a newline |
| `println(x)` | same -> `Unit` | Writes with a newline |
| `len(s)` | `String` or `List<T>` -> `Int` | Byte length for strings, item count for lists |
| `to_string(x)` | `Int`/`Float`/`Bool`/`String` -> `String` | Floats use `%.15g` |
| `panic(message)` | `String` -> `Never` | Prints `panic: ...` to stderr and aborts |
| `assert(condition)` | `Bool` -> `Unit` | Prints `assertion failed` and aborts when false |
| `read_file(path)` | `String` -> `String` | Reads the whole file; panics on I/O errors or NUL bytes |
| `write_file(path, contents)` | `(String, String)` -> `Unit` | Writes bytes; panics on open or write errors |
| `arg_count()` | `() -> Int` | Number of program arguments, excluding the program name |
| `arg(index)` | `Int` -> `String` | Program argument; panics when out of range |
| `byte_at(s, index)` | `(String, Int)` -> `Int` | Byte value `0..255`; panics when out of range |
| `slice(s, start, end)` | `(String, Int, Int)` -> `String` | New string with bytes `[start, end)`; panics out of bounds |
| `byte_to_string(value)` | `Int` -> `String` | One-byte string (`1..255`); panics on `0` or out of range |
| `list()` | `() -> List<T>` | Empty list; needs a `List<T>` annotation or expected type |
| `push(list, value)` | `(List<T>, T)` -> `Unit` | Appends in place |
| `list_get(list, index)` | `(List<T>, Int)` -> `T` | Panics when out of range |
| `list_set(list, index, value)` | `(List<T>, Int, T)` -> `Unit` | Panics when out of range |
| `list_pop(list)` | `List<T>` -> `T` | Removes and returns the last item; panics when empty |
| `join(list)` | `List<String>` -> `String` | Joins all items into one string |
| `to_float(value)` | `Int` -> `Float` | Converts an integer to a float |

Every builtin can also be called with method syntax when its first argument
is the receiver: `xs.push(1)`, `xs.get(0)`, `s.len()`, `n.to_string()`.

Builtin names and primitive type names are reserved. They cannot be used for
functions, variables, parameters, or pattern bindings. Function names cannot
collide with type names.

### Comments and full grammar

Comments are `// line` and nested `/* block */`.

<details>
<summary>Full grammar</summary>

```
program     := item*
item        := function | struct | enum | group | import
import      := "import" string (";" | NEWLINE)
function    := "fun" ident "(" params? ")" ("->" type)? block
params      := param (("," | NEWLINE) param)* ("," | NEWLINE)?
param       := ident ":" type
type        := ident ("<" type ("," type)* ","? ">")? | "(" ")"
struct      := "struct" ident "{" (field (("," | NEWLINE) field)* ("," | NEWLINE)?)? "}"
field       := ident ":" type
enum        := "enum" ident "{" (variant (("," | NEWLINE) variant)* ("," | NEWLINE)?)? "}"
variant     := ident ("(" (type (("," | NEWLINE) type)* ("," | NEWLINE)?)? ")")?
group       := "group" ident "{" member* "}"
member      := ("let" | "var") ident (":" type)? "=" expr stmt_end
block       := "{" statement* tail? "}"
statement   := let | var | group | assignment | expr_stmt | block_expr
let         := "let" ident (":" type)? "=" expr stmt_end
var         := "var" ident (":" type)? "=" expr stmt_end
assignment  := expr "=" expr stmt_end
expr_stmt   := expr (";" | NEWLINE)
stmt_end    := ";" | NEWLINE | "}" | EOF
block_expr  := block | "if" ... | "while" ... | "for" ... | "match" ...
for         := "for" ident "in" expr ((".." | "..=") expr)? block
expr        := unary (binop unary)*
unary       := ("-" | "not" | "!") unary | postfix
postfix     := primary ("(" args? ")" | "." ident ("(" args? ")")?)*
primary     := literal | interpolated_string | ident
             | ident "(" args? ")"
             | ident "{" field_inits "}"
             | "@" ident "::" ident
             | "(" expr ")" | "(" ")"
             | block | "if" ... | "while" ... | "for" ...
             | "match" ... | "return" expr? | "break" | "continue"
match       := "match" expr "{" arm* "}"
arm         := pattern ("if" expr)? "=>" expr ("," | NEWLINE | block_end)?
pattern     := "_" | ident | literal | "-" number | "()"
             | ident "." ident ("(" patterns? ")")?
             | ident "{" (pattern_field (("," | NEWLINE) pattern_field)*)? "}"
pattern_field := ident (":" pattern)?
interpolated_string := string with "{" expr "}" parts, "{{"/"}}" literal braces
```

`and`, `or`, and `not` are the main logic spellings; `&&`, `||`, and `!`
remain aliases. Statements end at a newline, `;`, or `}`. Newlines and commas
separate fields, variants, parameters, arguments, and match arms in the places
shown. Inside `(...)` or after a binary operator, a newline continues the
expression; a line starting with a binary operator or `.` also continues it.
Functions are always declared with `fun`.

Struct values accept named fields with shorthand (`Point { x, y }` is
`Point { x: x, y: y }`) or positional construction (`Point(1, 2)`) in field
order. Group members use `@group::member` (with `group.member` also accepted);
fields, enum variants, and methods use `.`. Enum paths such as `Shape::Circle`
are rejected with a hint to use `.`.

</details>

## Status and deviations

VEYR is self-hosted and publishable for the implemented scope. It covers
Phase 1 and the structs, enums, and pattern matching from Phase 2. It is not a
complete implementation of the v0.2 PRD.

### What works

- Lexer, parser with recovery, AST, type checker, and typed high-level IR.
- Primitive types, variables, functions, recursion, `if`/`else`, `while`,
  `for` over ranges and lists, `break`, `continue`, and `return`.
- Optional semicolons and newline-based statements.
- `and`/`or`/`not` as primary logic operators, with `&&`/`||`/`!` as aliases.
- String interpolation with `{expr}` for `Int`, `Float`, `Bool`, and `String`.
- Method-call syntax `value.fn(args)`, which calls `fn(value, args)`. List
  shortcuts `get`/`set`/`pop` map to `list_get`/`list_set`/`list_pop` unless a
  user function has that short name.
- Named groups with global and local scope. Members are accessed as
  `@name::member` (or `name.member`); `var` members can be reassigned, and
  struct fields inside them can be read or updated. Enum `::` paths are
  rejected with a hint to use `.`.
- Structs and enums, including recursive and empty enums, payload variants,
  named struct literals, field shorthand, and positional construction.
- Pattern matching with bindings, literals, guards, and coverage checking.
  Arms may be separated by commas or newlines.
- Helpful errors for common Rust habits: `let mut` suggests `var`; same-line
  statements without `;` explain newline or `;` termination; enum `::` points
  to dot syntax.
- Native code generation: the VEYR-written x86_64 backend emits GNU Intel
  assembly and the VEYR assembler writes a static executable directly. The
  Stage0 bootstrap uses Cranelift.
- Multi-file builds without manifests: imports resolve relative to the
  importing file, load each file once, load dependencies first, and reject
  cycles. Errors point to the file and line that caused them.
- Growable lists with `list`, `push`, `list_get`, `list_set`, `list_pop`,
  `join`, and `len`, plus method calls and `for value in list`.
- Automatic memory management: both runtimes use a tracing collector that
  reclaims strings, structs, enums, lists, and file contents, including
  reference cycles. The VEYR runtime uses size-class free bins for fast reuse.
- Self-hosted VEYR toolchain under `selfhost/`: front end, x86_64 backend,
  assembler, runtime, and CLI. Stage1 builds Stage2, and Stage2 builds Stage3
  with identical output.
- Examples, unit tests, and end-to-end CLI tests.

### Gaps and differences from the PRD

- **Function keyword:** functions use `fun` instead of the PRD's `fn`. This is
  deliberate; `fn` and `func` are rejected with a hint.
- **Backends:** the published toolchain uses the VEYR-written x86_64 backend
  and assembler, with no LLVM, Cranelift, C compiler, or linker dependency.
  The temporary Stage0 `veyrc` still uses Cranelift 0.137 and links with `cc`
  and `runtime.c`; it is not shipped.
- **Memory management:** both runtimes use a conservative mark-sweep collector
  that works without annotations and collects cycles. The VEYR runtime is
  self-contained and makes raw Linux syscalls. A more precise collector
  remains a possible future improvement.
- **Optimization:** `-O` and `--release` are accepted, but the VEYR backend
  does not optimize yet.
- **Unsupported language features:** generics beyond `List<T>`, traits,
  methods declared inside types, closures and function values, arrays/slices,
  tuples beyond `Unit`, broader type inference, maps, `Option`/`Result`,
  `for` step syntax, and reverse ranges. Method-call syntax itself works for
  ordinary functions.
- **Unsupported tooling and systems:** compiler directives (`#`), concurrency
  and threads, a profiler, formatting, LSP, and package tooling. Enum `::`
  paths such as `Shape::Circle` are rejected with a hint to use `.`; `#` is a
  lexical error. The PRD Mark System is not implemented, but `@` itself is
  part of VEYR for group member access (`@group::member`).
- **Mutation:** `var` locals and `var` group members can be reassigned, and
  fields can be assigned through mutable places (`p.x = ...`, `p.inner.x = ...`,
  `g.p.x = ...`). Assigning through a `let` binding, a `let` group member, or a
  temporary is rejected. Groups are not values.
- **Group initialization:** global groups initialize from top to bottom before
  `main`; an initializer may only refer to earlier global groups. Local group
  initializers run each time their declaration is reached and cannot refer to
  other members of the same group.
- **Equality:** `==` and `!=` work on primitives and `Unit`; structs and enums
  do not support equality comparison.
- **Numbers:** there are no implicit numeric conversions. Integer arithmetic
  wraps, except that division traps. `INT64_MIN / -1` and division by zero are
  not clean language-level panics.
- **Platforms:** 64-bit hosts only; developed and tested on Linux x86_64.
- **Strings:** UTF-8 text. `len` counts bytes, and there is no string indexing
  syntax. Use `byte_at`, `slice`, `byte_to_string`, and `{expr}` interpolation
  for `Int`, `Float`, `Bool`, and `String` values. NUL bytes are rejected in
  string literals, and `read_file` rejects files containing NUL bytes.
- **Unit:** `Unit` parameters are rejected. `Unit` values have no runtime
  representation.

## How the toolchain works

The published `veyr` toolchain is written in VEYR. The Rust `veyrc` compiler
and C runtime exist only as a temporary Stage0 bootstrap and development
reference; they are not part of the shipped toolchain.

### Self-hosted source tree

| Path | Contents |
| --- | --- |
| `selfhost/token.veyr` | Token kinds, token values, and payload accessors |
| `selfhost/lexer.veyr` | Lexer |
| `selfhost/ast.veyr` | Syntax tree model |
| `selfhost/parser.veyr` | Recursive-descent parser |
| `selfhost/diag.veyr` | Error rendering with source locations |
| `selfhost/modules.veyr` | Import resolution |
| `selfhost/types.veyr` | Shared type representation |
| `selfhost/hir.veyr` | Typed high-level IR |
| `selfhost/sema.veyr` | Names, types, coverage checking, and typed IR lowering |
| `selfhost/asm.veyr` | x86_64 GNU Intel assembly backend |
| `selfhost/assembler.veyr` | Two-pass assembler and static ELF writer |
| `selfhost/runtime.veyr` | Runtime: Linux syscalls, strings, lists, GC, formatting, I/O |
| `selfhost/veyr_cli.veyr` | CLI application |
| `selfhost/native_main.veyr`, `selfhost/asm_main.veyr` | Bootstrap drivers for the assembly emitter and assembler |
| `selfhost/*_main.veyr` | Stage0-built front-end drivers used by compatibility tests |
| `scripts/bootstrap-selfhost.sh` | Reproducible bootstrap to `dist/bin/veyr` and `dist/lib/veyr/runtime.veyr` |

Bootstrap from source (one-time, uses Stage0 and `cc`):

```sh
sh scripts/bootstrap-selfhost.sh
./dist/bin/veyr build examples/hello.veyr -o hello
./hello
```

The bootstrap script builds `veyr-native` with Stage0, uses it and `cc` to
bootstrap the VEYR `veyr-asm`, then builds the CLI with `veyr-native` and
`veyr-asm`. From there, `veyr` builds itself: Stage1 builds Stage2, and Stage2
builds Stage3 with identical bytes. User builds through `veyr` invoke only the
VEYR backend, assembler, and raw syscalls; no C compiler or linker is used.

`compiler/tests/cli.rs` builds the self-hosted CLI and checks parity with
Stage0, runtime features, file I/O and arguments, panics and bounds,
diagnostics and imports, atomic builds, installed runtime discovery, GC cycle
collection, and the Stage2/Stage3 fixed point. See
[`docs/selfhost-spec.md`](docs/selfhost-spec.md) for details.

### Pipeline

Published `veyr` toolchain:

```
source
  -> lexer        (selfhost/lexer.veyr: tokens and errors)
  -> parser       (selfhost/parser.veyr: syntax tree and errors)
  -> sema         (selfhost/sema.veyr: type checking, coverage, typed IR)
  -> asm          (selfhost/asm.veyr: x86_64 GNU Intel assembly)
  -> assembler    (selfhost/assembler.veyr: static ELF x86_64)
  -> executable   (uses selfhost/runtime.veyr and raw syscalls)
```

Stage0 bootstrap and development pipeline (not shipped):

```
source
  -> Rust lexer, parser, and type checker -> typed IR
  -> codegen (Cranelift 0.137)
  -> cc + embedded runtime.c
  -> executable
```

<details>
<summary>Stage0 source files</summary>

| File | Responsibility |
| --- | --- |
| `compiler/src/diag.rs` | Source spans, errors, and location rendering |
| `compiler/src/lexer.rs` | Tokenization |
| `compiler/src/parser.rs` | Parsing and error recovery |
| `compiler/src/loader.rs` | Multi-file import loading |
| `compiler/src/ast.rs` | Syntax tree |
| `compiler/src/hir.rs` | Typed high-level IR |
| `compiler/src/sema.rs` | Names, types, coverage checking, and lowering |
| `compiler/src/codegen.rs` | Cranelift lowering and object emission |
| `compiler/src/runtime.c` | Embedded C runtime |
| `compiler/src/lib.rs` | Compiler pipeline API |
| `compiler/src/main.rs` | `veyrc` driver, temporary files, linking, and CLI |

</details>

### Runtime layout

- Each struct field takes one 8-byte slot at `index * 8`.
- An enum value has an `i64` variant tag at offset 0 and payload slots starting
  at `8 + index * 8`.
- A list handle stores `len`, `cap`, and a pointer to a GC-managed buffer of
  8-byte slots. `Bool` values are widened and `Float` values are stored as
  bits in a slot.
- `Bool` values are one byte (`0` or `1`). Strings, lists, and aggregates are
  pointers.
- Self-hosted heap strings have an 8-byte length header before the bytes and a
  trailing NUL; `__veyr_addr_of` returns the data pointer. Stage0 strings are
  NUL-terminated bytes.
- Locals live in function stack slots, which keeps mutation and loops simple
  and allows conservative stack scanning.

## Testing

Run all tests with:

```sh
cargo test
```

This runs:

- 39 unit tests for the lexer, parser, diagnostics, and semantic analysis;
- 50 end-to-end CLI tests for Stage0 and the VEYR self-hosted front end,
  backend, runtime, assembler, and CLI, covering examples parity, imports,
  diagnostics, automatic GC and cycle collection, file I/O and arguments,
  panics and bounds, atomic builds, installed runtime discovery, usage errors,
  and the identical Stage2/Stage3 output.

The VS Code extension has its own tests:

```sh
cd editors/vscode
npm test
```

The docs site in [`website/`](website) is built with Astro and checked with:

```sh
cd website
npm run build
```

The website deploys to GitHub Pages at
<https://veyr-programming-languange.github.io/veyr/> through
[`.github/workflows/pages.yml`](.github/workflows/pages.yml). It is served from
the `/veyr` base path. For a custom domain at the root, build with
`PUBLIC_BASE_PATH=/` and `PUBLIC_SITE_URL=https://your.domain`.

## Documentation

- [VEYR docs website](https://veyr-programming-languange.github.io/veyr/):
  installation, language guide, CLI, architecture, and status.
- [`website/src/content/docs/`](website/src/content/docs): user documentation
  source for the docs site.
- [`docs/selfhost-spec.md`](docs/selfhost-spec.md): self-hosting spec and
  bootstrap details.
- [`examples/`](examples): runnable example programs.
- [`editors/vscode/README.md`](editors/vscode/README.md): VS Code extension
  guide.

## License

MIT — see [`LICENSE`](LICENSE).
