---
title: Working with multiple files
description: "Split VEYR programs across multiple files with simple relative imports, load each file once, and catch circular imports."
category: Language
order: 47
---

Larger VEYR programs can be split across several `.veyr` files. An `import`
item loads another file by relative path. There is no project manifest, no
package manager configuration, and no lockfile: the entry file and the files it
imports are the whole project.

## Importing a file

An import is a top-level item with a non-empty string path. Like other items it
ends at a newline or `;`; the semicolon is optional:

```veyr title="main.veyr"
import "./math.veyr"

fun main() {
    println(to_string(double(21)))
}
```

The path is resolved relative to the file that contains the `import`, not
relative to the directory where you run `veyr`. A typical small project has an
entry file and a helper file:

```veyr title="math.veyr"
fun double(n: Int) -> Int {
    n + n
}
```

```veyr title="main.veyr"
import "./math.veyr"

fun main() {
    println(to_string(double(21)))
}
```

```text
42
```

An imported file can contain any top-level items: functions, structs, enums,
groups, and further imports. The whole program must define exactly one `main`;
by convention it lives in the entry file.

## One program, one name space

All files reachable from the entry file are combined into one program. There is
no `mod`, no namespace prefix, no `pub` keyword, and no private items. A
function, struct, enum, or group declared in one loaded file is visible from
every loaded file by its plain name.

For example, if `main.veyr` imports both `math.veyr` and `format.veyr`, a
function in `math.veyr` can call a helper in `format.veyr` even if
`math.veyr` does not import `format.veyr` itself. The import graph decides
which files are part of the program; it does not limit which loaded names are
visible.

Because names share one space:

- Function names must be unique across the whole program.
- Struct and enum names must be unique and share the type name space.
- Group names must not conflict with functions, types, or built-ins.
- The program needs exactly one `main` function.
- A top-level item name cannot be redefined in another loaded file.

## Loading rules

The loader starts from the entry file:

1. The entry file is read.
2. Each `import` is resolved relative to the file that contains it.
3. `.` and `..` path parts are normalized so the same file has one spelling.
4. Each file is loaded once, even if several files import it.
5. Dependencies are placed before the files that import them.
6. An `import` cycle is rejected with the full chain.

The order of imports inside a file does not affect which functions can call
which, because all declarations are collected before function bodies are
checked. Functions can call each other across files in any order.

## Cycles and missing files

A file cannot import itself directly or indirectly. A cycle is a compile
error:

```text
error: import cycle: /project/a.veyr -> /project/b.veyr -> /project/a.veyr
 note: each file is loaded once; break the cycle to build
```

A missing imported file also stops the build and reports the file that imported
it:

```text
error: failed to read `/project/missing.veyr` imported from `/project/main.veyr`: No such file or directory (os error 2)
```

A missing entry file is reported as well. In both cases the command exits with
a nonzero status and produces no output program. An empty import path is
rejected:

```text
error: import path cannot be empty
```

## Errors across files

When a mistake is inside an imported file, the diagnostic points at that file
with its line, column, and source line. The line and arrow show the exact
place that caused the problem.

```text
error: type mismatch: expected `Int`, found `Bool`
 --> /project/math.veyr:2:12
  |
2 |     return true;
  |            ^^^^
```

The same error format is used by both compiler stages, so messages point to the
same file and line regardless of which stage checks the program.

## Project shape

A plain folder with `.veyr` files is enough:

```text
word-count/
├── main.veyr
├── text/
│   └── helpers.veyr
└── model.veyr
```

```veyr title="text/helpers.veyr"
fun tally(byte: Int, target: Int) -> Int {
    if byte == target {
        1
    } else {
        0
    }
}
```

```veyr title="main.veyr"
import "./text/helpers.veyr"

fun main() {
    let s = "banana";
    var count = 0;
    var i = 0;
    while i < len(s) {
        count = count + tally(byte_at(s, i), byte_at("a", 0));
        i = i + 1;
    }
    println(to_string(count));
}
```

```text
3
```

A file can import files in subdirectories, and those files resolve their own
imports relative to their own location. For example, `text/helpers.veyr`
importing `"./chars.veyr"` loads `text/chars.veyr`.

## Imports are not a module boundary

- There are no per-file namespaces or export lists.
- There are no circular imports; break cycles by moving shared declarations to
  a third file or by reorganizing.
- An import does not run code by itself. Only global group members have
  initialization expressions, and those run in source order before `main`.
- There is no conditional import; imports are always loaded when the file is
  part of the build.
- There is no package registry, dependency download, build manifest, or
  lockfile.

## Common mistakes

- Using a path relative to the current shell directory instead of the file
  containing the import.
- Defining `main` in both the entry file and an imported helper file.
- Defining the same function or type in two files.
- Creating an import cycle between two files.
- Expecting names in another loaded file to be hidden or namespaced; all loaded
  files share one program name space.
- Importing a file inside a function or block. Imports belong at the top level.

## Related

- [Language basics](/docs/language/basics/) shows where top-level items fit.
- [Groups](/docs/language/groups/) explains global group setup order across
  files.
- [Commands](/docs/reference/cli/) covers building and running an entry file.
- [Example programs](/docs/language/examples/) has complete multi-feature
  programs.
