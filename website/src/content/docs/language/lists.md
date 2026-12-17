---
title: Lists
description: "Create and work with growable List<T> values in VEYR: indexing, length, nesting, push, pop, and built-in list functions."
category: Language
order: 43
---

`List<T>` is a growable, ordered sequence of values that all have the same
type `T`. Lists are built into the language through the type `List<T>` and a
set of built-in functions. They are useful when you do not know the number of
values in advance or need to add, replace, and remove items. List operations
can be written as functions (`push(xs, 1)`) or as methods (`xs.push(1)`).

## Creating a list

There are no list literal brackets in VEYR. Create an empty list with `list()`,
and tell the compiler what kind of values it will hold using a type note or
another place that expects a certain list type.

```veyr title="list-create.veyr"
fun main() {
    let numbers: List<Int> = list();
    let words: List<String> = list();
    push(numbers, 10);
    push(numbers, 20);
    push(words, "one");
    push(words, "two");
    println(to_string(len(numbers)));
    println(to_string(len(words)));
}
```

```text
2
2
```

The element type can also come from an expected type, such as a parameter or
return type:

```veyr title="list-expected.veyr"
fun empty_numbers() -> List<Int> {
    list()
}

fun count(values: List<Int>) -> Int {
    len(values)
}

fun main() {
    let xs = empty_numbers();
    println(to_string(count(xs)));
    println(to_string(count(list())));
}
```

```text
0
0
```

Calling `list()` where the element type is not known is an error:

```text
error: cannot infer the element type of `list()`; add a type annotation like `let xs: List<Int> = list();`
```

`List<Unit>` is not supported. `Unit` values do not exist at runtime, so they
cannot be stored in a list. Every other type works, including structs, enums,
strings, numbers, Booleans, and nested lists.

## List operations

| Operation | Method form | What it does |
| --- | --- | --- |
| `list()` | — | Creates an empty list; needs a known element type |
| `push(list, value)` | `list.push(value)` | Adds a value to the end |
| `list_get(list, index)` | `list.get(index)` or `list.list_get(index)` | Reads the value at `index` |
| `list_set(list, index, value)` | `list.set(index, value)` or `list.list_set(index, value)` | Replaces the value at `index` |
| `list_pop(list)` | `list.pop()` or `list.list_pop()` | Removes and returns the last value |
| `len(list)` | `list.len()` | Number of values currently in the list |
| `join(list)` | `list.join()` | Joins all strings into one string |

Indices start at `0`. `len(list)` is the number of values, so the last valid
index is `len(list) - 1`. An empty list has length `0` and no valid index.

`list_get` / `get` and `list_set` / `set` need a valid index. `list_pop` /
`pop` needs at least one value. A wrong index does not return a default value:
the program stops with a runtime error.

```veyr title="list-ops.veyr"
fun main() {
    var xs: List<Int> = list()
    xs.push(10)
    xs.push(20)
    xs.push(30)

    println(to_string(xs.len()))
    println(to_string(xs.get(1)))

    xs.set(1, 99)
    println(to_string(xs.get(1)))

    let last = xs.pop()
    println(to_string(last))
    println(to_string(xs.len()))
}
```

```text
3
20
99
30
2
```

`len` also works on `String`, where it counts bytes. Lists and strings have
different types; see [Text and bytes](/docs/language/text/) for text
operations.

Method calls are general: `value.name(args)` means `name(value, args)`. The
short list methods `get`, `set`, and `pop` map to `list_get`, `list_set`, and
`list_pop` unless your program defines a function with that short name. Other
method names, such as `push`, `len`, and `join`, map to the function or builtin
with the same name.

## Joining strings

`join(list)` takes a `List<String>` and returns one `String` containing all
the values in order, with nothing added between them. Join with a separator
by building the result yourself.

```veyr title="list-join.veyr"
fun main() {
    let parts: List<String> = list()
    parts.push("a")
    parts.push("b")
    parts.push("c")
    println(parts.join())
}
```

```text
abc
```

If you want commas between values, use `join` for the values and add
separators in a loop, or add the separator string between values as you push:

```veyr title="list-join-separated.veyr"
fun main() {
    let names: List<String> = list()
    names.push("Ada")
    names.push("Bob")
    names.push("Cy")

    var text = ""
    var first = true
    for name in names {
        if not first {
            text = text + ", "
        }
        text = text + name
        first = false
    }
    println(text)
}
```

```text
Ada, Bob, Cy
```

## Walking a list with a loop

Use `for value in list` to visit every value, or `for i in 0..len(list)` when
you need the index. `while` is still useful when the loop is driven by a more
complex condition.

```veyr title="list-loop.veyr"
fun main() {
    let squares: List<Int> = list()
    squares.push(1)
    squares.push(4)
    squares.push(9)

    var total = 0
    for value in squares {
        total = total + value
    }
    println(to_string(total))
}
```

```text
14
```

`for` builds a list from computed values too:

```veyr title="list-build.veyr"
fun main() {
    let evens: List<Int> = list()
    for n in 0..=8 {
        if n % 2 == 0 {
            evens.push(n)
        }
    }
    for i in 0..len(evens) {
        println(to_string(evens.get(i)))
    }
}
```

```text
0
2
4
6
8
```

## Lists of structs and enums

A list's element type can be any struct or enum type you have defined. Use
`.` to read fields of an element returned by `list_get`.

```veyr title="list-struct.veyr"
struct Item {
    name: String,
    count: Int,
}

fun main() {
    let items: List<Item> = list()
    items.push(Item { name: "pen", count: 3 })
    items.push(Item { name: "book", count: 2 })

    var total = 0
    for item in items {
        println("{item.name}: {item.count}")
        total = total + item.count
    }
    println("total: {total}")
}
```

```text
pen: 3
book: 2
total: 5
```

Enums work the same way, and the values can be matched later:

```veyr title="list-enum.veyr"
enum Shape {
    Square(Int),
    Circle(Int),
}

fun area(shape: Shape) -> Int {
    match shape {
        Shape.Square(side) => side * side,
        Shape.Circle(radius) => 3 * radius * radius,
    }
}

fun main() {
    let shapes: List<Shape> = list()
    shapes.push(Shape.Square(4))
    shapes.push(Shape.Circle(3))

    var total = 0
    for shape in shapes {
        total = total + area(shape)
    }
    println(to_string(total))
}
```

```text
43
```

## Nested lists

The element type of a list can be another list. Each inner list still needs
its own element type, which can be written with nested angle brackets.

```veyr title="list-nested.veyr"
fun main() {
    let grid: List<List<Int>> = list();

    let row0: List<Int> = list();
    push(row0, 1);
    push(row0, 2);

    let row1: List<Int> = list();
    push(row1, 3);
    push(row1, 4);

    push(grid, row0);
    push(grid, row1);

    println(to_string(len(grid)));
    println(to_string(list_get(list_get(grid, 1), 0)));
}
```

```text
2
3
```

## Shared lists

A list value lives on the heap. Assigning a list to another name shares the
same list; it does not copy the values. Changes made through one name are
visible through the other.

```veyr title="list-sharing.veyr"
fun add_one(values: List<Int>) {
    push(values, 1);
}

fun main() {
    let xs: List<Int> = list();
    let ys = xs;
    push(xs, 10);
    add_one(ys);
    println(to_string(len(xs)));
    println(to_string(list_get(ys, 1)));
}
```

```text
2
1
```

`let` stops the name `xs` from being assigned a different list, but it does
not freeze the list contents. `push`, `list_set`, and `list_pop` change the
list itself. That is why `push(xs, 1)` works on a `let` list. Assignment to a
list name still needs `var`:

```veyr title="list-reassign.veyr"
fun main() {
    var xs: List<Int> = list();
    push(xs, 1);
    xs = list();
    push(xs, 2);
    println(to_string(len(xs)));
}
```

```text
1
```

Lists are cleaned up automatically when nothing can reach them anymore. There
is no `free` call and no lifetime annotation. See
[Automatic memory](/docs/architecture/memory/).

## Things lists do not support

- No list literal syntax such as `[1, 2, 3]`; use `list()` and `push`.
- No `xs[0]` index syntax; use `list_get`, `list_set`, and `list_pop` (or
  the `get`, `set`, and `pop` methods).
- No `+` to combine lists or `*` to repeat them.
- No `==` or `!=`; compare lengths and values with a loop if needed.
- No `println(xs)` or `to_string(xs)`; print elements one at a time.
- No `List<Unit>`.
- `for` loops and method calls are supported, but there are no iterator
  methods such as `map` or `filter`, and no list slicing or `sort` functions.

## Common mistakes

- Calling `list()` without a type note or an expected type. Write
  `let xs: List<Int> = list();`.
- Indexing with `xs[0]`. Use `xs.get(0)` or `list_get(xs, 0)`.
- Forgetting that an index must be less than `len(xs)`. Check with
  `index < len(xs)` before reading when the length is not known.
- Calling `list_pop` on an empty list.
- Expecting `let ys = xs;` to copy the list. It shares it; use a loop with
  `push` to make an independent copy.
- Pushing a value with the wrong type. `push` expects the list's element type.
- Using a list in `match` patterns; list patterns are not supported.

## Related

- [Built-in functions](/docs/language/builtins/) lists every built-in,
  including the list functions.
- [Loops](/docs/language/loops/) shows how to walk a list with `for` and `while`.
- [Variables](/docs/language/variables/) explains shared heap values.
- [Text and bytes](/docs/language/text/) explains `join`, `len`, and string
  byte handling.
- [Automatic memory](/docs/architecture/memory/) explains list cleanup.
