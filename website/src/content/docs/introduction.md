---
title: VEYR in one page
description: "VEYR is a friendly, self-hosted programming language by Rzfan03 with clear syntax, automatic memory management, and a compiler written in VEYR."
category: Start
order: 0
---

VEYR is a small programming language for people who want to see how a language
works from the inside out. Its compiler, runtime, assembler, and command-line
tool are all written in VEYR itself. Building a program gives you one
standalone executable; no C compiler, linker, or system C library is involved.

```veyr title="examples/shapes.veyr"
struct Point {
    x: Float,
    y: Float,
}

enum Shape {
    Circle(Point, Float),
    Rect(Point, Float, Float),
    Empty,
}

fun area(shape: Shape) -> Float {
    match shape {
        Shape.Circle(_, radius) => 3.14159 * radius * radius,
        Shape.Rect(_, width, height) => width * height,
        Shape.Empty => 0.0,
    }
}

fun main() {
    let origin = Point { x: 0.0, y: 0.0 };
    let square = Shape.Rect(origin, 4.0, 5.0);
    println(area(square));
}
```

## What makes VEYR different

- **Written in itself.** The compiler, code generator, assembler, runtime, and
  command-line tool live in `selfhost/` and are written in VEYR. Building the
  compiler twice produces the same file both times.
- **One file to share.** `veyr build` turns your code into a standalone
  program that runs directly, with no virtual machine or interpreter in the
  way.
- **Memory handled for you.** Strings, lists, structs, enums, and values that
  point at each other are cleaned up automatically. You never call `free` or
  write lifetime rules.
- **No project file.** A VEYR project is just an entry file plus relative
  `import` lines. There is no `Cargo.toml`-style setup file to maintain.
- **Syntax that reads clearly.** Functions use `fun`, conditions use
  `and` / `or` / `not`, statements end at newlines with optional semicolons,
  `for` loops walk ranges and lists, strings interpolate `{values}`, any
  function works as a method, and struct values accept shorthand or positional
  construction. Error messages show the file, line, column, source line, and
  an arrow at the problem.

## At a glance

| Area | What you get |
| --- | --- |
| Language | `fun`, `let` / `var`, structs, enums, pattern matching, groups, `List<T>`, `for` loops, methods, interpolation, strings, floats |
| Commands | `veyr build`, `run`, `check`, `version`, `help` |
| Output | A standalone Linux x86_64 program built with VEYR's own assembler |
| Runtime | Memory cleanup, text formatting, file access, and built-in functions |
| Platform | Linux x86_64 in the 0.1.0 release |
| License | MIT |

## Where to go next

- New here? Start with [Install VEYR](/docs/getting-started/installation/) and
  [Quick start](/docs/getting-started/quick-start/).
- Learning the language? Read [Language basics](/docs/language/basics/) and
  [Structs and enums](/docs/language/data-types/).
- Curious how VEYR builds itself? Read
  [How VEYR builds itself](/docs/architecture/self-hosting/).
- Want to know what works today and what is still missing? See
  [What works today](/docs/reference/status/).
