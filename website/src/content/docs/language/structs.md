---
title: Structs
description: "Define structs in VEYR, build values with named fields or positional arguments, and read or update fields safely."
category: Language
order: 40
---

A struct keeps related values together under names. You declare the field names
and their types once, then build values with those fields. Structs are the main
way to describe records in VEYR, such as points, items, or settings.

## Declaring a struct

A struct declaration lists fields inside braces, separated by commas or line
breaks. A trailing comma is allowed.

```veyr title="point.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let origin = Point { x: 0, y: 0 }
    println("sum: {origin.x + origin.y}")
}
```

```text
sum: 0
```

Rules for declarations:

- Field names are unique inside the struct. A repeated field name is an error.
- Every field needs a type after `:`.
- Field order is the order you write them in. Named struct literals match
  fields by name; positional calls such as `Point(1, 2)` use field order.
- A struct name cannot match a built-in type, another struct or enum, a
  function, or a group.
- Fields cannot be assigned starting values in the declaration; each value
  supplies them when it is created.

## Building a struct value

Write the struct name, then braces containing every field:

```veyr title="point-literal.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let p = Point { x: 1, y: 2 }
    println(to_string(p.x + p.y))
}
```

```text
3
```

All fields are required. Leaving one out, naming a field the struct does not
have, or naming the same field twice is an error:

```text
error: missing field `y` in initializer for struct `Point`
 --> bad.veyr:6:13
  |
6 |     let p = Point { x: 1 };
  |             ^^^^^^^^^^^^^^
```

Fields can be written in any order inside the braces, separated by commas or
line breaks. A trailing comma is allowed.

### Positional construction

You can also build a struct by listing values in field order, like a function
call:

```veyr title="point-positional.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let first = Point(1, 2)
    let second = Point(3, 4)
    println("{first.x},{first.y} and {second.x},{second.y}")
}
```

```text
1,2 and 3,4
```

`Point(1, 2)` is the same value as `Point { x: 1, y: 2 }`. The number and types
of arguments must match the fields exactly, in declaration order. A wrong
number of arguments is an error:

```text
error: struct `Point` expects 2 fields, found 1 argument; construct it as `Point(...)` in field order or `Point { ... }` by name
```

Use named fields when order is easy to mix up or when the struct has many
fields; use positional form for short, obvious records.

### Field shorthand

When a local value has the same name as a field, you can write just the field
name. `Point { x, y }` means `Point { x: x, y: y }`:

```veyr title="point-shorthand.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let x = 3
    let y = 4
    let p = Point { x, y }
    println(to_string(p.x + p.y))
}
```

```text
7
```

Shorthand can be mixed with full `field: value` entries. Entries are separated
by commas or line breaks, for example:

```veyr title="point-mixed.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let y = 9
    let p = Point {
        x: 4
        y
    }
    println("{p.x},{p.y}")
}
```

```text
4,9
```

## Reading fields

Use a dot `.` to read a field. Field access can be chained through nested
structs:

```veyr title="field-access.veyr"
struct Point {
    x: Int,
    y: Int,
}

struct Line {
    start: Point,
    end: Point,
}

fun main() {
    let line = Line {
        start: Point { x: 1, y: 2 },
        end: Point { x: 4, y: 5 },
    };
    println(to_string(line.start.x));
    println(to_string(line.end.y));
}
```

```text
1
5
```

Reading a field that does not exist is an error:

```text
error: struct `Point` has no field `z`
 --> bad.veyr:8:23
```

## Changing fields

A field can be assigned with `=` when the value it belongs to can be changed.
Use `var` for the variable that owns the struct:

```veyr title="field-mutation.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun main() {
    var p = Point { x: 1, y: 2 };
    p.x = 5;
    p.y = p.y + 1;
    println(to_string(p.x + p.y));
}
```

```text
8
```

Nested fields can be changed when the root variable is `var`:

```veyr title="nested-mutation.veyr"
struct Point {
    x: Int,
    y: Int,
}

struct Line {
    start: Point,
    end: Point,
}

fun main() {
    var line = Line {
        start: Point { x: 1, y: 1 },
        end: Point { x: 4, y: 5 },
    };
    line.end.y = 9;
    println(to_string(line.start.x + line.end.y));
}
```

```text
10
```

A field cannot be changed through a `let` variable, a function parameter, or a
temporary value. For example, the following function is rejected:

```text
error: cannot assign to a field of an immutable place; declare the binding with `var`
 --> bad.veyr:7:5
  |
7 |     p.x = 5;
  |     ^^^^^^^
```

The function was trying to assign `p.x = 5;` when `p` is a parameter. Make a
mutable local copy with `var` if the values need to change.

Group members follow the same rule: fields of a `var` member can be changed,
and fields of a `let` member cannot. See [Groups](/docs/language/groups/).

## Shared struct values

Structs live on the heap. Assigning one struct variable to another name shares
the same value instead of copying it:

```veyr title="struct-sharing.veyr"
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

Both names refer to the same point, so changing `p.x` changes what `q.x` reads.
`q` is a `let` name, so you cannot assign through `q`, but changes made through
`p` are visible. The runtime cleans up struct values automatically when
nothing refers to them anymore.

## Structs and functions

Structs are values, so they can be passed to functions and returned from
functions. Structs do not declare their own methods, but any function whose
first parameter has the struct type can be called with method syntax as well
as ordinary call syntax:

```veyr title="struct-functions.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun shifted_right(p: Point, amount: Int) -> Point {
    Point { x: p.x + amount, y: p.y }
}

fun main() {
    let p = Point { x: 1, y: 2 }
    let moved = p.shifted_right(4)
    println("{moved.x},{moved.y}")
}
```

```text
5,2
```

The call `p.shifted_right(4)` passes `p` as the first argument, so it is the
same as `shifted_right(p, 4)`. Either spelling works.

## Structs in patterns

Structs can be taken apart in `match` patterns. Every field must be listed,
and shorthand field patterns are available too:

```veyr title="struct-pattern.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun quadrant(p: Point) -> String {
    match p {
        Point { x: 0, y: 0 } => "origin",
        Point { x, y } if x > 0 and y > 0 => "first",
        Point { x: _, y: _ } => "somewhere else",
    }
}

fun main() {
    println(quadrant(Point { x: 1, y: 2 }));
    println(quadrant(Point { x: 0, y: 0 }));
}
```

```text
first
origin
```

See [Pattern matching](/docs/language/pattern-matching/) for all pattern rules.

## Common mistakes

- Leaving out a field or using a field name the struct does not have.
- Passing the wrong number or types of values to `Point(...)`, or assuming
  positional fields are matched by name instead of declaration order.
- Trying to change a field on a `let` variable or a function parameter.
- Using `==` or `!=` on structs. Compare fields one by one with `and`, or use
  `match`.
- Expecting assignment (`let q = p;`) to copy the struct. It shares it.

## Related

- [Data types](/docs/language/data-types/) gives an overview of the type
  system.
- [Variables](/docs/language/variables/) covers `var` and shared values.
- [Enums](/docs/language/enums/) introduces the other kind of user-defined
  type.
- [Pattern matching](/docs/language/pattern-matching/) explains struct
  patterns and guards.
- [Automatic memory](/docs/architecture/memory/) explains cleanup of shared
  values.
