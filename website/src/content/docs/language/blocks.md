---
title: Blocks and expressions
description: "How blocks, statements, newlines, optional semicolons, block values, scopes, and the Never type work in VEYR programs."
category: Language
order: 36
---

A block is code inside braces `{ ... }`. Blocks are used for function bodies,
branches of `if`, loop bodies, match arms, and anywhere you want to group a few
statements and maybe produce a value.

## Statements in a block

A block contains zero or more statements and may end with one expression as its
result. The common statement forms are:

| Form | Example | How it ends |
| --- | --- | --- |
| Declaration | `let x = 1` or `var x = 1` | Newline, `;`, or `}` |
| Assignment | `x = 2` or `point.x = 2` | Newline, `;`, or `}` |
| Expression statement | `println("hi")` or `f()` | Newline, `;`, or `}` |
| Block-like statement | `if ok { ... }`, `while go { ... }`, `match x { ... }`, `{ ... }` | Its closing `}` |
| Local group | `group temp { let n = 1 }` | Its closing `}` |

Statements are checked in order. A value declared earlier in a block can be
used by later statements in the same block.

## Block values

A block can produce a value. Write the final expression without a semicolon,
right before the closing brace `}`. That value becomes the block's value:

```veyr title="block-value.veyr"
fun main() {
    let total = {
        let a = 1;
        let b = 2;
        a + b
    };
    println(to_string(total));
}
```

```text
3
```

If the block has no final expression, or its final expression is followed by
`;`, its value is `Unit`:

```veyr title="unit-block.veyr"
fun show(n: Int) {
    println(to_string(n));
}

fun main() {
    let result = {
        show(10);
    };
    let same = result == ();
    println(to_string(same));
}
```

```text
10
true
```

A final expression may be followed by a newline before `}`. Anything else after
it on the same line causes a parse error:

```text
error: expected `;`, a newline, or `}` after expression, found `let`
  --> bad.veyr:4:15
  |
4 |         a + 1 let b = 2;
  |               ^^^
  = note: statements end at a newline or `;`; semicolons are optional
```

## Statement endings

A newline ends a statement. A semicolon `;` is an optional shorter terminator
that does the same job, so both of these blocks are the same:

```text
let a = 1
let b = 2
a + b

let a = 1; let b = 2; a + b
```

A block-like expression used as a statement needs no terminator because its
closing `}` already shows where it ends. Writing a semicolon after it is
allowed but unnecessary.

```veyr title="statements.veyr"
fun main() {
    var i = 0
    while i < 2 {
        i = i + 1
    }
    if true {
        println("always")
    }
}
```

```text
always
```

Long expressions can span lines. A newline is ignored inside call parentheses,
after a comma, or after a binary operator. A line that begins with a binary
operator or `.` continues the expression above it:

```veyr title="multiline.veyr"
fun main() {
    let total = 1 +
        2 * 3
    let text = "value"
        + ": "
        + to_string(total)
    let shifted = "abc"
        .len()
    println(text)
    println("length: {shifted}")
}
```

```text
value: 7
length: 3
```

Two ordinary statements on the same line need a separator. Leaving one out
reports a helpful error:

```text
error: expected `;`, a newline, or `}` after expression, found `let`
 note: statements end at a newline or `;`; semicolons are optional
```

## Blocks are expressions

Because a block can produce a value, it can be used wherever a value is
expected:

```veyr title="blocks-as-values.veyr"
fun main() {
    let doubled = {
        let base = 21;
        base * 2
    };
    println(to_string(doubled));
}
```

```text
42
```

The body of a function with a return type is itself a block whose final
expression is returned:

```veyr title="function-body.veyr"
fun clamp(n: Int, low: Int, high: Int) -> Int {
    if n < low {
        low
    } else if n > high {
        high
    } else {
        n
    }
}

fun main() {
    println(to_string(clamp(15, 0, 10)));
}
```

```text
10
```

Here the whole body is a block, and the `if` expression is its final value.
There is no `return` needed. See
[Functions](/docs/language/functions/) for early returns.

## Scopes

Every block creates a new scope. A value declared inside a block is visible in
that block and nested blocks, but not after the block closes. Inner blocks can
reuse a name from an outer block; this is called shadowing.

```veyr title="scopes.veyr"
fun main() {
    let name = "outer";
    {
        let name = "inner";
        println(name);
    }
    println(name);
}
```

```text
inner
outer
```

A block can also declare a local [group](/docs/language/groups/). Its members
are set up each time the block is reached.

## Blocks that never finish

A block that always leaves early has type `Never`. This includes blocks whose
last statement is `return`, `break`, `continue`, or a call to `panic`, and
branches where every path does that.

`Never` fits any expected type, which makes it safe in a branch that cannot
return a normal value:

```veyr title="never-block.veyr"
fun fail(message: String) -> Int {
    panic(message)
}

fun main() {
    let ok = true;
    let value = if ok {
        7
    } else {
        {
            fail("not ready")
        }
    };
    println(to_string(value));
}
```

```text
7
```

`break` and `continue` have type `Never` too, but they can only be used inside
a `while` loop. See [Loops](/docs/language/loops/).

## Common block mistakes

- Putting two statements on one line without `;` between them. Put each
  statement on its own line, or separate them with `;`.
- Putting code after the final expression. The final expression must be last
  in the block.
- Expecting a block ending in `;` to produce a value. A trailing semicolon
  makes that expression a statement, so the block produces `Unit`.
- Trying to use a variable after the block where it was declared.

## Related

- [Variables](/docs/language/variables/) explains declarations and shadowing.
- [Functions](/docs/language/functions/) explains function body blocks.
- [If and else](/docs/language/control-flow/) uses blocks in branches.
- [Loops](/docs/language/loops/) uses blocks as loop bodies.
- [Pattern matching](/docs/language/pattern-matching/) uses blocks as match
  arm bodies.
