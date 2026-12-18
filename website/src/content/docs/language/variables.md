---
title: Variables
description: "Declare values with let and var in VEYR, learn when variables can change, and see how scopes, shadowing, and sharing work."
category: Language
order: 33
---

Variables store values under names. VEYR uses `let` for values that stay the
same and `var` for values that can be changed. This page covers declaring,
changing, scoping, and sharing values.

## Declaring values

A declaration uses `let` or `var`, a name, an optional type, `=`, and a
starting value. It ends at a newline, `;`, or the closing `}` of its block, so
semicolons are optional:

```text
let name = starting_value
let name: Type = starting_value
var name = starting_value
var name: Type = starting_value
```

- `let` creates a value that cannot be assigned to again.
- `var` creates a value that can be assigned to again.
- Every declaration needs a starting value.
- The type note is optional when the starting value already has a clear type.
- If you write a type, the starting value must match it.

```veyr title="bindings.veyr"
fun main() {
    let answer = 42;
    let label: String = "answer";
    var count: Int = 0
    count = count + 1
    println("{label}: {answer + count}")
}
```

```text
answer: 43
```

`let mut` is not valid in VEYR. Use `var` instead; the compiler gives this
reminder if you write it:

```text
error: VEYR uses `var` for mutable variables; write `var name = ...;` instead of `let mut name = ...;`
 --> bad.veyr:2:5
  |
2 |     let mut count = 0;
  |     ^^^^^^^^^^^^^
```

## `let` and `var`

`let` means the name cannot be pointed at a different value later. `var` means
it can. Assignment uses `=` and, like a declaration, ends at a newline or `;`:

```veyr title="mutability.veyr"
fun main() {
    var total = 10;
    total = total + 5;
    total = 0;
    println(to_string(total));

    let fixed = 7;
    println(to_string(fixed));
}
```

```text
0
7
```

Trying to assign to a `let` value is an error:

```text
error: cannot assign to immutable variable `fixed`; declare it with `var` instead of `let`
 --> bad.veyr:3:5
  |
3 |     fixed = 8;
  |     ^^^^^
```

Compound assignments such as `+=`, `-=`, and `*=` do not exist. Write the full
form instead: `total = total + 5;`.

Assignment is a statement, not a value. You cannot write `let x = (y = 1);`
or use `=` inside an expression. Use `==` to compare values.

## Changing fields

Struct values can have fields, and fields are changed with a dot:

```veyr title="fields.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    var p = Point { x: 1, y: 2 }
    p.x = 5
    println("sum: {p.x + p.y}")
}
```

```text
sum: 7
```

A field can be changed only when the value it belongs to can be changed:

- a `var` variable: fields can be changed
- a field inside another field, reached from a `var`: fields can be changed
- a `let` variable: fields cannot be changed
- a `let` group member: fields cannot be changed
- a `var` group member: fields can be changed
- a function parameter: fields cannot be changed
- a temporary value, such as a function result: fields cannot be changed

Changing a field of a `let` value is rejected even though the struct lives on
the heap. Use `var` if the fields need to change. Shared lists are a little
different; see [Shared values](#shared-values) below.

## Scopes and shadowing

Each function body has a scope for its parameters and local variables. A block
`{ ... }` creates a nested scope. A value declared in an inner block is not
visible after that block ends.

```veyr title="scopes.veyr"
fun main() {
    let x = 1;
    println(to_string(x));
    {
        let x = "shadow";
        println(x);
    }
    println(to_string(x));
}
```

```text
1
shadow
1
```

Declaring a name that already exists in the same scope is allowed; the newer
declaration takes over from the old one. This is called shadowing, and it is
useful when a value changes shape or type. Pattern bindings and parameters
follow their own rules described in
[Pattern matching](/docs/language/pattern-matching/) and
[Functions](/docs/language/functions/).

## Shared values

Some values are stored on the heap, managed automatically by the runtime:

- `Int`, `Float`, `Bool`, and `Unit` are small values. Assigning one to another
  name gives the new name the same value.
- `String` values are immutable and can be shared safely.
- Structs, enums, and lists are shared: assigning one to another name makes
  both names point to the same value. It does not make a copy.

```veyr title="sharing.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun main() {
    var p = Point { x: 1, y: 2 };
    let q = p;
    p.x = 5;
    println(to_string(q.x));
}
```

```text
5
```

`p` and `q` refer to the same `Point`. Changing `p.x` also changes what `q.x`
shows. `q` is still a `let` name, so you cannot assign `q = ...` or `q.x = ...`
through `q`; you can read it, and changes made through another mutable name are
visible.

Lists have mutable contents even when the list name is `let`:

```veyr title="list-sharing.veyr"
fun add_one(xs: List<Int>) {
    push(xs, 1);
}

fun main() {
    let xs: List<Int> = list();
    let ys = xs;
    push(xs, 10);
    add_one(ys);
    println(to_string(len(xs)));
    println(to_string(list_get(xs, 1)));
}
```

```text
2
1
```

The list itself is shared by `xs` and `ys`. `push` changes the list contents
through the shared list. `let` only stops the name from being assigned a
different list. The runtime cleans up shared values automatically when they
are no longer reachable; see [Automatic memory](/docs/architecture/memory/).

## Blocks and values

A block is a list of statements plus an optional last expression. When the last
expression has no semicolon, its value becomes the block's value. A block with
only statements has type `Unit`.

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

This is how function bodies work too: a function with a return type can end
with an expression instead of `return`. See
[Blocks and expressions](/docs/language/blocks/) for all statement rules.

## Naming rules

- A variable or parameter name cannot be the same as a group name in scope.
- A variable name cannot be a built-in function name such as `len`, `print`,
  `panic`, or `list`.
- A value name cannot be one of the keywords listed in
  [Writing code](/docs/language/lexical/).
- A parameter cannot have type `Unit`, and a function cannot list the same
  parameter name twice.

Function and type naming rules are on the [Functions](/docs/language/functions/)
and [Data types](/docs/language/data-types/) pages.

## Ranges and conversions

VEYR does not convert `Int` to `Float` automatically. Use `to_float` when you
need a decimal number. Arithmetic always keeps both sides the same type:

```veyr title="conversion.veyr"
fun main() {
    let whole = 3;
    let half = to_float(whole) / 2.0;
    println(to_string(half));
}
```

```text
1.5
```

## Related

- [Literals and values](/docs/language/literals/) explains what can be stored
  in a variable.
- [Blocks and expressions](/docs/language/blocks/) explains semicolons and
  block values.
- [Structs](/docs/language/structs/) covers field access and mutation.
- [Lists](/docs/language/lists/) covers list operations and sharing.
- [Groups](/docs/language/groups/) covers group members and `@group::member`.
