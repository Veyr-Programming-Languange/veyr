---
title: Quick start
description: "Write, check, build, and run your first VEYR program in minutes, including loops, multiple files, and command-line arguments."
category: Start
order: 20
---

Create a file named `hello.veyr`:

```veyr title="hello.veyr"
fun greet(name: String) -> String {
    "Hello, " + name + "!"
}

fun main() {
    let name = "VEYR"
    println(greet(name))
}
```

Run it with the installed `veyr` command:

```sh title="Terminal"
veyr run hello.veyr
```

```text
Hello, VEYR!
```

`run` compiles your program to a temporary file, runs it, passes along its exit
code, and then removes the temporary file.

## Build a standalone program

```sh title="Terminal"
veyr build hello.veyr -o hello
./hello
```

Without `-o`, the output is written in the current directory using the source
file name (`hello.veyr` becomes `./hello`). The result is a standalone Linux
x86_64 program. If a build fails, no output is created and any existing output
is left untouched.

Use `check` for a quick syntax and type check without building a program:

```sh title="Terminal"
veyr check hello.veyr
```

## A program with a loop

```veyr title="fizzbuzz.veyr"
fun fizzbuzz(n: Int) -> String {
    if n % 15 == 0 {
        "FizzBuzz"
    } else if n % 3 == 0 {
        "Fizz"
    } else if n % 5 == 0 {
        "Buzz"
    } else {
        to_string(n)
    }
}

fun main() {
    for i in 1..=20 {
        println(fizzbuzz(i))
    }
}
```

## Multiple files without a project file

Imports are relative to the file that uses them. There is no project file to
set up:

```veyr title="math.veyr"
fun double(x: Int) -> Int {
    x + x
}

fun main() {
    println(to_string(double(21)))
}
```

```veyr title="app.veyr"
import "./math.veyr"

fun main() {
    println(double(21));
}
```

```sh title="Terminal"
veyr run app.veyr
```

```text
42
```

Each file is loaded once, imported files are prepared before the files that use
them, and circular imports are rejected with the full chain shown. See
[Working with multiple files](/docs/language/modules/) for details.

## Program arguments

Arguments after `--` are passed to your program:

```veyr title="args.veyr"
fun main() {
    for i in 0..arg_count() {
        println(arg(i))
    }
}
```

```sh title="Terminal"
veyr run args.veyr -- one two
```

```text
one
two
```
