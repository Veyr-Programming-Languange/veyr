---
title: Pattern matching
description: "Use match in VEYR to destructure values, bind names, add guards, and check that every enum or Bool case is covered."
category: Language
order: 42
---

`match` checks a value against a list of patterns and runs the first case that
fits. It is an expression, so a `match` can produce a value as well as run
statements. It is the main tool for working with enums, and it also works with
numbers, text, Booleans, and structs.

## Basic `match`

The value to inspect goes between `match` and the opening brace. Each case has
a pattern, `=>`, and a body. Cases can be separated by commas or line breaks.

```veyr title="match-basic.veyr"
enum Direction {
    North
    South
    East
    West
}

fun turn(direction: Direction) -> Direction {
    match direction {
        Direction.North => Direction.East
        Direction.East => Direction.South
        Direction.South => Direction.West
        Direction.West => Direction.North
    }
}

fun label(direction: Direction) -> String {
    match direction {
        Direction.North => "north"
        Direction.South => "south"
        Direction.East => "east"
        Direction.West => "west"
    }
}

fun main() {
    let next = turn(Direction.North);
    println(label(next));
}
```

```text
east
```

The value being matched is evaluated once. Cases are tried from top to bottom,
and the first matching case wins. A later case that can never be reached is
allowed, though it may be a sign of a mistake.

```veyr title="match-order.veyr"
fun classify(n: Int) -> String {
    match n {
        0 => "zero",
        1 => "one",
        _ => "many",
    }
}

fun main() {
    println(classify(0));
    println(classify(1));
    println(classify(9));
}
```

```text
zero
one
many
```

## Commas, newlines, and block bodies

Arms can be separated by commas or by line breaks. The comma after the final
arm is optional. When an arm body is a block-like expression (`{ ... }`, `if`,
`match`, `while`, or `for`), the comma after it can also be left out even on
the same line.

```veyr title="match-arms.veyr"
fun describe(n: Int) -> String {
    match n {
        0 => {
            let word = "none";
            word
        }
        1 => "one",
        _ => if n < 0 { "negative" } else { "many" },
    }
}

fun main() {
    println(describe(0));
    println(describe(1));
    println(describe(-3));
}
```

```text
none
one
negative
```

An arm body is an expression. Use a block when a case needs several
statements.

## What a pattern can be

These pattern forms exist in VEYR:

| Pattern | Matches |
| --- | --- |
| `_` | Anything, without giving it a name |
| `name` | Anything, and binds it to a new local value |
| `0`, `42`, `-7` | That exact `Int` value |
| `1.5`, `-2.5` | That exact `Float` value |
| `"hello"` | That exact `String` value |
| `true`, `false` | That exact `Bool` value |
| `()` | The `Unit` value |
| `Enum.Variant` | That variant, when it carries no values |
| `Enum.Variant(p1, p2)` | That variant, with each value matched by a pattern |
| `Struct { field: pattern, ... }` | That struct, with every field matched |

Literal patterns use the same literal syntax as expressions. Negative numbers
need `-` directly before the number. There are no range patterns (`1..=5`),
or-patterns (`1 | 2`), rest patterns (`..`), or variable lookups in patterns.

### Wildcard and bindings

`_` matches any value and ignores it. A name pattern matches any value and
puts it in a new variable for the body and any condition on that arm. Pattern
variables work like `let`: they cannot be assigned to.

```veyr title="match-bindings.veyr"
enum Pair {
    Both(Int, Int),
    None,
}

fun sum(pair: Pair) -> Int {
    match pair {
        Pair.Both(a, b) => a + b,
        Pair.None => 0,
    }
}

fun describe(n: Int) -> String {
    match n {
        0 => "zero",
        other => "value " + to_string(other),
    }
}

fun main() {
    println(to_string(sum(Pair.Both(3, 4))));
    println(describe(0));
    println(describe(5));
}
```

```text
7
zero
value 5
```

A binding can reuse the name of a value from outside the `match`; the binding
exists only inside its arm. The same name cannot be bound twice in one pattern,
and pattern names follow the same rules as variable names.

```veyr title="match-shadow.veyr"
fun main() {
    let n = 100;
    let text = match 7 {
        n => "matched " + to_string(n),
    };
    println(text);
    println(to_string(n));
}
```

```text
matched 7
100
```

## Matching enums

An enum variant pattern includes the enum name and the variant name, separated
by a dot `.`. If the variant carries values, give one pattern for each value,
in order, separated by commas or line breaks. If it carries no values,
parentheses are optional: both `Direction.North` and `Direction.North()` work
as patterns. The older `::` form is rejected with a hint to use `.`.

```veyr title="match-enum.veyr"
enum Shape {
    Circle(Float),
    Rect(Float, Float),
    Point,
}

fun area(shape: Shape) -> Float {
    match shape {
        Shape.Circle(radius) => 3.14159 * radius * radius,
        Shape.Rect(width, height) => width * height,
        Shape.Point() => 0.0,
    }
}

fun main() {
    println(to_string(area(Shape.Rect(2.0, 5.0))));
    println(to_string(area(Shape.Point)));
}
```

```text
10
0
```

Patterns of variant values can themselves be full patterns, including nested
enum patterns, struct patterns, literals, wildcards, and bindings:

```veyr title="match-nested-enum.veyr"
enum Expr {
    Num(Int),
    Add(Expr, Expr),
    Neg(Expr),
}

fun evaluate(expr: Expr) -> Int {
    match expr {
        Expr.Num(n) => n,
        Expr.Add(left, right) => evaluate(left) + evaluate(right),
        Expr.Neg(inner) => -evaluate(inner),
    }
}

fun main() {
    let expr = Expr.Add(Expr.Num(2), Expr.Neg(Expr.Num(5)));
    println(to_string(evaluate(expr)));
}
```

```text
-3
```

## Matching structs

A struct pattern names the struct and lists every field, separated by commas
or line breaks. Write `field: pattern` to match a field against a pattern, or
just `field` as shorthand to bind the field's value to a variable with the
same name.

Every field must be listed; there is no `..` shortcut. A field cannot be
listed twice.

```veyr title="match-struct.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun quadrant(p: Point) -> String {
    match p {
        Point { x: 0, y: 0 } => "origin",
        Point { x: _, y: 0 } => "on the x axis",
        Point { x: 0, y: _ } => "on the y axis",
        Point { x, y } if x > 0 and y > 0 => "first quadrant",
        Point { x: _, y: _ } => "somewhere else",
    }
}

fun main() {
    println(quadrant(Point { x: 0, y: 0 }));
    println(quadrant(Point { x: 0, y: 5 }));
    println(quadrant(Point { x: 2, y: 3 }));
}
```

```text
origin
on the y axis
first quadrant
```

Struct and enum patterns can be combined freely:

```veyr title="match-mixed.veyr"
struct Point {
    x: Int,
    y: Int,
}

enum Shape {
    At(Point),
    Missing,
}

fun where(shape: Shape) -> String {
    match shape {
        Shape.At(Point { x: 0, y }) => "left edge at " + to_string(y),
        Shape.At(Point { x, y }) => to_string(x) + "," + to_string(y),
        Shape.Missing => "nowhere",
    }
}

fun main() {
    println(where(Shape.At(Point { x: 0, y: 4 })));
    println(where(Shape.At(Point { x: 3, y: 4 })));
    println(where(Shape.Missing));
}
```

```text
left edge at 4
3,4
nowhere
```

## Conditions on arms

Add `if condition` between a pattern and `=>` to check an extra condition after
the pattern matches. The condition must be `Bool`, and it can use names bound
by the pattern. If the condition is `false`, matching moves on to the next arm.

```veyr title="match-guards.veyr"
fun label(n: Int) -> String {
    match n {
        x if x < 0 => "negative",
        0 => "zero",
        x if x % 2 == 0 => "even " + to_string(x),
        x => "odd " + to_string(x),
    }
}

fun main() {
    println(label(-4));
    println(label(0));
    println(label(6));
    println(label(7));
}
```

```text
negative
zero
even 6
odd 7
```

A guard can prevent an earlier pattern from catching a value, so order matters.
An arm with a guard does not count as covering its pattern when the compiler
checks that every possible value is handled.

## Matching literals and Booleans

For `Int`, `Float`, `String`, and `Bool`, a match must cover every possible
value. Since numbers and text have too many values to list, they need a final
wildcard or binding unless earlier arms already cover every possible case.

```veyr title="match-bool.veyr"
fun answer(ready: Bool) -> String {
    match ready {
        true => "go",
        false => "wait",
    }
}

fun main() {
    println(answer(true));
    println(answer(false));
}
```

```text
go
wait
```

For `String`, spelling out a few words still needs a fallback:

```veyr title="match-string.veyr"
fun greeting(name: String) -> String {
    match name {
        "Ada" => "hello Ada",
        "Bob" => "hello Bob",
        _ => "hello stranger",
    }
}

fun main() {
    println(greeting("Ada"));
    println(greeting("Zed"));
}
```

```text
hello Ada
hello stranger
```

## Matching `Unit` and lists

`()` is a valid pattern for a `Unit` value. Lists cannot be taken apart by
patterns; there are no list patterns. Use `len` and `list_get` in a loop
instead.

```veyr title="match-unit.veyr"
fun nothing() {
}

fun main() {
    let unit = nothing();
    let text = match unit {
        () => "nothing",
    };
    println(text);
}
```

```text
nothing
```

Matching on a list is not supported. A `match` can only match on types with
patterns listed above.

## Covering every case

The compiler checks every `match` to make sure no possible value is left out.
A match that misses a case is rejected before the program runs.

- `Bool`: both `true` and `false` must be covered, or a wildcard/binding.
- `Int`, `Float`, `String`: needs a wildcard/binding, because listing every
  value is impossible.
- Enum: every variant must be covered. A variant pattern that itself contains
  patterns only covers the combinations its inner patterns cover.
- Struct: every combination of field values must be covered.
- Empty enum (an enum with no variants): `match` with no arms is complete.

An arm with a condition does not count toward coverage. For example:

```text
error: non-exhaustive pattern match: not all possible values are covered
 note: missing variants: `Mode.Slow`; add the missing arm(s) or a wildcard `_` arm
```

For `Bool`, the note names the missing `true` or `false` value.

To make a match complete, add the missing variant, cover both `true` and
`false`, or finish with `_ => ...` (or a binding) for types that accept a
catch-all.

## Result type of a match

Every arm body must produce the same type, unless an arm always exits the
program (its type is `Never`). The type of the whole `match` is that common
type.

```veyr title="match-value.veyr"
enum Value {
    Number(Int),
    Flag(Bool),
    Missing,
}

fun score(value: Value) -> Int {
    match value {
        Value.Number(n) if n > 10 => 100,
        Value.Number(n) => n,
        Value.Flag(true) => 1,
        Value.Flag(false) => 0,
        Value.Missing => panic("missing value"),
    }
}

fun main() {
    println(to_string(score(Value.Number(3))));
    println(to_string(score(Value.Flag(true))));
}
```

```text
3
1
```

`panic` returns `Never`, so the `Value.Missing` arm fits the `Int` result
without a separate value. A match with no arms has type `Never`.

An empty enum has no values, so you can match it with no arms:

```veyr title="match-empty.veyr"
enum Neverful {
}

fun impossible(value: Neverful) -> Int {
    match value {
    }
}

fun main() {
    println("ok");
}
```

```text
ok
```

## Common mistakes

- Putting two arms on one line without a comma between them. Put each arm on
  its own line, or separate them with commas.
- Leaving out an enum variant or one of `true`/`false`.
- Assuming a guarded arm covers its pattern. Add an unguarded fallback.
- Using `Enum.Variant` to build a variant that needs values, or matching a
  variant with the wrong number of inner patterns.
- Forgetting a field in a struct pattern. Every field must be listed; use `_`
  for fields you do not care about.
- Trying list patterns, range patterns, or `|` between patterns; none of these
  exist in VEYR.
- Binding the same name twice in one pattern.
- Writing `Shape::Circle` instead of `Shape.Circle` for enum patterns and
  values.

## Related

- [Enums](/docs/language/enums/) explains the types that `match` works with
  best.
- [Structs](/docs/language/structs/) covers struct patterns in context.
- [Blocks and expressions](/docs/language/blocks/) explains arm body blocks.
- [Operators](/docs/language/operators/) covers comparisons and logic used in
  guards.
- [Panics and assertions](/docs/language/panics/) explains `panic` as a
  `Never` expression.
