---
title: Built-in functions
description: "Reference for VEYR built-in functions for printing, conversion, assertions, file access, strings, lists, and program arguments."
category: Language
order: 45
---

Built-in functions are always available. You do not import them or declare
them; write their names directly in any function. Built-in names are reserved,
so you cannot use one as the name of a function, variable, parameter, pattern
binding, or group. Built-ins are not values and cannot be stored in a
variable or passed to another function.

The compiler checks how many arguments each call has and what types they are.
Some built-ins check ranges while the program runs and stop with a panic if a
value is invalid.

A builtin can also be called as a method on its first argument:
`n.to_string()` is `to_string(n)`, `xs.push(1)` is `push(xs, 1)`, and
`s.len()` is `len(s)`. The list-only shortcuts `get`, `set`, and `pop` map to
`list_get`, `list_set`, and `list_pop` unless your program defines a function
with that short name.

## Printing and conversion

| Builtin | Types accepted | Result | Notes |
| --- | --- | --- | --- |
| `print(value)` | `Int`, `Float`, `Bool`, `String` | `Unit` | Writes the value without a new line |
| `println(value)` | `Int`, `Float`, `Bool`, `String` | `Unit` | Writes the value followed by a new line |
| `to_string(value)` | `Int`, `Float`, `Bool`, `String` | `String` | Turns a value into text |
| `to_float(value)` | `Int` | `Float` | Converts a whole number to a decimal number |
| `len(value)` | `String` or `List<T>` | `Int` | Byte count for text; number of items for a list |

`print` and `println` do not accept `Unit`, structs, enums, or lists. The same
is true for `to_string`. To show a struct or enum, write a function that builds
a string from its parts and print that.

String interpolation (`"value: {x}"`) uses the same conversion as
`to_string`, so it accepts `Int`, `Float`, `Bool`, and `String` values.

Floats are printed and converted with the same compact format
(`%.15g` where available), so whole values often omit `.0`:

```veyr title="builtins-print.veyr"
fun main() {
    print("a");
    print("b");
    println("");
    println(42);
    println(true);
    println(to_string(false));
    println(to_string(0.1 + 0.2));
    println(to_string(to_float(3) / 2.0));
    println(to_string(1.5e3));
}
```

```text
ab
42
true
false
0.3
1.5
1500
```

`len` on a string counts bytes and on a list counts values:

```veyr title="builtins-len.veyr"
fun main() {
    println(to_string(len("café")));
    let xs: List<Int> = list();
    push(xs, 10);
    push(xs, 20);
    println(to_string(len(xs)));
}
```

```text
5
2
```

`len` does not accept numbers, Booleans, structs, or enums. Passing the wrong
type is a compile error.

## Panics and assertions

| Builtin | Signature | What it does |
| --- | --- | --- |
| `panic(message)` | `String -> Never` | Prints `panic: message` to the error output and stops |
| `assert(condition)` | `Bool -> Unit` | Does nothing when true; prints `assertion failed` and stops when false |

`panic` has type `Never`, which means the expression never produces a normal
value. It can be used anywhere, including a branch of an `if` or `match` that
needs to produce a value.

```veyr title="builtins-panic.veyr"
fun checked(value: Int) -> Int {
    if value < 0 {
        panic("negative value");
    }
    value * 2
}

fun main() {
    assert(1 + 1 == 2);
    println(to_string(checked(21)));
}
```

```text
42
```

If the `if` condition were true, this program would print the following to the
error output and stop with status `134`:

```text
panic: negative value
```

A failed `assert` has the same stopping behavior and prints `assertion failed`
to the error output instead. Assertions run every time, including after
`--release`; they are not removed in release mode. Neither `panic` nor
`assert` can be caught; see [Panics and assertions](/docs/language/panics/).

## Files and program arguments

| Builtin | Signature | What it does |
| --- | --- | --- |
| `read_file(path)` | `String -> String` | Reads the whole file as text |
| `write_file(path, contents)` | `(String, String) -> Unit` | Creates or replaces a file with the given bytes |
| `arg_count()` | `() -> Int` | Number of arguments passed to the program, not counting its name |
| `arg(index)` | `Int -> String` | One program argument |

`read_file` stops the program if the file cannot be opened or read, or if the
file contains a NUL byte. `write_file` stops the program if the file cannot be
opened, written, or closed. Writing replaces the existing contents and does
not add a trailing newline by itself.

```veyr title="builtins-files.veyr"
fun main() {
    write_file("data.txt", "hello");
    let text = read_file("data.txt");
    println(text + "!");
}
```

```text
hello!
```

`arg(index)` counts from `0` to `arg_count() - 1`. An index outside that range
stops the program with `panic: argument index out of range`. Check
`arg_count()` first when an argument is optional.

```veyr title="builtins-args.veyr"
fun main() {
    if arg_count() > 0 {
        println("first: " + arg(0));
    } else {
        println("no arguments");
    }
}
```

## Text and bytes

| Builtin | Signature | What it does |
| --- | --- | --- |
| `byte_at(s, index)` | `(String, Int) -> Int` | Returns the byte value `0..255` at a zero-based byte index |
| `slice(s, start, end)` | `(String, Int, Int) -> String` | Returns a new string with bytes from `start` up to `end` |
| `byte_to_string(value)` | `Int -> String` | Builds a one-byte string from a value in `1..255` |

Range rules and exact errors:

- `byte_at`: `index` must be at least `0` and less than `len(s)`. Otherwise
  the program stops with `panic: byte index out of range`.
- `slice`: `0 <= start <= end <= len(s)` must hold. Otherwise the program
  stops with `panic: slice range out of bounds`. Slicing an empty range at a
  valid position returns `""`.
- `byte_to_string`: `value` must be from `1` to `255`. `0` and values outside
  that range stop the program with `panic: byte value out of range`.

```veyr title="builtins-bytes.veyr"
fun main() {
    let word = "abcdef";
    println(to_string(byte_at(word, 1)));
    println(slice(word, 1, 4));
    println(byte_to_string(65) + byte_to_string(66));
}
```

```text
98
bcd
AB
```

`len` counts bytes, and slicing or byte access operates on bytes rather than
characters. See [Text and bytes](/docs/language/text/) for multi-byte Unicode
examples and loops over bytes.

## Lists

| Builtin | Signature | What it does |
| --- | --- | --- |
| `list()` | `() -> List<T>` | Creates an empty list |
| `push(list, value)` | `(List<T>, T) -> Unit` | Adds a value to the end; method form `list.push(value)` |
| `list_get(list, index)` | `(List<T>, Int) -> T` | Reads the value at `index`; also `list.get(index)` |
| `list_set(list, index, value)` | `(List<T>, Int, T) -> Unit` | Replaces the value at `index`; also `list.set(index, value)` |
| `list_pop(list)` | `List<T> -> T` | Removes and returns the last value; also `list.pop()` |
| `join(list)` | `List<String> -> String` | Joins all strings into one string; also `list.join()` |

- `list()` needs a known element type from a type note or an expected type.
- `list_get` and `list_set` stop the program with
  `panic: list index out of range` when `index` is negative or at least
  `len(list)`.
- `list_pop` stops the program with `panic: pop from empty list` when the
  list has no values.
- `join` accepts only `List<String>` and adds nothing between values.
- `len(list)` returns the number of values.

```veyr title="builtins-lists.veyr"
fun main() {
    let xs: List<Int> = list();
    push(xs, 5);
    push(xs, 6);
    list_set(xs, 0, 9);
    println(to_string(list_get(xs, 0)));
    println(to_string(len(xs)));
    println(to_string(list_pop(xs)));

    let words: List<String> = list();
    push(words, "VEYR");
    push(words, "!");
    println(join(words));
}
```

```text
9
2
6
VEYR!
```

`List<Unit>` is not supported. See [Lists](/docs/language/lists/) for a full
guide with nesting and sharing examples.

## Summary of runtime errors

| Situation | Message printed before stopping |
| --- | --- |
| `panic(message)` | `panic: message` |
| Failed `assert` | `assertion failed` |
| List index out of range | `panic: list index out of range` |
| `list_pop` on an empty list | `panic: pop from empty list` |
| `byte_at` out of range | `panic: byte index out of range` |
| Invalid `slice` range | `panic: slice range out of bounds` |
| `byte_to_string` outside `1..255` | `panic: byte value out of range` |
| `arg` index out of range | `panic: argument index out of range` |
| `read_file` open or read failure | `panic: failed to open file for reading` or `panic: failed to read file` |
| `read_file` finds a NUL byte | `panic: file contains NUL byte` |
| `write_file` failure | `panic: failed to open file for writing`, `panic: failed to write file`, or `panic: failed to close file after writing` |

## Naming rules

Built-in names cannot be used for:

- functions
- variables and parameters
- pattern bindings
- group names
- struct, enum, or group member names that conflict with nearby functions
  or types

Built-in type names (`Int`, `Float`, `Bool`, `String`, `Unit`, and `List`)
also cannot be reused for structs, enums, functions, or groups. Names
beginning with `__veyr_` are reserved for internal runtime use and should not
be defined in user programs.

## Related

- [Lists](/docs/language/lists/) is the focused guide to lists.
- [Text and bytes](/docs/language/text/) is the focused guide to strings and
  byte operations.
- [Panics and assertions](/docs/language/panics/) explains stopping a program
  and runtime checks.
- [Literals and values](/docs/language/literals/) covers printing and
  conversion of literal values.
