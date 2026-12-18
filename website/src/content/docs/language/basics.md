---
title: Language basics
description: "Learn the shape of a VEYR program: top-level items, main, statements, blocks, comments, and where to go next in the language guide."
category: Language
order: 30
---

This page gives you the big picture of a VEYR program. Each part links to its
own page with rules, examples, and common mistakes.

## A first program

A VEYR program is a list of top-level items. Every runnable program needs a
`main` function, which takes no parameters and returns `Unit` (the empty
value).

```veyr title="examples/hello.veyr"
// VEYR's traditional first program.

fun factorial(n: Int) -> Int {
    if n <= 1 {
        1
    } else {
        n * factorial(n - 1)
    }
}

fun greet(name: String) -> String {
    "Hello, " + name + "!"
}

fun main() {
    println(greet("VEYR"));
    println("5! = " + to_string(factorial(5)));
}
```

```text
Hello, VEYR!
5! = 120
```

Save a program in a file ending in `.veyr`, then check it, run it, or build a
standalone program:

```sh title="Terminal"
veyr check hello.veyr
veyr run hello.veyr
veyr build hello.veyr -o hello
./hello
```

`check` reads your code and reports mistakes without building anything. `run`
builds a temporary program, runs it, and removes it. `build` saves the program
so you can run it later. See [Commands](/docs/reference/cli/) for all options.

## Top-level items

Only these items can appear at the top level of a file:

| Item | What it does | Learn more |
| --- | --- | --- |
| `fun` | Declares a function | [Functions](/docs/language/functions/) |
| `struct` | Declares a group of named fields | [Structs](/docs/language/structs/) |
| `enum` | Declares a choice between variants | [Enums](/docs/language/enums/) |
| `group` | Keeps related named values together | [Groups](/docs/language/groups/) |
| `import` | Loads another `.veyr` file | [Working with multiple files](/docs/language/modules/) |

Items can be written in any order. A function can call another function that
appears later in the file, or call itself (recursion).

There are no top-level variables or constants. If you need shared values,
declare a global [group](/docs/language/groups/) with members.

## Statements and blocks

Inside a function, code lives in a block. A block is a pair of braces `{ ... }`
with statements in it. Statements end at a newline, a semicolon `;`, or the
closing `}` of the block, so semicolons are optional.

```veyr title="count.veyr"
fun main() {
    var count = 0;
    var i = 0;
    while i < 3 {
        i = i + 1;
        count = count + i;
    }
    println(to_string(count));
}
```

```text
6
```

The common statement forms are:

- declaring a value: `let name = value` or `var name = value`
- changing a value: `name = new_value` or `place.field = new_value`
- calling a function or method: `println("hello")`, `xs.push(1)`
- using an `if`, `while`, `for`, or `match` block as a statement

A block can also produce a value. Its last expression, written without a
trailing semicolon, becomes the block's value:

```veyr title="block-value.veyr"
fun main() {
    let total = {
        let a = 1;
        let b = 2;
        a + b
    };
    println(to_string(total));
}
```

```text
3
```

The rules for semicolons, values, and blocks are covered in
[Blocks and expressions](/docs/language/blocks/).

## Expressions

An expression is anything that produces a value. Expressions include:

- literals such as `42`, `1.5`, `"text"`, `true`, and `()`
- interpolated strings such as `"count: {n}"`
- names of variables, parameters, and group members
- function calls, method calls (`xs.get(0)`), struct construction
  (`Point(1, 2)`), and enum variant calls (`Shape.Circle(p, r)`)
- field and enum access with `.` (`p.x`, `Color.Red`)
- group member access with `@group::member` (`@settings::count`), or the
  dotted form `settings.count`
- arithmetic, comparison, and logic operators (`and`, `or`, `not`, with
  `&&`, `||`, `!` as aliases)
- blocks, `if`, `while`, `for`, `match`, and `return`

```veyr title="expressions.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun twice(n: Int) -> Int {
    n * 2
}

fun main() {
    let p = Point { x: 1, y: 2 };
    let n = twice(p.x) + p.y;
    println(to_string(n));
}
```

```text
4
```

## Types at a glance

Every value has a type. Types are checked before the program runs, so a
mismatch is reported as a helpful error instead of failing later.

| Type | Meaning | Examples |
| --- | --- | --- |
| `Int` | Whole number (64-bit signed) | `0`, `42`, `0xFF`, `-7` |
| `Float` | Decimal number (64-bit) | `1.5`, `2.0`, `1e3` |
| `Bool` | True or false | `true`, `false` |
| `String` | Text that cannot be changed | `"hello"`, `"a\nb"` |
| `Unit` | The empty value, written `()` | `()`, functions without a result |
| `List<T>` | Growable list of values | `List<Int>`, `List<String>` |
| Struct | Your own type with named fields | `struct Point { ... }` |
| Enum | Your own type with variants | `enum Shape { ... }` |

VEYR has no automatic conversion between `Int` and `Float`, and structs,
enums, and lists cannot be compared with `==` or `!=`. See
[Data types](/docs/language/data-types/) for the full type rules.

## How to read this section

- [Writing code](/docs/language/lexical/) covers names, keywords, comments,
  and symbols.
- [Literals and values](/docs/language/literals/) covers numbers, text,
  Booleans, and `Unit`.
- [Variables](/docs/language/variables/) explains `let`, `var`, scopes, and
  shared values.
- [Functions](/docs/language/functions/) explains parameters, returns, and
  recursion.
- [Operators](/docs/language/operators/) explains arithmetic, comparisons,
  logic, and precedence.
- [Blocks and expressions](/docs/language/blocks/) explains statements,
  semicolons, and block values.
- [If and else](/docs/language/control-flow/) explains conditionals.
- [Loops](/docs/language/loops/) explains `while`, `break`, and `continue`.
- [Data types](/docs/language/data-types/) is the overview of the type system.
- [Structs](/docs/language/structs/) explains named fields and field access.
- [Enums](/docs/language/enums/) explains variants and payloads.
- [Pattern matching](/docs/language/pattern-matching/) explains `match`,
  patterns, guards, and complete coverage.
- [Lists](/docs/language/lists/) explains `List<T>` and its operations.
- [Text and bytes](/docs/language/text/) explains strings and byte operations.
- [Built-in functions](/docs/language/builtins/) is the reference for names
  that come with VEYR.
- [Groups](/docs/language/groups/) explains global and local groups.
- [Working with multiple files](/docs/language/modules/) explains imports.
- [Panics and assertions](/docs/language/panics/) explains stopping a program
  on purpose and checking assumptions.
- [Examples](/docs/language/examples/) has complete programs and their output.

## Common first mistakes

These messages point straight at the fix:

- Writing `fn` or `func` at the start of a line produces a reminder to use
  `fun`.
- Writing `let mut x = 1;` produces a reminder to use `var x = 1;` instead.
- Putting two statements on one line without `;` produces a hint that
  statements end at a newline or `;`.
- Writing `Shape::Circle` produces a hint to use the dot form `Shape.Circle`.
- Writing `group::member` without `@` is rejected; group members use
  `@group::member` (or `group.member`).
- Leaving out `main` produces `missing \`main\` function; a VEYR program needs
  \`fun main() { ... }\``.
