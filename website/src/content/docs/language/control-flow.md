---
title: If and else
description: "Use if, else, and else if to choose between branches in VEYR, and see how if works as an expression that returns a value."
category: Language
order: 37
---

`if` chooses between branches based on a condition. In VEYR, `if` is an
expression, so it can be used as a statement or produce a value.

## Basic `if`

The condition goes between `if` and the opening brace. It must have type
`Bool`. Braces are required around each branch.

```veyr title="if.veyr"
fun main() {
    let ready = true;
    if ready {
        println("ready");
    }
}
```

```text
ready
```

You may wrap the condition in parentheses, but it is not required:

```veyr title="if-parens.veyr"
fun main() {
    let n = 3;
    if (n > 2) {
        println("bigger");
    }
}
```

```text
bigger
```

There is no `then` keyword and no `elsif` spelling. Write `else if` for a
chain.

## `if` as a value

When both branches produce a value of the same type, the whole `if` produces
that value. This is useful for choosing a result without a separate variable:

```veyr title="if-value.veyr"
fun max(a: Int, b: Int) -> Int {
    if a > b {
        a
    } else {
        b
    }
}

fun main() {
    println(to_string(max(3, 9)));
    println(to_string(max(12, 9)));
}
```

```text
9
12
```

The branch blocks follow the [block value rules](/docs/language/blocks/): the
last expression without a trailing `;` is the branch's value. Put `;` after an
expression (or add another statement) when the branch should produce `Unit`.

## `else` and `else if`

`else` runs when the condition is `false`. Use `else if` to test more
conditions in order:

```veyr title="if-else-chain.veyr"
fun classify(n: Int) -> String {
    if n < 0 {
        "negative"
    } else if n == 0 {
        "zero"
    } else {
        "positive"
    }
}

fun main() {
    println(classify(-2));
    println(classify(0));
    println(classify(5));
}
```

```text
negative
zero
positive
```

The first true condition wins. Earlier branches are checked before later ones.
The final `else` is optional, but if you leave it out the `if` cannot produce a
normal value.

## Type rules

The rules are simple:

- The condition must be `Bool`. There is no truthiness: `if 1 { ... }` is an
  error.
- Every branch block must use braces.
- With `else`, both branches must produce the same type, unless one branch
  always exits (has type `Never`).
- Without `else`, the `then` branch must produce `Unit` or `Never`, because
  there is no value to use when the condition is false.

An `if` without `else` cannot return a value:

```veyr title="if-without-else.veyr"
fun main() {
    let n = 3;
    if n > 0 {
        println("positive");
    }
}
```

```text
positive
```

The following is an error because the missing `else` means the result would
sometimes be missing:

```text
error: `if` without `else` must produce `Unit`, but the `then` branch produces `Int`
 --> bad.veyr:2:13
  |
2 |     let x = if true { 1 };
  |             ^^^^^^^^^^^^^^
```

A branch that always exits is allowed without `else`, because it never needs to
produce a value:

```veyr title="early-return.veyr"
fun absolute(n: Int) -> Int {
    if n < 0 {
        return -n;
    }
    n
}

fun main() {
    println(to_string(absolute(-5)));
    println(to_string(absolute(5)));
}
```

```text
5
5
```

Here the `then` branch has type `Never` because it returns early, so an `else`
is not needed. `panic` and `break`/`continue` also have type `Never` inside
their allowed contexts.

## Using `if` as a statement

Statements end at a newline or `;`, so an `if` block used as a statement does
not need a semicolon after `}`. If the `if` is the final expression of a block
whose value is needed, leave `;` out after the closing brace and use the branch
values.

```veyr title="if-statement.veyr"
fun main() {
    var score = 65;
    if score >= 60 {
        println("pass");
    } else {
        println("try again");
    }
    score = 80;
    if score >= 60 {
        println("pass");
    }
}
```

```text
pass
pass
```

## Nesting and blocks

An `if` can appear inside another `if`, in a loop, in a function call, or
anywhere a value is allowed. Since every branch has braces, nesting stays
clear.

```veyr title="nested-if.veyr"
fun label(n: Int) -> String {
    if n >= 0 {
        if n == 0 {
            "origin"
        } else {
            "right"
        }
    } else {
        "left"
    }
}

fun main() {
    println(label(0));
    println(label(-1));
}
```

```text
origin
left
```

## Common mistakes

- Using a number or string as a condition. Compare it instead:
  `if count > 0 { ... }`.
- Leaving out braces around a branch.
- Using an `if` without `else` as a value. Give both branches equal result
  types, or use `return`/`panic` in a branch that always exits.
- Putting a semicolon after a branch value inside the braces. That turns it
  into a statement and makes the block produce `Unit`.
- Writing `else` without a matching `if`.

## Related

- [Blocks and expressions](/docs/language/blocks/) covers semicolons and block
  values.
- [Loops](/docs/language/loops/) covers `while`, `break`, and `continue`.
- [Operators](/docs/language/operators/) covers conditions and logic.
- [Pattern matching](/docs/language/pattern-matching/) handles choices between
  more than two cases.
