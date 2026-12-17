---
title: Literals and values
description: "How to write integers, floats, strings, Booleans, and Unit values in VEYR, with escapes and numeric literal formats."
category: Language
order: 32
---

A literal is a value written directly in your code. VEYR has literals for whole
numbers, decimal numbers, strings, and Booleans. The empty value `()` is also
written directly.

## Whole numbers

Whole-number literals have type `Int`, a signed 64-bit whole number. They are
written in decimal, hexadecimal, binary, or octal:

```veyr title="integers.veyr"
fun main() {
    let decimal = 1_000;
    let hex = 0x1F;
    let binary = 0b1010;
    let octal = 0o17;
    println(to_string(decimal));
    println(to_string(hex));
    println(to_string(binary));
    println(to_string(octal));
}
```

```text
1000
31
10
15
```

Rules for whole-number literals:

- `0x` or `0X` starts hexadecimal, using digits `0-9`, `a-f`, `A-F`.
- `0b` or `0B` starts binary, using only `0` and `1`.
- `0o` or `0O` starts octal, using digits `0-7`.
- A radix prefix needs at least one digit. A digit outside the chosen base is
  an error, such as `0b102`.
- Underscores are ignored, so `1_000_000` is the same as `1000000`. They can
  make long numbers easier to read.
- A literal must fit in `Int`. A number that is too large reports an error.
- Adding a suffix such as `42i64`, `1u8`, or `3.0f64` is not allowed. Numeric
  suffixes do not exist in VEYR, and the error message says so directly.

## Decimal numbers

Decimal-number literals have type `Float`, a 64-bit decimal number. They use a
decimal point, an exponent, or both:

```veyr title="floats.veyr"
fun main() {
    let a = 1.5;
    let b = 2.0;
    let c = 1e3;
    let d = 1.5e-3;
    let e = 2.5E+2;
    println(to_string(a));
    println(to_string(c));
}
```

```text
1.5
1000
```

Rules for decimal-number literals:

- A decimal point needs digits on both sides: `1.5` is valid, while `1.` and
  `.5` are not decimal literals.
- An exponent starts with `e` or `E`, may have `+` or `-`, and must have
  digits after it. `1e3` and `1.5e-3` work; `1e` is an error.
- Underscores are allowed in digit parts, such as `1_000.25`.
- There are no hexadecimal decimals and no suffixes. Write `1.0`, not `1.0f64`.
- `Int` and `Float` are different types. Use `to_float(n)` when you need a
  decimal number, for example `to_float(3) / 2.0`.

## Strings

A string literal has type `String`. It starts and ends with a double quote `"`.

```veyr title="strings.veyr"
fun main() {
    let plain = "Hello, VEYR!";
    let quoted = "She said \"hello\"";
    let path = "C:\\notes\\today.txt";
    let lines = "first\nsecond\tindented";
    println(plain);
    println(quoted);
    println(path);
    println(lines);
}
```

```text
Hello, VEYR!
She said "hello"
C:\notes\today.txt
first
second	indented
```

Supported escape sequences are:

| Escape | Result |
| --- | --- |
| `\n` | New line |
| `\r` | Carriage return |
| `\t` | Tab |
| `\\` | A backslash |
| `\"` | A double quote |
| `\'` | A single quote |
| `\{` | A literal `{` |
| `\}` | A literal `}` |

Rules for strings:

- A string cannot contain a raw line break. Use `\n` instead. A line break
  before the closing quote produces `unterminated string literal`.
- `\0` (a NUL byte) is not allowed in a string literal.
- Other escapes, such as `\u` or `\q`, are errors (`unknown escape sequence`).
- Single quotes do not need escaping unless you prefer to write `\'`.
- Text can contain Unicode characters directly, such as `"café"` or `"日本語"`.
- Strings cannot be changed after they are created. `+` joins two strings into
  a new string.
- Inside a string, `{expr}` interpolates a value into the text. See
  [String interpolation](#string-interpolation) below.
- Write `{{` or `\{` for a literal `{`, and `}}` or `\}` for a literal `}`.

### String interpolation

Write an expression inside braces inside a string literal to include its
value in the resulting text. `Int`, `Float`, `Bool`, and `String` values are
supported and converted automatically.

```veyr title="interpolation.veyr"
fun main() {
    let name = "VEYR"
    let count = 3
    println("Hello, {name}! {count} x {count} = {count * count}")
    println("braces: {{ and }} or \{ and \}")
}
```

```text
Hello, VEYR! 3 x 3 = 9
braces: { and } or { and }
```

Rules for interpolation:

- `{expr}` can contain any expression, including arithmetic and function
  calls such as `{p.x + 1}`. Nested braces inside the expression work too.
- Only `Int`, `Float`, `Bool`, and `String` can be interpolated. Structs,
  enums, lists, and `Unit` are rejected with a type error.
- An empty `{}` is an error. Write `{{` and `}}` for literal braces, or
  escape them with `\{` and `\}`.
- Interpolation is syntax only: it builds the same string concatenation as
  `+` and `to_string`, with no runtime overhead beyond those operations.

Text and byte operations are covered in [Text and bytes](/docs/language/text/).

## Booleans

`true` and `false` are the two `Bool` values. They are used in conditions and
in logic operations.

```veyr title="booleans.veyr"
fun main() {
    let ready = true;
    let finished = false;
    println(to_string(ready));
    println(to_string(finished));
}
```

```text
true
false
```

Conditions in `if` and `while` must be `Bool`. There is no truthiness rule, so
`if 1 { ... }` is a type error.

## The empty value `()`

`Unit` is the type with one value, written `()`. It means "no useful result".
Functions without a `->` return type return `Unit`, and operations such as
`println("hi")` or `push(list, value)` produce `Unit`.

```veyr title="unit.veyr"
fun hello() {
    println("hello");
}

fun main() {
    hello();
    let nothing = ();
    let same = nothing == ();
    println(to_string(same));
}
```

```text
hello
true
```

`Unit` is not printed directly: `println(())` is an error because `print` and
`to_string` accept `Int`, `Float`, `Bool`, and `String`, not `Unit`. `Unit`
also cannot be stored in a `List<Unit>`, passed as a function parameter, or
used as a group member.

## How types are chosen

A literal's type is clear from how it is written:

- `42` is `Int`, and `1.5` is `Float`.
- `"hello"` is `String`.
- `true` is `Bool`.
- `()` is `Unit`.

When you declare a value with `let x = 42;`, the compiler uses that clear
starting type. You can also write the type yourself:

```veyr title="annotations.veyr"
fun main() {
    let count: Int = 3;
    let ratio: Float = 1.5;
    let label: String = "ready";
    let ok: Bool = true;
    println(label + "? " + to_string(ok));
}
```

```text
ready? true
```

Writing a mismatched type is an error. VEYR does not convert `Int` to `Float`
or `Float` to `Int` on its own:

```text
error: type mismatch: expected `Float`, found `Int`
 --> bad.veyr:2:24
  |
2 |     let half: Float = 1 / 2;
  |                        ^^^^^
```

## Related

- [Variables](/docs/language/variables/) explains how literals are stored and
  changed.
- [Operators](/docs/language/operators/) explains what you can do with each
  kind of value.
- [Text and bytes](/docs/language/text/) explains strings and byte access.
- [Built-in functions](/docs/language/builtins/) has the full conversion and
  printing reference.
