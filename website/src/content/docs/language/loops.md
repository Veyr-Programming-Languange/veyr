---
title: Loops
description: "Repeat code in VEYR with while and for loops, walk ranges and lists, and control iteration using break and continue."
category: Language
order: 38
---

VEYR has two loop forms. `while` repeats a block as long as a `Bool` condition
is true. `for` visits each value of an integer range or a list. Both support
`break` to leave early and `continue` to skip the rest of the current pass.

## `while` loops

The shape is:

```text
while condition {
    ...
}
```

The condition must have type `Bool`, and braces are required around the body.
Parentheses around the condition are allowed but not needed.

```veyr title="while.veyr"
fun main() {
    var i = 1;
    while i <= 3 {
        println(to_string(i));
        i = i + 1;
    }
}
```

```text
1
2
3
```

The condition is checked before every pass. If it is `false` at the start, the
body never runs:

```veyr title="skip-loop.veyr"
fun main() {
    var i = 10;
    while i < 5 {
        println("never");
        i = i + 1;
    }
    println("done");
}
```

```text
done
```

The body is checked as `Unit`. It should use statements such as assignments,
calls, and `if` blocks. Do not leave a plain value expression at the end of the
loop body. Because `while` itself produces `Unit`, you cannot use a loop as a
value.

## Counting with a changeable variable

Most loops need a counter declared before the loop with `var`. Declaring the
counter inside the body resets it on every pass:

```veyr title="counter-scope.veyr"
fun main() {
    var count = 0;
    while count < 4 {
        count = count + 1;
    }
    println(to_string(count));
}
```

```text
4
```

There is no `loop` keyword and no `do ... while` loop in VEYR.

## `for` loops

`for` visits an integer range or every element of a list:

```text
for i in start..end {
    ...
}

for i in start..=end {
    ...
}

for value in list {
    ...
}
```

```veyr title="for.veyr"
fun main() {
    for i in 0..4 {
        print(to_string(i))
    }
    println("")

    for i in 1..=3 {
        print(to_string(i))
    }
    println("")

    let names: List<String> = list()
    names.push("Ada")
    names.push("Bob")
    for name in names {
        println("hello, {name}")
    }
}
```

```text
0123
123
hello, Ada
hello, Bob
```

Rules for `for`:

- `start..end` counts from `start` up to, but not including, `end`.
  `start..=end` includes `end`.
- Both bounds must be `Int`. They are evaluated once, before the first pass.
- Ranges count upward. If `start >= end` for `..`, or `start > end` for `..=`,
  the body runs zero times. There is no step syntax and no reverse range.
- `for value in list` visits the list values in order from index `0`. The loop
  variable has the list's element type, which must not be `Unit`.
- The loop variable is a new immutable binding scoped to the loop body. Use
  `var current = value` if you need a changeable copy.
- The body is checked as `Unit`, like a `while` body. A loop is used as a
  statement and produces `Unit`.
- `break` and `continue` work in `for` loops. `continue` in a range loop still
  moves to the next value; the next range bound is not skipped.
- The list expression is evaluated once. The loop uses the list length from
  when the loop starts, so pushing new values inside the body does not extend
  the current loop.

## `break`

`break` leaves the nearest `while` or `for` loop immediately. Code after
`break` in the same pass is skipped.

```veyr title="break.veyr"
fun main() {
    var n = 1;
    while true {
        n = n * 2;
        if n > 10 {
            break;
        }
    }
    println(to_string(n));
}
```

```text
16
```

`while true` is the usual way to write a loop that runs until something inside
it decides to stop. Make sure every path has a way out, such as `break` or
`return`.

## `continue`

`continue` skips the rest of the current pass and jumps back to check the
condition again. The counter update must happen before `continue`, or the loop
may never make progress.

```veyr title="continue.veyr"
fun main() {
    var i = 0;
    while i < 6 {
        i = i + 1;
        if i == 2 {
            continue;
        }
        if i == 5 {
            break;
        }
        println(to_string(i));
    }
}
```

```text
1
3
4
```

Both `break` and `continue` have type `Never`, so they are allowed inside an
`if` branch without an `else`. They are only allowed inside a `while` or `for`
loop:

```text
error: `break` is only allowed inside a loop
 --> bad.veyr:2:5
  |
2 |     break;
  |     ^^^^^
```

## Nested loops

`break` and `continue` always affect the nearest `while` or `for` loop. In a
loop inside a loop, an inner `break` does not leave the outer loop.

```veyr title="nested-loops.veyr"
fun main() {
    var row = 0;
    while row < 2 {
        var col = 0;
        while col < 3 {
            col = col + 1;
            if col == 2 {
                continue;
            }
            println(to_string(row) + ":" + to_string(col));
        }
        row = row + 1;
    }
}
```

```text
0:1
0:3
1:1
1:3
```

To leave both loops from inside the inner loop, use `return` in a function or a
`var` flag decided by the outer loop:

```veyr title="find-pair.veyr"
fun find_pair() -> Int {
    var i = 0;
    while i < 5 {
        var j = 0;
        while j < 5 {
            if i * j == 6 {
                return i * 10 + j;
            }
            j = j + 1;
        }
        i = i + 1;
    };
    -1
}

fun main() {
    println(to_string(find_pair()));
}
```

```text
23
```

VEYR has no loop labels, so `break 'outer` is not available.

## Loops with lists and strings

Use `for` to visit list values; use `len(list)` and `list_get(list, i)` (or
`list.get(i)`) when you need the index. `push` adds values, and `+` joins
strings:

```veyr title="list-loop.veyr"
fun main() {
    let squares: List<Int> = list()
    for i in 0..4 {
        squares.push(i * i)
    }

    var out = ""
    var first = true
    for value in squares {
        if not first {
            out = out + ", "
        }
        out = out + to_string(value)
        first = false
    }
    println(out)
}
```

```text
0, 1, 4, 9
```

`len` returns the number of values in a list. List indexing starts at `0`, and
`list_get` / `list.get` stop the program if the index is out of range. See
[Lists](/docs/language/lists/) for all list operations and method shortcuts.

## Early exit with `return`

A `return` inside a loop exits the whole function, not just the loop. This is
often cleaner than using a flag to leave nested loops.

```veyr title="first-big-square.veyr"
fun first_square_above(limit: Int) -> Int {
    var i = 0;
    while i < 100 {
        if i * i > limit {
            return i;
        }
        i = i + 1;
    };
    -1
}

fun main() {
    println(to_string(first_square_above(30)));
}
```

```text
6
```

## Common mistakes

- Forgetting to update the counter, which can make the loop run forever.
- Updating the counter after `continue`, so the loop repeats without progress.
- Declaring the counter inside the loop body and then expecting it to keep its
  value on the next pass.
- Trying to change the `for` loop variable. It is immutable; bind a `var`
  local if you need a changeable copy.
- Forgetting that `0..4` stops before `4`; use `0..=4` to include it.
- Using `break` or `continue` outside a `while` or `for` loop.
- Putting a value expression at the end of the loop body instead of a
  statement.
- Expecting `break` inside an inner loop to also leave the outer loop.

## Related

- [If and else](/docs/language/control-flow/) is used for conditions inside
  loops.
- [Blocks and expressions](/docs/language/blocks/) covers loop bodies and
  scopes.
- [Lists](/docs/language/lists/) explains list values, indexing, and methods.
- [Variables](/docs/language/variables/) explains `var` and assignment.
- [Lists](/docs/language/lists/) covers length and indexing.
- [Functions](/docs/language/functions/) explains returning early from a loop.
