---
title: Data types
description: "Overview of VEYR data types: Int, Float, Bool, String, Unit, List<T>, and how structs, enums, and type checking work."
category: Language
order: 39
---

Every value in VEYR has a type. The compiler checks types before the program
runs, so mistakes such as adding text to a number or calling a function with
the wrong arguments are reported with a helpful message.

## Built-in types

| Type | What it holds | Written as | Examples |
| --- | --- | --- | --- |
| `Int` | Whole number (64-bit signed) | Decimal or base prefix | `42`, `0x2A`, `-7` |
| `Float` | Decimal number (64-bit) | Digits with `.` or exponent | `1.5`, `2.0`, `1e3` |
| `Bool` | True or false | Keywords | `true`, `false` |
| `String` | Text that cannot be changed | Double quotes | `"hello"`, `"a\nb"` |
| `Unit` | No useful result | Empty parentheses | `()` |
| `List<T>` | Growable ordered list of `T` | Built-in generic type | `List<Int>`, `List<String>` |

`List<T>` is the only built-in generic type. You cannot write `List<Unit>`, and
`list()` needs to know which kind of list it is from a type note or the
surrounding code. See [Lists](/docs/language/lists/).

Literals and how they get their type are covered in
[Literals and values](/docs/language/literals/).

## Your own types

You can make two kinds of types at the top level of a file:

- A [struct](/docs/language/structs/) is a record with named fields, such as
  `Point { x: Int, y: Int }`. Build a value by field name
  (`Point { x: 1, y: 2 }`) or in field order (`Point(1, 2)`).
- An [enum](/docs/language/enums/) is a choice between variants, optionally
  carrying values, such as `Shape.Circle(radius)` or `Shape.Empty`.

Struct and enum names share one namespace. They cannot repeat, cannot reuse a
built-in type name such as `Int` or `List`, and cannot match a function name.
Fields and variants are checked when you build values and when you match them.

```veyr title="types-overview.veyr"
enum Kind {
    Number(Int),
    Text(String),
    Empty,
}

struct Item {
    name: String,
    kind: Kind,
}

fun describe(item: Item) -> String {
    match item.kind {
        Kind.Number(n) => item.name + ": " + to_string(n),
        Kind.Text(text) => item.name + ": " + text,
        Kind.Empty => item.name + ": empty",
    }
}

fun main() {
    let pen = Item { name: "pen", kind: Kind.Number(2) };
    let note = Item { name: "note", kind: Kind.Text("hi") };
    println(describe(pen));
    println(describe(note));
}
```

```text
pen: 2
note: hi
```

## Type notes and type inference

Type notes can appear on variables, function parameters, function return
types, struct fields, enum variant payloads, and group members:

```veyr title="type-notes.veyr"
fun total(values: List<Int>) -> Int {
    var sum: Int = 0;
    var i = 0;
    while i < len(values) {
        sum = sum + list_get(values, i);
        i = i + 1;
    }
    sum
}

fun main() {
    var xs: List<Int> = list();
    push(xs, 4);
    push(xs, 5);
    println(to_string(total(xs)));
}
```

```text
9
```

The type is optional in a `let` or `var` declaration when the starting value
already has a clear type, such as `let count = 3;`. Other places, such as
function parameters, always need a written type. Sometimes the compiler needs a
hint instead of guessing, for example `let xs: List<Int> = list();`.

VEYR has no automatic conversion between types. In particular, `Int` and
`Float` are separate types: write `to_float(3)` when you need a decimal number.
There are also no casts or `as` expressions.

## `Never`

Some expressions never finish normally: `panic(...)`, `return`, `break`, and
`continue` (in their allowed places), and blocks where every path exits. Their
type is called `Never`. `Never` fits any expected type, which is why a branch
that stops the program can appear where a number or text is expected.

```veyr title="never.veyr"
fun value_or_stop(ready: Bool) -> Int {
    if ready {
        1
    } else {
        panic("not ready")
    }
}

fun main() {
    println(to_string(value_or_stop(true)));
}
```

```text
1
```

`Never` is not a type name you write in declarations. It is a compiler concept
that explains why early exits work in any branch.

## What values can do

| Operation | Allowed types |
| --- | --- |
| `+` | two `Int`, two `Float`, or two `String` |
| `-`, `*`, `/` | two `Int` or two `Float` |
| `%` | two `Int` |
| `<`, `<=`, `>`, `>=` | two `Int` or two `Float` |
| `==`, `!=` | same type, for `Int`, `Float`, `Bool`, `String`, `Unit` |
| `print`, `println`, `to_string` | `Int`, `Float`, `Bool`, `String` |
| `len` | `String` (bytes) or `List<T>` (number of values) |

Structs, enums, and lists do not support `==` or `!=`. To compare them, inspect
their parts with `match`, field access, or list functions. Printing a struct or
enum directly is not supported; write a function that builds text from its
parts. String interpolation accepts `Int`, `Float`, `Bool`, and `String`, just
like `to_string`.

## How values are stored

Small values such as `Int`, `Float`, `Bool`, and `Unit` are copied when assigned.
`String` values are immutable. Structs, enums, and lists live on the heap and
are shared: assigning one to another name means both names refer to the same
value. Memory is cleaned up automatically; you never call `free` or write
lifetime rules. See [Variables](/docs/language/variables/) for sharing examples
and [Automatic memory](/docs/architecture/memory/) for how cleanup works.

## Not in the type system yet

The 0.1.0 language does not have:

- generic functions, structs, or enums (only `List<T>` is generic)
- traits, interfaces, or methods declared inside structs and enums; method
  call syntax `value.fn(args)` does work for ordinary functions whose first
  parameter is the receiver
- closures or function values
- tuples beyond the single empty value `()`
- maps or sets
- standard `Option` and `Result` enums (you can define your own enums)
- type aliases or unions
- implicit numeric conversions

These limits are also listed on [What works today](/docs/reference/status/).

## Related

- [Structs](/docs/language/structs/) explains named fields and field access.
- [Enums](/docs/language/enums/) explains variants and payloads.
- [Pattern matching](/docs/language/pattern-matching/) covers matching every
  value of a type.
- [Lists](/docs/language/lists/) covers `List<T>`.
- [Text and bytes](/docs/language/text/) covers strings and byte operations.
