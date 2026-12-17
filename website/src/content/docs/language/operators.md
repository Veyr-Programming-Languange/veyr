---
title: Operators
description: "How arithmetic, comparison, logic, and unary operators work and bind in VEYR, including precedence and short-circuiting."
category: Language
order: 35
---

Operators combine values into new values. VEYR has arithmetic, comparison,
logic, and unary operators, plus function calls and field access. Every
operator checks the types of its operands.

## Order of operations

From lowest priority to highest priority:

| Priority | Operators | Notes |
| --- | --- | --- |
| 1 (lowest) | `or` (`||`) | Logic or, short-circuits |
| 2 | `and` (`&&`) | Logic and, short-circuits |
| 3 | `==`, `!=` | Equality |
| 4 | `<`, `<=`, `>`, `>=` | Ordering |
| 5 | `+`, `-` | Addition and subtraction |
| 6 | `*`, `/`, `%` | Multiplication, division, remainder |
| 7 | `-`, `not` (`!`) | Unary operators |
| 8 (highest) | `f(...)`, `.field`, `.method(...)` | Calls, field access, and methods |

Binary operators evaluate from left to right. Use parentheses whenever the
order is not obvious.

```veyr title="precedence.veyr"
fun main() {
    let x = 1 + 2 * 3 - 4 / 2 % 3;
    let y = true and false or true;
    let z = 1 < 2 == true;
    println(to_string(x));
    println(to_string(y));
    println(to_string(z));
}
```

```text
5
true
true
```

The words `and`, `or`, and `not` are the primary spellings for logic. The
symbols `&&`, `||`, and `!` are accepted aliases with the same priority. For
example, `a and b` is the same as `a && b`, and `not ok` is the same as `!ok`.

## Arithmetic

| Operator | Allowed types | Result |
| --- | --- | --- |
| `+` | `Int` and `Int`, `Float` and `Float`, `String` and `String` | Sum, or joined string |
| `-` | `Int` and `Int`, `Float` and `Float` | Difference |
| `*` | `Int` and `Int`, `Float` and `Float` | Product |
| `/` | `Int` and `Int`, `Float` and `Float` | Quotient |
| `%` | `Int` and `Int` only | Remainder |

`Int` with `Int` gives `Int`, and `Float` with `Float` gives `Float`. Mixing
them is an error: write `to_float(n)` when you need to convert.

```veyr title="arithmetic.veyr"
fun main() {
    let a = 7 / 2;
    let b = -7 % 2;
    let c = "a" + "b";
    let d = 1.5 * 2.0;
    println(to_string(a));
    println(to_string(b));
    println(c);
    println(to_string(d));
}
```

```text
3
-1
ab
3
```

Notes and limits:

- Whole-number division keeps the whole part (`7 / 2` is `3`) and the
  remainder keeps the sign of the left side (`-7 % 2` is `-1`).
- `+` joins two strings. There is no `-` or `*` for strings.
- `%` is only for `Int` with `Int`. `%` on `Float` is an error.
- Dividing or taking a remainder by zero with `Int` stops the program at the
  machine level instead of raising a normal language panic. `INT64_MIN / -1`
  has the same hardware-level problem.
- `Float / 0.0` follows IEEE 754 and can produce infinity or `NaN`.
- There are no `+=`, `-=`, `*=`, `/=`, `%=`, `++`, or `--` operators. Write
  `x = x + 1;` instead.

For example, mixing `Int` and `Float` is rejected:

```text
error: operator `+` cannot be applied to `Int` and `Float`
 --> bad.veyr:2:12
  |
2 |     let x = 1 + 1.5;
  |            ^^^^^^^
```

## Comparisons and equality

Ordering operators `<`, `<=`, `>`, and `>=` compare two values of the same
number type:

- `Int` with `Int` gives `Bool`
- `Float` with `Float` gives `Bool`
- Strings and other types cannot use ordering operators

Equality operators `==` and `!=` work with `Int`, `Float`, `Bool`, `String`,
and `Unit`, as long as both sides have the same type. Structs, enums, and lists
cannot be compared with `==` or `!=`; use `match` or compare their fields
instead.

```veyr title="comparisons.veyr"
fun main() {
    let x = 1 < 2;
    let y = 1 == 1;
    let z = "a" != "b";
    let u = () == ();
    println(to_string(x));
    println(to_string(y));
    println(to_string(z));
    println(to_string(u));
}
```

```text
true
true
true
true
```

Comparing values of different types or comparing structs and enums is an
error:

```text
error: cannot compare `Int` and `String` with `==`
 --> bad.veyr:2:12
  |
2 |     let ok = 1 == "1";
  |            ^^^^^^^^^
```

## Logic

`and` (`&&`), `or` (`||`), and `not` (`!`) work with `Bool` values.

`and` and `or` stop early (short-circuit):

- `false and expr` does not evaluate `expr`; the result is `false`.
- `true or expr` does not evaluate `expr`; the result is `true`.

This is useful for guarding work, such as checking a list is long enough before
reading from it.

```veyr title="logical.veyr"
fun main() {
    let a = false and panic("not reached");
    let b = true or panic("not reached");
    println(to_string(a));
    println(to_string(b));
}
```

```text
false
true
```

Both operands must still have type `Bool`. `if` and `while` conditions also use
`Bool`; VEYR has no truthiness.

## Unary operators

| Operator | Operand type | Result |
| --- | --- | --- |
| `-` | `Int` or `Float` | Negative value of the same type |
| `not` (`!`) | `Bool` | Opposite Boolean |

```veyr title="unary.veyr"
fun main() {
    let a = -7;
    let b = not false;
    let c = !true;
    println(to_string(a));
    println(to_string(b));
    println(to_string(c));
}
```

```text
-7
true
false
```

There is no unary `+`. There are no bitwise operators such as `&`, `|`, `^`,
`<<`, or `>>`; a single `&` or `|` produces an error with a hint about `&&`
or `||`.

## Calls and field access

Calls and field access bind more tightly than any operator. Arguments are full
expressions separated by commas or line breaks inside the parentheses, and
field access can be chained through nested structs.

A method call puts the receiver first. `value.name(args)` means
`name(value, args)`, so `line.start.x` and `xs.push(1)` work on values:

```veyr title="methods.veyr"
struct Point {
    x: Int,
    y: Int
}

fun main() {
    let xs: List<Int> = list()
    xs.push(4)
    xs.push(7)
    println(xs.get(0) + xs.get(1))
    println(xs.len())

    let p = Point { x: 3, y: 5 }
    println(p.sum())
}

fun sum(p: Point) -> Int {
    p.x + p.y
}
```

```text
11
2
8
```

The list methods `get`, `set`, and `pop` are short names for `list_get`,
`list_set`, and `list_pop` unless a function with that short name exists.
Every other method name maps to the function or builtin with the same name.

```veyr title="postfix.veyr"
struct Point {
    x: Int,
    y: Int,
}

struct Line {
    start: Point,
    end: Point,
}

fun twice(n: Int) -> Int {
    n * 2
}

fun main() {
    let line = Line {
        start: Point { x: 1, y: 2 },
        end: Point { x: 4, y: 6 },
    };
    let n = twice(line.start.x) + line.end.y;
    println(to_string(n));
}
```

```text
8
```

## Assignment is a statement

Assignment with `=` is not an expression. It has its own statement syntax and
ends at a newline, `;`, or the closing `}` of its block. It does not produce a
value, and it cannot be nested inside another expression.

```veyr title="assignment.veyr"
fun main() {
    var total = 0;
    total = 1 + 2 * 3;
    println(to_string(total));
}
```

```text
7
```

## Related

- [Variables](/docs/language/variables/) explains assignment and fields that
  can change.
- [Blocks and expressions](/docs/language/blocks/) explains statements and
  semicolons.
- [If and else](/docs/language/control-flow/) uses comparison and logic
  results.
- [Pattern matching](/docs/language/pattern-matching/) uses guards with `&&`,
  `||`, and comparisons.
- [Built-in functions](/docs/language/builtins/) covers text and byte helpers
  for values where operators are not available.
