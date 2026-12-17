---
title: Panics and assertions
description: "How to stop a VEYR program on purpose with panic and assert, and which runtime checks can stop execution early."
category: Language
order: 48
---

VEYR checks types and names before running a program, so most mistakes are
reported as compile errors. Some problems can only be found while the program
runs, such as an index outside a list or a missing file. When a program
cannot continue safely, it stops with a panic and a message on the error
output.

## `panic`

`panic(message)` takes a `String` and never returns. Its type is `Never`. It
writes `panic: ` followed by the message and a new line to the error output,
then stops the program.

```veyr title="panic-branch.veyr"
fun half_even(n: Int) -> Int {
    if n % 2 != 0 {
        panic("expected an even number");
    }
    n / 2
}

fun main() {
    println(to_string(half_even(8)));
}
```

```text
4
```

In this program, the panic branch is not taken, so the program prints `4` and
exits normally. If the branch is taken, the output is:

```text
panic: expected an even number
```

and the program stops with status `134` on Linux. Nothing after the panic
runs. A `panic` call does not need to be followed by more code, because the
compiler knows it never returns.

Because `Never` fits any expected type, `panic` can be used where a value is
required:

```veyr title="panic-value.veyr"
enum Lookup {
    Found(Int),
    Missing,
}

fun value(lookup: Lookup) -> Int {
    match lookup {
        Lookup.Found(n) => n,
        Lookup.Missing => panic("missing value"),
    }
}

fun main() {
    println(to_string(value(Lookup.Found(9))));
}
```

```text
9
```

`panic` accepts any `String`, including text built at runtime with
`to_string`:

```veyr title="panic-message.veyr"
fun check_positive(n: Int) -> Int {
    if n <= 0 {
        panic("n must be positive, got " + to_string(n));
    }
    n
}

fun main() {
    println(to_string(check_positive(3)));
}
```

```text
3
```

If `check_positive(0)` were called, it would print
`panic: n must be positive, got 0` and stop.

## `assert`

`assert(condition)` takes a `Bool`. When the condition is `true`, it does
nothing. When it is `false`, it writes `assertion failed` to the error output
and stops the program with status `134`.

```veyr title="assert-ok.veyr"
fun average(a: Int, b: Int) -> Int {
    assert(a >= 0);
    assert(b >= 0);
    (a + b) / 2
}

fun main() {
    println(to_string(average(4, 8)));
}
```

```text
6
```

A failed assertion prints:

```text
assertion failed
```

Notice that this message does not include a custom message. If you want to
explain why a condition failed, use an `if` with `panic("your message")`
instead. `assert` is best for internal assumptions that should always hold in a
correct program.

Assertions run every time the call is executed. The `--release` option does
not remove them.

## Runtime checks that stop the program

Several built-ins check their arguments while the program runs. When a check
fails, the program stops with a `panic: ...` message in the same way as an
explicit `panic` call.

| Situation | Message on the error output |
| --- | --- |
| `list_get` or `list_set` with an index below `0` or at least `len(list)` | `panic: list index out of range` |
| `list_pop` on an empty list | `panic: pop from empty list` |
| `byte_at` with an index below `0` or at least `len(s)` | `panic: byte index out of range` |
| `slice` when `start < 0`, `end < start`, or `end > len(s)` | `panic: slice range out of bounds` |
| `byte_to_string` with a value outside `1..255` | `panic: byte value out of range` |
| `arg` with an index outside `0..arg_count() - 1` | `panic: argument index out of range` |
| `read_file` cannot open or read the file | `panic: failed to open file for reading` or `panic: failed to read file` |
| `read_file` finds a NUL byte in the file | `panic: file contains NUL byte` |
| `write_file` fails to open, write, or close | `panic: failed to open file for writing`, `panic: failed to write file`, or `panic: failed to close file after writing` |

These checks happen at runtime, so the compiler cannot tell in advance that a
call will stop. For example, this program compiles, but stops before printing
anything:

```veyr title="panic-list.veyr"
fun main() {
    let xs: List<Int> = list();
    println(to_string(list_get(xs, 0)));
}
```

Its error output is:

```text
panic: list index out of range
```

You can avoid such stops by checking first where possible:

```veyr title="list-safe.veyr"
fun main() {
    let xs: List<Int> = list();
    push(xs, 10);
    if len(xs) > 0 {
        println(to_string(list_get(xs, 0)));
    }
}
```

```text
10
```

## Integer division and machine traps

Whole-number division and remainder have special edge cases:

- Dividing or taking `%` by zero with `Int` does not produce a normal VEYR
  panic message. It stops at the machine level as a hardware trap.
- `INT64_MIN / -1` and `INT64_MIN % -1` have the same machine-level problem
  because the result cannot fit in `Int`.

Check the divisor first when it can be zero:

```veyr title="div-safe.veyr"
fun safe_div(a: Int, b: Int) -> Int {
    if b == 0 {
        panic("division by zero");
    }
    a / b
}

fun main() {
    println(to_string(safe_div(9, 3)));
}
```

```text
3
```

Floating-point division is different: dividing a `Float` by `0.0` follows the
usual IEEE 754 rules and can produce infinity or `NaN` without stopping the
program. There is no `NaN` or infinity literal or check built in.

## No catching or recovery

VEYR has no `try`, `catch`, exceptions, or error return type built in. Once a
panic, failed assertion, or runtime check triggers, the program stops and
cannot run cleanup code. Design functions to check conditions before calling
an operation that can stop:

- check `len(list)` before indexing when the index is not known to be valid;
- check `arg_count()` before reading an argument;
- check that a divisor is not zero before whole-number division;
- validate values and return a result or stop with a clear `panic` message.

If an operation such as `read_file` fails, the whole program stops; there is no
built-in way to recover from an I/O error.

## Common mistakes

- Using `assert` when you need a custom explanation. Use
  `if not condition { panic("message"); }` instead.
- Expecting a panic to be catchable or to be skipped in `--release` builds.
- Assuming a failed check returns a value. The expression never returns.
- Forgetting to check a list length or `arg_count()` before indexing.
- Dividing whole numbers by zero and expecting a normal panic message; it is a
  machine trap with no language-level message.
- Trying to use `Unit` as a result of `panic`. The type is `Never`, which fits
  any expected type.

## Related

- [Built-in functions](/docs/language/builtins/) lists `panic`, `assert`, and
  the checked built-ins.
- [Lists](/docs/language/lists/) explains list bounds and popping.
- [Text and bytes](/docs/language/text/) explains byte and file errors.
- [Blocks and expressions](/docs/language/blocks/) explains `Never`.
- [Commands](/docs/reference/cli/) covers exit codes and running programs.
