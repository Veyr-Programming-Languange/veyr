---
title: Enums
description: "Define choice types with enums in VEYR, create values with variants, and match every case with pattern matching."
category: Language
order: 41
---

An enum describes a value that is one of several named choices. Each choice is
called a variant, and a variant can carry values of its own. Enums are useful
for shapes, results, commands, states, and recursive structures such as trees
and lists.

## Declaring an enum

Write `enum`, a name, and variants inside braces. Variants are separated by
commas or line breaks, and a trailing comma is allowed.

```veyr title="mode.veyr"
enum Mode {
    Fast
    Slow
}

fun name(mode: Mode) -> String {
    match mode {
        Mode.Fast => "fast",
        Mode.Slow => "slow",
    }
}

fun main() {
    println(name(Mode.Fast))
    println(name(Mode.Slow()))
}
```

```text
fast
slow
```

Rules for declarations:

- Variant names are unique inside the enum.
- A variant with no values is written as a plain name, such as `Fast`; building
  it with empty parentheses, such as `Mode.Slow()`, is also allowed.
- A variant that carries values lists their types in order inside parentheses,
  separated by commas. Values are positional, not named.
- An enum may have zero variants. Such an enum has no possible values, so a
  `match` on it needs no cases.
- An enum name cannot match a built-in type, another struct or enum, a
  function, or a group.

## Variants with values

When a variant carries values, list the types after the variant name. Build the
value with `EnumName.VariantName(values...)`, using a dot `.` between the enum
and variant names:

```veyr title="shape.veyr"
enum Shape {
    Circle(Float)
    Rect(Float, Float)
    Empty
}

fun area(shape: Shape) -> Float {
    match shape {
        Shape.Circle(radius) => 3.14159 * radius * radius,
        Shape.Rect(width, height) => width * height,
        Shape.Empty => 0.0,
    }
}

fun main() {
    println(area(Shape.Circle(2.0)));
    println(area(Shape.Rect(4.0, 5.0)));
    println(area(Shape.Empty));
}
```

```text
12.56636
20
0
```

The number and types of arguments are checked. Calling a variant with too few,
too many, or wrongly typed values is an error:

```text
error: enum variant `Shape.Rect` expects 2 arguments, found 1
 --> bad.veyr:10:23
```

A variant with no values can be built with just `Shape.Empty`. Writing
`Shape.Empty()` also works. If a variant carries values, you must supply them:
`Shape.Circle` alone is not a value. The older `::` spelling (`Shape::Circle`)
is rejected with a hint to use `.`.

```veyr title="variant-values.veyr"
struct Point {
    x: Int,
    y: Int,
}

enum Shape {
    Circle(Point, Float),
    Rect(Point, Float, Float),
    Empty,
}

fun main() {
    let origin = Point { x: 0, y: 0 };
    let circle = Shape.Circle(origin, 2.0);
    let square = Shape.Rect(origin, 4.0, 5.0);
    let empty = Shape.Empty;
    println(match circle {
        Shape.Circle(_, radius) => to_string(radius),
        Shape.Rect(_, width, height) => to_string(width * height),
        Shape.Empty => "empty",
    });
    println(match square {
        Shape.Circle(_, radius) => to_string(radius),
        Shape.Rect(_, width, height) => to_string(width * height),
        Shape.Empty => "empty",
    });
    println(match empty {
        Shape.Circle(_, _) => "circle",
        Shape.Rect(_, _, _) => "rect",
        Shape.Empty => "nothing",
    });
}
```

```text
2
20
nothing
```

## Recursive enums

A variant can carry a value of its own enum type. Because enum values live on
the heap, this can describe chains, nested expressions, or trees:

```veyr title="chain.veyr"
enum Chain {
    Link(Int, Chain),
    End,
}

fun total(chain: Chain) -> Int {
    match chain {
        Chain.End => 0,
        Chain.Link(value, rest) => value + total(rest),
    }
}

fun main() {
    let chain = Chain.Link(1, Chain.Link(2, Chain.Link(3, Chain.End)));
    println(to_string(total(chain)));
}
```

```text
6
```

Memory for enum values is cleaned up automatically by the runtime's collector,
including values that point to each other. See
[Automatic memory](/docs/architecture/memory/).

## Enums cannot be compared with `==`

Enum values do not support `==` or `!=`. Use `match` instead. Exhaustiveness
checking then makes sure you did not forget a variant.

```text
error: values of type `Mode` cannot be compared with `==`
 --> bad.veyr:7:12
```

## Enums in patterns

Patterns for enum variants mirror how variants are built. A variant pattern
gives one pattern for each value the variant carries, in order.

```veyr title="enum-pattern.veyr"
enum Step {
    Done,
    Forward(Int),
    Pair(Int, Int),
}

fun value(step: Step) -> Int {
    match step {
        Step.Done => 0,
        Step.Forward(n) => n,
        Step.Pair(a, b) => a + b,
    }
}

fun main() {
    println(to_string(value(Step.Done)));
    println(to_string(value(Step.Forward(4))));
    println(to_string(value(Step.Pair(3, 5))));
}
```

```text
0
4
8
```

A variant with no values can be matched as `Step.Done` or `Step.Done()`.
Payload patterns can be nested: literals, wildcards, bindings, struct patterns,
and other enum patterns. See
[Pattern matching](/docs/language/pattern-matching/) for the complete list.

## Enums and structs together

A common pattern is an enum whose payloads are structs, or a struct that holds
an enum. Structs give names to fields; enums give names to choices.

```veyr title="event.veyr"
struct Point {
    x: Int,
    y: Int,
}

enum Event {
    Click(Point),
    Key(String),
    Quit,
}

fun describe(event: Event) -> String {
    match event {
        Event.Click(Point { x, y }) => "click at " + to_string(x) + "," + to_string(y),
        Event.Key(key) => "key " + key,
        Event.Quit => "bye",
    }
}

fun main() {
    println(describe(Event.Click(Point { x: 4, y: 9 })));
    println(describe(Event.Key("a")));
    println(describe(Event.Quit));
}
```

```text
click at 4,9
key a
bye
```

## Common mistakes

- Forgetting a value when building a variant, or passing the wrong number of
  values.
- Writing `Shape.Circle` without its radius argument when the variant expects
  one.
- Using `==` on enum values instead of `match`.
- Missing a variant in a `match`; the compiler lists the missing variant names.
- Writing named fields on a variant payload. Payload values are positional; use
  a struct inside the variant if you need named fields.
- Writing `Shape::Circle` instead of `Shape.Circle`. The `::` form was removed.

## Related

- [Data types](/docs/language/data-types/) gives the overview of all types.
- [Structs](/docs/language/structs/) covers records with named fields.
- [Pattern matching](/docs/language/pattern-matching/) covers matching every
  variant and handling nested values.
- [Variables](/docs/language/variables/) explains sharing of heap values.
- [Automatic memory](/docs/architecture/memory/) explains automatic cleanup.
