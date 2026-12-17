---
title: Functions
description: "Define and call functions in VEYR with fun, return values, forward references, recursion, parameters, and return types."
category: Language
order: 34
---

Functions are named pieces of code that take values, do work, and return a
result. Every VEYR program starts at `main`, and other functions are written at
the top level of a file.

## Defining a function

The basic shape is:

```text
fun name(parameter: Type, another: Type) -> ReturnType {
    ...
}
```

- `fun` starts a function declaration.
- Every parameter needs a name and a type.
- The `-> ReturnType` part is optional. Without it, the function returns
  `Unit`.
- The body is a block `{ ... }`.
- Functions are declared at the top level. You cannot declare a function inside
  another function.

```veyr title="functions.veyr"
fun add(a: Int, b: Int) -> Int {
    return a + b;
}

fun greet(name: String) -> String {
    "Hello, " + name + "!"
}

fun main() {
    println(to_string(add(2, 3)));
    println(greet("VEYR"));
}
```

```text
5
Hello, VEYR!
```

## Parameters

A function call must supply exactly one value for each parameter, in order,
with matching types.

```veyr title="parameters.veyr"
fun repeat(text: String, times: Int) -> String {
    var out = "";
    var i = 0;
    while i < times {
        out = out + text;
        i = i + 1;
    }
    out
}

fun main() {
    println(repeat("ab", 3));
}
```

```text
ababab
```

Parameter rules:

- Every parameter needs an explicit type.
- A parameter type cannot be `Unit`.
- Two parameters in one function cannot share a name.
- Parameters cannot be changed with assignment. Treat them as `let` values.
- A parameter name cannot be the same as a group name in scope or a built-in
  function name.
- `fn` and `func` are not function keywords. Use `fun`.

## Returning values

A function body is a block. There are two ways to produce a result:

1. Put an expression at the end of the block without a semicolon. That
   expression's value is the function's result. Semicolons are optional, so a
   newline before `}` works too.
2. Use `return expr` (the semicolon is optional) to return early from anywhere
   in the function.

```veyr title="returns.veyr"
fun square(n: Int) -> Int {
    n * n
}

fun absolute(n: Int) -> Int {
    if n < 0 {
        return -n;
    }
    n
}

fun main() {
    println(to_string(square(7)));
    println(to_string(absolute(-7)));
    println(to_string(absolute(3)));
}
```

```text
49
7
3
```

`return;` with no value is allowed only in functions that return `Unit`.
`return expr;` needs an expression whose type matches the return type. The
`return` statement ends the current function immediately.

A block that always exits, such as a branch ending in `return` or `panic`, has
type `Never`. `Never` fits any return type, so it can appear in a branch that
ends early:

```veyr title="never-return.veyr"
fun fail(message: String) -> Int {
    panic(message)
}

fun pick(ok: Bool) -> Int {
    if ok {
        10
    } else {
        fail("not ready")
    }
}

fun main() {
    println(to_string(pick(true)));
}
```

```text
10
```

Trying to return a value from a `Unit` function is an error:

```text
error: cannot return a value of type `Int` from a function that returns `Unit`
 --> bad.veyr:2:12
  |
2 |     return 1;
  |            ^
```

## Calling functions

Call a function by writing its name followed by arguments in parentheses:

```veyr title="calls.veyr"
fun area(width: Int, height: Int) -> Int {
    width * height
}

fun main() {
    let size = area(4, 5);
    println(to_string(size));
}
```

```text
20
```

The compiler checks:

- the function name exists;
- the number of arguments matches;
- each argument type matches the parameter type;
- the result is used as its declared return type.

Function names are unique. You cannot have two functions with the same name,
and you cannot define a function with a built-in name such as `len` or a type
name such as `Point`.

### Method call syntax

Any function can be called with its first argument placed before a dot. For
example, `value.name(args)` is the same call as `name(value, args)`:

```veyr title="methods.veyr"
fun greet(name: String, punctuation: String) -> String {
    "Hello, " + name + punctuation
}

fun main() {
    println(greet("Ada", "!"))
    println("Ada".greet("?"))
}
```

```text
Hello, Ada!
Hello, Ada?
```

This works for your functions and builtins, including list helpers such as
`xs.push(1)` and `xs.get(0)`. The short list names `get`, `set`, and `pop` map
to `list_get`, `list_set`, and `list_pop` unless your own function has that
short name. A function name still cannot collide with a built-in name, so
`push` itself is always the builtin; the short `get` name is only special when
your program defines it.

## Order does not matter

Functions can be declared in any order. A function can call another function
that appears later in the file, or call itself. Because all function names are
known before bodies are checked, mutual recursion works too.

```veyr title="recursion.veyr"
fun factorial(n: Int) -> Int {
    if n <= 1 {
        1
    } else {
        n * factorial(n - 1)
    }
}

fun is_even(n: Int) -> Bool {
    if n == 0 {
        true
    } else {
        is_odd(n - 1)
    }
}

fun is_odd(n: Int) -> Bool {
    if n == 0 {
        false
    } else {
        is_even(n - 1)
    }
}

fun main() {
    println(to_string(factorial(5)));
    println(to_string(is_even(6)));
    println(to_string(is_odd(6)));
}
```

```text
120
true
false
```

`main` can be placed anywhere in the file. Every runnable program needs exactly
one `main`, and `main` must have no parameters and return `Unit`:

```veyr title="main.veyr"
fun main() {
    println("ready");
}
```

```text
ready
```

## `main` and program results

`main` is the entry point. When it finishes, the program exits with code `0`.
A panic or a failed assertion stops the program with signal status `134`. For
command-line arguments, use `arg_count()` and `arg(i)` as described in
[Built-in functions](/docs/language/builtins/).

## Functions are not values

VEYR functions cannot be stored in variables, passed to other functions, or
returned as values. There are no function values or closures yet. Write direct
calls such as `area(4, 5)` instead of assigning `area` to a name.

Only functions, methods, structs (positional construction), and enum variants
can be called. Calling a variable produces an error such as `undefined
function` or `expression is not callable`. There are no closures or function
values yet. Method syntax such as `value.helper()` is not a separate feature:
it is just a call to the function `helper(value)`. For a struct, write a
regular function with the struct as its first parameter and call it either way:

```veyr title="method-syntax.veyr"
struct Point {
    x: Int
    y: Int
}

fun shifted(p: Point, by: Int) -> Point {
    Point { x: p.x + by, y: p.y }
}

fun main() {
    let p = Point { x: 1, y: 2 }
    let moved = p.shifted(4)
    println("{moved.x},{moved.y}")
}
```

```text
5,2
```

```veyr title="helper-functions.veyr"
struct Point {
    x: Int,
    y: Int,
}

fun distance_axis(p: Point) -> Int {
    if p.x < 0 {
        -p.x + p.y
    } else {
        p.x + p.y
    }
}

fun main() {
    let p = Point { x: -3, y: 2 }
    println(to_string(distance_axis(p)))
    println(to_string(p.distance_axis()))
}
```

```text
5
5
```

## Naming rules

- A function name cannot match a built-in function or a built-in type name.
- A function name cannot match a struct or enum name.
- A function name cannot match a group name in the same program.
- Two functions cannot share a name.
- Parameters cannot share names with each other.
- Parameters cannot match group names or built-in names.

## Related

- [Language basics](/docs/language/basics/) shows where functions fit in a
  program.
- [Variables](/docs/language/variables/) explains parameter immutability and
  shared values.
- [Blocks and expressions](/docs/language/blocks/) covers function body
  values and semicolons.
- [Built-in functions](/docs/language/builtins/) lists the functions that are
  always available.
- [Working with multiple files](/docs/language/modules/) explains calling
  functions defined in imported files.
