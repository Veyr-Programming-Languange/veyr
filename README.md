# VEYR Programming Language — Self-Hosted Native Toolchain

A native implementation of the VEYR language described in the v0.2 PRD
draft. It implements the Phase 1 core language and the structs/enums/
pattern-matching portion of Phase 2.

The compiler, x86_64 backend, ELF assembler, runtime, and CLI are written in
VEYR under `selfhost/`. The VEYR CLI bootstraps to a byte-identical Stage2/
Stage3 fixed point; the Rust `veyrc` and C runtime are retained only as a
temporary Stage0 bootstrap and compatibility reference.

> **Status:** self-hosted, publishable native toolchain for the implemented
> language scope, not a complete implementation of the PRD. See
> [Status and deviations](#status-and-deviations) for exact scope and gaps.

## Quick start

### Install the published toolchain (Linux x86_64)

```sh
curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh
veyr version
```

The installer puts `veyr` in `~/.local/bin` with its runtime source in
`~/.local/lib/veyr/runtime.veyr`, and adds `~/.local/bin` to your shell setup
if needed. It downloads the latest published release when one is available;
if no release is published yet, it builds from source instead (needing
Rust/Cargo and `cc`).

The VEYR CLI emits static Linux x86_64 executables directly; building user
programs needs no C compiler, linker, or libc. The CLI finds `runtime.veyr`
from the installed layout or an explicit `--runtime <path>`.

### Build the published VEYR toolchain from source (self-hosted)

Building the toolchain from source uses Rust/Cargo (tested with 1.99) and a C
compiler (`cc`, override with `VEYR_CC=/path/to/cc`) only for the bootstrap
steps. The resulting `dist/` tree needs none of them:

```sh
sh scripts/bootstrap-selfhost.sh
./dist/bin/veyr version
./dist/bin/veyr run examples/hello.veyr
./dist/bin/veyr build examples/shapes.veyr -o shapes
./shapes
cargo test
```

`scripts/bootstrap-selfhost.sh` bootstraps the VEYR assembler and CLI from
Stage0 and installs:

```
dist/bin/veyr                 # VEYR-written CLI/compiler/assembler (static ELF)
dist/lib/veyr/runtime.veyr    # VEYR runtime source, discovered automatically
dist/LICENSE                  # MIT license
```

### Stage0 development quick start

Requirements: Rust (tested with 1.99), a C compiler available as `cc`
(override with `VEYR_CC=/path/to/cc`), and a 64-bit Unix-like host
(developed on Linux x86_64).

```sh
cargo build --release
./target/release/veyrc run examples/hello.veyr
./target/release/veyrc build examples/shapes.veyr -o shapes
./shapes
cargo test
```

### CLI

The published `veyr` CLI (written in VEYR):

```
veyr build <file.veyr> [-o <output>] [--release] [--runtime <path>]
veyr run <file.veyr> [--release] [--runtime <path>] [-- args...]
veyr check <file.veyr>
veyr version
veyr help
```

- `build` emits a native executable. Without `-o`, the output is placed in
  the current directory and named after the source file stem
  (`foo.veyr` -> `./foo`).
- `--release` (`-O`) is accepted; optimization is currently a no-op.
- `run` compiles to a temporary executable, runs it, and forwards its exit
  code. Arguments after `--` are passed to the compiled program.
- `check` runs the front end (lex, parse, type-check) only.
- `--runtime <path>` selects `runtime.veyr`; otherwise the CLI checks its
  install layout (`bin/../lib/veyr/runtime.veyr`,
  `bin/../share/veyr/runtime.veyr`, and common system paths) or local files.
- Builds are written to a temporary file beside the destination and atomically
  renamed on success. A failed build creates no output and leaves any
  previously built output untouched.

The Stage0 `veyrc` development compiler exposes the same commands except it
has no `--runtime` option and links via Cranelift/C and `cc`.

## VS Code extension

`editors/vscode/` contains the VEYR extension for Visual Studio Code: syntax
highlighting, snippets, a `.veyr` file icon, `veyr check` diagnostics, and
Check/Run/Build commands. It finds `veyr` on `PATH`, in `~/.local/bin`, in the
workspace's `dist/bin`, or through the `veyr.executablePath` setting.

Package and install it from a checkout:

```sh
cd editors/vscode
npm test
npx @vscode/vsce package
code --install-extension veyr-0.1.0.vsix
```

## Language tour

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

Readable surface syntax at a glance:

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
    for i in 0..settings.limit {
        points.push(Point(i, i * i))
    }
    var total = 0
    for p in points {
        total = total + p.y
    }
    let ok = not (total == 0) and total < 100
    println("{settings.label}: {total} ok={ok}")
}
```

- Statements end at a newline, `;`, or `}`, so semicolons are optional.
- `and`, `or`, and `not` are the primary logic spellings; `&&`, `||`, and
  `!` remain aliases.
- Any function can be called as a method on its first argument:
  `points.push(...)`, `xs.get(0)`, `s.len()`.
- Strings interpolate `{expr}` for `Int`, `Float`, `Bool`, and `String`.
- `for` loops walk integer ranges (`start..end`, `start..=end`) and lists.
- Struct values use `Point { x: 1, y: 2 }`, shorthand `Point { x, y }`, or
  positional `Point(1, 2)`.

More complete programs are in [`examples/`](examples).

### Items and types

- `fun name(param: Type, ...) -> ReturnType { ... }`
  - Functions may be declared in any order and may be recursive.
  - `main` must take no parameters and return `Unit` (the default when no
    return type is written).
  - Parameters are immutable.
- `struct Name { field: Type, ... }`
  - Named fields separated by commas or newlines, with optional trailing
    comma. Build with named fields `Point { x: 1, y: 2 }`, shorthand
    `Point { x, y }`, or positional `Point(1, 2)` in declaration order.
    Struct patterns require every field and support `{ x }` shorthand too.
- `enum Name { Variant, Variant(Type, ...), ... }`
  - Variants are separated by commas or newlines and may have zero or more
    positional payload fields. Empty enums are allowed. Access variants with
    a dot: `Shape.Circle(p, r)` or `Color.Red`. The old `::` spelling is
    rejected with a migration hint.
- `import "relative/path.veyr"` (semicolon optional)
  - Loads another source file into the same program. Paths are relative to
    the importing file. There is no manifest, workspace file, or lockfile:
    a project is just an entry file and the files it imports.
  - Each file is loaded once, dependencies are ordered before their
    importers, and import cycles are rejected.
- Primitive types: `Int` (signed 64-bit), `Float` (IEEE-754 f64), `Bool`,
  `String` (immutable NUL-terminated UTF-8 bytes), `Unit` (`()`).
- `List<T>` is a growable heap list: `List<Int>`, `List<String>`,
  `List<List<Int>>`, `List<Point>`, and so on. `List<Unit>` is rejected.
- Aggregate values (structs, enums, lists) are heap-allocated and represented
  by pointers. Recursive types are therefore supported.
- Memory is automatic: the runtime traces reachable heap values and reclaims
  the rest, so programs never free memory by hand (see
  [Status and deviations](#status-and-deviations)).

### Variables and statements

- `let x = expr` — immutable binding. Local types are inferred from the
  initializer; an explicit annotation (`let x: Int = 1`) is optional.
- `var x = expr` — mutable binding (only `var` bindings may be assigned).
- `x = expr` — assignment to a mutable local. Fields of a struct can be
  assigned when the root place is mutable: a `var` local or a `var` group
  member (`p.x = 1`, `p.inner.x = 1`, `g.p.x = 1`). Fields reached through
  a `let` binding, a `let` group member, or a temporary are rejected.
- Statements end at a newline, `;`, or the closing `}` of their block;
  semicolons are optional. A final expression without a trailing `;` is the
  block's value; `;` turns it into a statement. Long expressions continue
  across lines when a line ends with an operator or the next line starts with
  a binary operator or `.`.
- Block-like expressions (`if`, `match`, `while`, `for`, `{ ... }`) need no
  trailing separator when used as statements.
- Two ordinary statements on the same line need `;` between them.
- Parameters and pattern bindings are immutable like `let`.
- `for i in start..end { ... }`, `for i in start..=end { ... }`, and
  `for value in list { ... }` visit ranges and lists. Range bounds are `Int`
  and evaluated once; the loop variable is a new immutable binding.
- `return expr`, `break`, and `continue` may omit `;` too.
- Method calls dispatch to functions or builtins with the receiver prepended:
  `value.name(args)` means `name(value, args)`. List shortcuts `get`, `set`,
  and `pop` resolve to `list_get`, `list_set`, and `list_pop` unless a user
  function with that name exists.

### Groups

A `group` collects related variables under one name. Members are declared
with `let` (read-only) or `var` (assignable), and are accessed with a dot:
`group_name.member_name`. The older `@` and `::` spellings are rejected with
a migration hint to use the dot.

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
    siswa.berat = siswa.berat + points
}

fun main() {
    reward(5)
    println("{siswa.name}: {siswa.berat}")
    println(siswa.info.berat)

    // Local group: visible from its declaration to the end of the block.
    group round {
        var total = siswa.berat * 2
        let label = "round"
    }
    round.total = round.total + 1
    println("{round.label}: {round.total}")

    siswa.status = Status.Graduated
    println(match siswa.status {
        Status.Active => "active"
        Status.Graduated => "graduated"
    })
}
```

- **Global groups** are top-level items. They are initialized in source order
  before `main`, and can be read or modified from any function. Initializers
  may call functions and refer to earlier global groups, but not to the group
  being defined or to groups declared later.
- **Local groups** are statements inside a block. Their members live in the
  function's stack frame, the group is scoped lexically like a local variable,
  and its initializers run each time the declaration executes (for example on
  every loop iteration). A local group may shadow an outer group with the same
  name in a nested block.
- `let` members cannot be assigned; `var` members can be reassigned
  (`group.member = expr;`), and fields of struct values held in `var`
  members can be updated (`group.member.field = expr;`). Assigning a field
  inside a `let` group member is rejected. Groups themselves are not
  first-class values.
- Member types are inferred from the initializer unless annotated
  (`var count: Int = 0;`). Members may hold any value type, including
  structs and enums (`var info = Student { ... }; var status = Status.Active;`).
  Struct fields can be read with `group.member.field`, and enum members can
  be matched. `Unit` members are not supported.
- Group access uses the same dot as fields and enum variants:
  `group.member`. Both `@` and `::` are rejected with hints.
- Group names must be unique in their scope and may not collide with
  variables, functions, types, builtins, or primitive type names. A group is
  a namespace, not a first-class value: it cannot be passed, returned, or
  assigned as a whole.
- Groups use static storage (global) or stack storage (local), so they do not
  add heap allocations.

### Expressions and control flow

- Literals: decimal/hex/binary/octal integers with `_`, floats with
  exponents (`1.5`, `1e3`), strings with escapes
  (`\n \r \t \\ \" \' \{ \}`), `true`, `false`, `()`.
- Operators, highest to lowest precedence:
  1. unary `-`, `not` (`!`)
  2. `*`, `/`, `%`
  3. `+`, `-`
  4. `<`, `<=`, `>`, `>=`
  5. `==`, `!=`
  6. `and` (`&&`, short-circuit)
  7. `or` (`||`, short-circuit)
- `+` on `String` concatenates (allocating a new string).
- `%` is defined for `Int` only. `/` and `%` by zero are runtime traps.
- String interpolation: `"value: {x}"` formats `Int`, `Float`, `Bool`, and
  `String` via `to_string` and lowers to `+`/`to_string` with no extra
  runtime machinery. Literal braces use `{{` / `}}` or `\{` / `\}`.
- `if cond { ... } else { ... }` is an expression. An `if` without `else`
  must have type `Unit`.
- `while cond { ... }` and `for` loops, with `break` and `continue`.
- `{ let x = 1; x + 1 }` blocks introduce a new scope. Shadowing is allowed.
- `return expr` / `return` exits the current function.
- Calls, method calls (`xs.push(1)`, `p.shifted(4)`), field access
  (`value.field`), positional struct construction (`Point(1, 2)`), named
  struct literals (`Point { x: 1, y: 2 }`), enum variants
  (`Shape.Circle(p, r)` or `Color.Red`).
- Groups, fields, enum variants, and methods all use one dot `.`.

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

- Patterns: wildcard `_`, identifier bindings, integer/float/string/bool
  literals, negative number literals, `()`, enum variant patterns, and
  struct patterns (all fields required, shorthand `{ x }` binds field `x`).
- Arms may be separated by commas or newlines; the comma after the final arm
  is optional and block-like arm bodies (`{ ... }`, `if`, `match`, `while`,
  `for`) need no comma.
- Arms may have guards (`if expr`); bindings from the pattern are in scope.
- Matching is checked for exhaustiveness using a pattern-matrix
  usefulness algorithm. Guards do not contribute to exhaustiveness.
  Non-exhaustive matches are compile errors that name missing enum
  variants or bool values when possible.
- No or-patterns, rest patterns (`..`), or range patterns in patterns yet.
- Enum patterns and values use `.`, for example `Shape.Circle(r)`.

### Builtins

| Builtin | Signature | Notes |
| --- | --- | --- |
| `print(x)` | `Int`/`Float`/`Bool`/`String` -> `Unit` | Writes without newline |
| `println(x)` | same -> `Unit` | Writes with newline |
| `len(s)` | `String` -> `Int` | Byte length |
| `to_string(x)` | `Int`/`Float`/`Bool`/`String` -> `String` | Floats use `%.15g` |
| `panic(message)` | `String` -> `Never` | Prints `panic: ...` to stderr and aborts |
| `assert(condition)` | `Bool` -> `Unit` | Prints `assertion failed` and aborts if false |
| `read_file(path)` | `String` -> `String` | Reads the whole file; panics on I/O errors or NUL bytes |
| `write_file(path, contents)` | `(String, String)` -> `Unit` | Writes bytes; panics on open/write errors |
| `arg_count()` | `() -> Int` | Number of program arguments (excluding program name) |
| `arg(index)` | `Int` -> `String` | Program argument; panics if index is out of range |
| `byte_at(s, index)` | `(String, Int)` -> `Int` | Byte value `0..255`; panics if index is out of range |
| `slice(s, start, end)` | `(String, Int, Int)` -> `String` | Fresh string with bytes `[start, end)`; panics if out of bounds |
| `byte_to_string(value)` | `Int` -> `String` | One-byte string (`1..255`); panics on `0` or out of range |
| `list()` | `() -> List<T>` | Empty list; needs a `List<T>` type annotation or expected type |
| `push(list, value)` | `(List<T>, T)` -> `Unit` | Appends; the list handle is mutated in place |
| `list_get(list, index)` | `(List<T>, Int)` -> `T` | Panics if index is out of range |
| `list_set(list, index, value)` | `(List<T>, Int, T)` -> `Unit` | Panics if index is out of range |
| `list_pop(list)` | `List<T>` -> `T` | Removes and returns the last element; panics when empty |
| `join(list)` | `List<String>` -> `String` | Concatenates all elements into one string |
| `to_float(value)` | `Int` -> `Float` | Converts an integer to a float |

`len` accepts a `String` or a `List<T>`. Every builtin can also be called
with method syntax when its first argument is the receiver: `xs.push(1)`,
`xs.get(0)`, `s.len()`, `n.to_string()`. The short `get` / `set` / `pop`
method names map to `list_get` / `list_set` / `list_pop` unless a user
function has that short name.

Builtin names and primitive type names are reserved and cannot be used for
functions, variables, parameters, or pattern bindings. Function names
cannot collide with type names.

### Grammar summary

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
expr        := unary (binop unary)*        (standard precedence)
unary       := ("-" | "not" | "!") unary | postfix
postfix     := primary ("(" args? ")" | "." ident ("(" args? ")")?)*
primary     := literal | interpolated_string | ident
             | ident "(" args? ")"        (positional struct or call)
             | ident "{" field_inits "}" | "(" ")"
             | "(" expr ")" | block | "if" ... | "while" ... | "for" ...
             | "match" ... | "return" expr? | "break" | "continue"
match       := "match" expr "{" arm* "}"
arm         := pattern ("if" expr)? "=>" expr ("," | NEWLINE | block_end)?
pattern     := "_" | ident | literal | "-" number | "()"
             | ident "." ident ("(" patterns? ")")?
             | ident "{" (pattern_field (("," | NEWLINE) pattern_field)*)? "}"
pattern_field := ident (":" pattern)?
interpolated_string := string with "{" expr "}" parts, "{{"/"}}" literal braces
```

`and`, `or`, and `not` are the primary spellings for `&&`, `||`, and `!`
(which remain aliases). Statements end at a newline, `;`, or `}`; newlines
and commas separate fields, variants, parameters, arguments, and match arms
interchangeably in the places shown. Inside `(...)` or after a binary
operator a newline continues the expression; a line starting with a binary
operator or `.` also continues it. Functions are always declared with `fun`.

Struct values accept named fields with field shorthand (`Point { x, y }` is
`Point { x: x, y: y }`), or positional construction (`Point(1, 2)`) in field
order. Groups, fields, enum variants, and methods all use `.`; the old `@`
and `::` syntax is rejected with a migration hint.

Comments are `// line` and nested `/* block */`.

## Status and deviations

Implemented (Phase 1 + part of Phase 2):

- Lexer, recursive-descent/Pratt parser, AST, typed HIR.
- Primitive types, variables, functions, recursion, `if`/`else`, `while`,
  `for` ranges and lists, `break`/`continue`/`return`.
- Readable surface syntax: statements end at newlines with optional
  semicolons; `and`/`or`/`not` are primary with `&&`/`||`/`!` as aliases;
  strings interpolate `{expr}` for `Int`, `Float`, `Bool`, and `String`;
  method call syntax `value.fn(args)` dispatches to `fn(value, args)`; list
  shortcuts `get`/`set`/`pop` map to `list_get`/`list_set`/`list_pop` unless
  a user function uses that short name.
- Named groups (`group name { let x = ...; var y = ... }`) with global
  scope (initialized before `main`) and local lexical scope; members are
  accessed through `name.member` and `var` members can be reassigned.
  Members may hold struct or enum values, and struct fields can be read with
  `name.member.field`. The old `@` and `::` forms are rejected with migration
  hints.
- Structs, enums (including recursive and empty enums), tuple-like payloads;
  named struct literals with field shorthand (`Point { x, y }`) and
  positional construction (`Point(1, 2)`).
- Pattern matching with bindings, literals, guards, and exhaustiveness
  checking; arms separate with commas or newlines.
- Diagnostic hints for common Rust habits (`let mut` suggests `var`;
  same-line statements without `;` explain newline or `;` termination;
  `@`/`::` point to dot syntax).
- Native code generation: the VEYR-written x86_64 backend emits GNU Intel
  assembly and the VEYR assembler writes a static ELF directly; the Stage0
  bootstrap uses Cranelift.
- Manifestless multi-file builds: `import "path.veyr";` resolves relative to
  the importing file, loads each file once (dependencies first), and rejects
  cycles. Diagnostics point at the file and line that caused them.
- Growable `List<T>` values with `list`, `push`, `list_get`, `list_set`,
  `list_pop`, `join`, and `len`, plus method-call forms and `for value in
  list` loops.
- Automatic memory management: both runtimes use a conservative mark-sweep
  tracing collector, so heap values (strings, structs, enums, lists, file
  contents) are reclaimed without user annotations and reference cycles are
  collected. The VEYR runtime uses segregated size-class free bins for fast
  reuse.
- VEYR-written self-hosted toolchain (`selfhost/`): frontend, x86_64 backend,
  ELF assembler, runtime, and CLI (`build`, `run`, `check`, `--release`,
  `--runtime`, `version`, `help`); Stage1 builds a byte-identical Stage2/
  Stage3 fixed point.
- CLI (`build`, `run`, `check`, `--release`, `version`, `help`), examples,
  unit and end-to-end tests.

Not implemented / deviations from the PRD:

- **Function keyword:** function declarations use `fun` instead of the PRD's
  `fn` (a deliberate simplification; `fn` and `func` are rejected with a hint).
- **Backends:** the published `veyr` toolchain uses the VEYR-written x86_64
  backend and ELF assembler with no LLVM, Cranelift, C compiler, or linker
  dependency. The temporary Stage0 `veyrc` still uses Cranelift 0.137 and
  links with the system C compiler plus `runtime.c`; it is not shipped.
- **Memory management:** both runtimes use a conservative mark-sweep tracing
  collector (automatic, cycle-safe, no user annotations). The published VEYR
  runtime is self-contained and makes raw Linux syscalls; a more precise
  scheme remains a possible future runtime improvement.
- **Optimization:** `-O`/`--release` is accepted by both CLIs, but the VEYR
  backend currently performs no optimization pass.
- **Generics (beyond `List<T>`), traits, inherent methods declared in types,
  closures/function values, arrays/slices, tuples (beyond `Unit`), type
  inference beyond local initializers, maps, Option/Result standard types,
  `for` step syntax and reverse ranges:** not implemented. Method call syntax
  itself works for ordinary functions.
- **Mark System (`@`), compiler directives (`#`), concurrency/threading,
  profiler, formatting/LSP/package tooling:** not implemented. `@` and `::`
  are not valid VEYR syntax and are rejected with hints to use `.`; `#` is a
  lexical error.
- **Mutation:** whole-variable reassignment (`var`), reassignment of `var`
  group members (`group.member = ...`), and struct field assignment through
  mutable places (`p.x = ...`, `p.inner.x = ...`, `g.p.x = ...`) are
  supported. Fields reached through `let` bindings, `let` group members, or
  temporaries are rejected. Groups themselves are not first-class values.
- **Group initialization:** global groups initialize top-to-bottom before
  `main`; a global initializer may only refer to earlier global groups.
  Initializers of a local group run each time its declaration is reached,
  and cannot refer to other members of the same group.
- **Equality:** `==`/`!=` work on primitives and `Unit`; structs and enums
  cannot be compared structurally.
- **Numeric semantics:** no implicit numeric conversions; integer
  arithmetic wraps except division traps; `INT64_MIN / -1` and division by
  zero are not clean language-level panics.
- **Target:** 64-bit hosts only; developed and tested on Linux x86_64.
- **Strings:** UTF-8 text; `len` counts bytes and there is no string indexing
  syntax. Use `byte_at`, `slice`, `byte_to_string`, and `{expr}`
  interpolation for `Int`, `Float`, `Bool`, and `String` values. NUL bytes in
  literals are rejected, and `read_file` rejects files containing NUL bytes.
- **Unit:** `Unit` parameters are rejected. `Unit`-typed values carry no
  runtime representation.

## Self-hosting

The published `veyr` toolchain is written in VEYR itself. The Rust `veyrc`
compiler and C runtime are a temporary Stage0 bootstrap and development
reference, not part of the distributed toolchain.

| Path | Contents |
| --- | --- |
| `selfhost/token.veyr` | Token kinds, token representation, payload accessors |
| `selfhost/lexer.veyr` | VEYR lexer written in VEYR |
| `selfhost/ast.veyr` | AST data model for the self-hosted front end |
| `selfhost/parser.veyr` | Recursive-descent parser written in VEYR |
| `selfhost/diag.veyr` | Source-location diagnostic rendering written in VEYR |
| `selfhost/modules.veyr` | Manifestless import resolution written in VEYR |
| `selfhost/types.veyr` | Shared semantic type representation |
| `selfhost/hir.veyr` | Typed high-level IR data model |
| `selfhost/sema.veyr` | Name resolution, type checking, exhaustiveness, typed HIR lowering written in VEYR |
| `selfhost/asm.veyr` | x86_64 GNU Intel assembly backend written in VEYR |
| `selfhost/assembler.veyr` | Two-pass assembler and static ELF writer written in VEYR |
| `selfhost/runtime.veyr` | Self-contained VEYR runtime: raw Linux syscalls, strings, lists, GC, formatting, I/O |
| `selfhost/veyr_cli.veyr` | Final VEYR CLI: `build`, `run`, `check`, `version`, `help` |
| `selfhost/native_main.veyr`, `asm_main.veyr` | Bootstrap asm-emitter and assembler drivers |
| `selfhost/check_main.veyr`, `hir_main.veyr`, `main.veyr`, `parse_main.veyr`, `diag_main.veyr`, `modules_main.veyr` | Stage0-built front-end component drivers used by compatibility tests |
| `scripts/bootstrap-selfhost.sh` | Reproducible source bootstrap to `dist/bin/veyr` + `dist/lib/veyr/runtime.veyr` |

Bootstrap from source (one-time, uses Stage0 and `cc`):

```sh
sh scripts/bootstrap-selfhost.sh
./dist/bin/veyr build examples/hello.veyr -o hello
./hello
```

`scripts/bootstrap-selfhost.sh` builds `veyr-native` with Stage0, uses it and
`cc` to bootstrap the VEYR `veyr-asm`, then uses `veyr-native` + `veyr-asm`
to build the CLI. From there, `veyr` builds itself: Stage1 builds Stage2 and
Stage2 builds Stage3 byte-identically. User builds through `veyr` invoke only
the VEYR backend/assembler and raw syscalls; no C compiler or linker is used.

`compiler/tests/cli.rs` builds the self-hosted CLI and covers parity with
Stage0, runtime features, file I/O and args, panics/bounds, diagnostics and
imports, atomic builds, installed runtime discovery, GC cycle collection, and
the Stage2/Stage3 fixed point. See `docs/selfhost-spec.md` for details.

## Architecture

Published VEYR toolchain:

```
source
  -> lexer        (selfhost/lexer.veyr: tokens + diagnostics)
  -> parser       (selfhost/parser.veyr: AST + diagnostics)
  -> sema         (selfhost/sema.veyr: type check, exhaustiveness, typed HIR)
  -> asm          (selfhost/asm.veyr: x86_64 GNU Intel assembly)
  -> assembler    (selfhost/assembler.veyr: static ELF x86_64)
  -> executable   (linked with selfhost/runtime.veyr in VEYR, raw syscalls)
```

Stage0 bootstrap/development pipeline (not shipped):

```
source
  -> Rust lexer/parser/sema -> typed HIR
  -> codegen (Cranelift 0.137 object emission)
  -> cc link with embedded runtime.c
  -> executable
```

| File | Responsibility |
| --- | --- |
| `compiler/src/diag.rs` | Stage0 spans, diagnostics, source-location rendering |
| `compiler/src/lexer.rs` | Stage0 tokenization |
| `compiler/src/parser.rs` | Stage0 parsing and error recovery |
| `compiler/src/loader.rs` | Stage0 manifestless multi-file import loading |
| `compiler/src/ast.rs` | Stage0 untyped syntax tree |
| `compiler/src/hir.rs` | Stage0 typed HIR |
| `compiler/src/sema.rs` | Stage0 name resolution, type checking, exhaustiveness, lowering |
| `compiler/src/codegen.rs` | Stage0 Cranelift lowering and object emission |
| `compiler/src/runtime.c` | Stage0 embedded C runtime |
| `compiler/src/lib.rs` | Stage0 compiler pipeline API |
| `compiler/src/main.rs` | Stage0 `veyrc` driver, temp staging, linking, CLI |
| `selfhost/` | Published VEYR implementation (table above) |

Runtime representation details:

- Each struct field occupies an 8-byte slot at `index * 8`.
- An enum value has an `i64` variant tag at offset 0 and payload slots at
  `8 + index * 8`.
- A list handle holds `len`, `cap`, and a pointer to a GC-managed buffer of
  8-byte slots; `Bool` is widened and `Float` is bitcast into a slot.
- `Bool` values are one-byte `0`/`1`; `String`, lists, and aggregates are
  pointers.
- Self-hosted heap strings store an 8-byte length header before the bytes
  (and a trailing NUL); `__veyr_addr_of` yields the data pointer. Stage0
  strings are NUL-terminated bytes.
- Locals live in function stack slots, which keeps mutation and loops
  straightforward and makes conservative stack scanning possible.

## Testing

`cargo test` runs:

- 39 unit tests for the lexer, parser, diagnostics, and semantic analysis;
- 50 end-to-end CLI tests covering Stage0 compilation/runtime behavior and
  the VEYR self-hosted frontend/backend/runtime/assembler/CLI, including
  examples parity, manifestless imports, diagnostics, automatic GC and cycle
  collection, file I/O/args, panic/assert bounds, atomic builds, installed
  runtime discovery, usage errors, and the byte-identical Stage2/Stage3
  fixed point.

## License

MIT — see [`LICENSE`](LICENSE).
