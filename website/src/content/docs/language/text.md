---
title: Text and bytes
description: "Work with String values in VEYR: text, byte access, slicing, file I/O, program arguments, and string interpolation."
category: Language
order: 44
---

`String` holds text. Strings are immutable, which means their bytes never
change after the string is created. Operations such as joining, slicing, and
converting create new strings. VEYR has no separate character type; text is
stored as a sequence of UTF-8 bytes, and the byte functions work with those
bytes directly.

## Writing strings

String literals use double quotes. The escape sequences are `\n` (new line),
`\r`, `\t`, `\\`, `\"`, and `\'`. A literal cannot contain a raw line break
or a NUL byte, and every other escape is an error.

```veyr title="strings-basic.veyr"
fun main() {
    let hello = "Hello";
    let name = "VEYR";
    println(hello + ", " + name + "!");
    println("first line\nsecond line");
    println("a\tb");
    println("quote: \" and slash: \\");
}
```

```text
Hello, VEYR!
first line
second line
a	b
quote: " and slash: \
```

Unicode characters can be written directly inside a string:

```veyr title="strings-unicode.veyr"
fun main() {
    println("café");
    println("日本語");
}
```

```text
café
日本語
```

Full literal rules, including invalid escapes and raw newlines, are on
[Literals and values](/docs/language/literals/).

## Joining and comparing

The `+` operator joins two `String` values into a new string. There is no
`-`, `*`, `/`, or `%` for strings. Use `to_string` to turn a number or Boolean
into text before joining it.

```veyr title="strings-join.veyr"
fun main() {
    let part = "ab";
    let word = part + part + "c";
    println(word);
    println("count: " + to_string(42));
    println("ok: " + to_string(true));
}
```

```text
ababc
count: 42
ok: true
```

`==` and `!=` compare two strings byte for byte. Ordering operators such as
`<` and `>` do not work on strings; write a loop over bytes if you need a
custom order.

```veyr title="strings-compare.veyr"
fun main() {
    println(to_string("abc" == "abc"));
    println(to_string("abc" != "abd"));
    println(to_string("" == ""));
}
```

```text
true
true
true
```

Braces inside a string interpolate an expression. The value is converted to
text automatically, so `"value: {x}"` works for `Int`, `Float`, `Bool`, and
`String` values:

```veyr title="strings-interpolation.veyr"
fun main() {
    let x = 7
    let ratio = 1.5
    println("value: {x}")
    println("ratio: {ratio}, ok: {x > 5}")
    println("literal braces: {{x}} or \{x\}")
}
```

```text
value: 7
ratio: 1.5, ok: true
literal braces: {x} or {x}
```

For other types, such as a struct, build text with `+` and a helper function.
To write a literal brace, double it (`{{` or `}}`) or escape it (`\{` or
`\}`).

## Length and bytes

`len(s)` returns the number of **bytes** in a string, not the number of
visible characters. ASCII characters use one byte each; characters such as
`é` or `日` use two or three bytes in UTF-8.

```veyr title="strings-len.veyr"
fun main() {
    println(to_string(len("VEYR")));
    println(to_string(len("café")));
    println(to_string(len("日本")));
    println(to_string(len("")));
}
```

```text
4
5
6
0
```

There is no `[]` indexing on strings. Read one byte with `byte_at(s, index)`,
which returns an `Int` from `0` to `255`:

```veyr title="strings-bytes.veyr"
fun main() {
    let word = "Hey";
    println(to_string(byte_at(word, 0)));
    println(to_string(byte_at(word, 1)));
    println(to_string(len(word)));
}
```

```text
72
101
3
```

An index outside `0` up to `len(s) - 1` stops the program:

```text
panic: byte index out of range
```

Because byte access works on bytes rather than characters, a multi-byte
character returns its individual UTF-8 bytes:

```veyr title="strings-unicode-bytes.veyr"
fun main() {
    println(to_string(byte_at("é", 0)));
    println(to_string(byte_at("é", 1)));
}
```

```text
195
169
```

## Slicing

`slice(s, start, end)` returns a new string containing the bytes from `start`
up to, but not including, `end`. The range must satisfy
`0 <= start <= end <= len(s)`. An empty range such as `slice(s, 2, 2)` produces
an empty string.

```veyr title="strings-slice.veyr"
fun main() {
    let word = "abcdef";
    println(slice(word, 0, 3));
    println(slice(word, 2, 5));
    println(slice(word, 3, 3));
    println(slice(word, len(word) - 2, len(word)));
}
```

```text
abc
cde

ef
```

An invalid range stops the program:

```text
panic: slice range out of bounds
```

Slicing works on bytes. Cutting in the middle of a multi-byte character can
produce a string containing only part of that character's bytes, so slice at
byte boundaries that make sense for your text.

```veyr title="strings-slice-unicode.veyr"
fun main() {
    let word = "café";
    println(to_string(len(word)));
    println(slice(word, 0, 3));
    println(to_string(len(slice(word, 3, 4))));
}
```

```text
5
caf
1
```

## Making strings from bytes

`byte_to_string(value)` makes a one-byte string. The value must be from `1` to
`255`; `0` is not allowed because NUL bytes are not supported in VEYR strings.

```veyr title="strings-byte-to-string.veyr"
fun main() {
    let a = byte_to_string(65);
    let b = byte_to_string(66);
    println(a + b);
    println(to_string(len(byte_to_string(255))));
}
```

```text
AB
1
```

A value below `1` or above `255` stops the program:

```text
panic: byte value out of range
```

A common use is changing ASCII letters. This example converts lowercase ASCII
letters to uppercase bytes and leaves other characters alone:

```veyr title="strings-uppercase.veyr"
fun upper(word: String) -> String {
    var out = "";
    var i = 0;
    while i < len(word) {
        let value = byte_at(word, i);
        if value >= 97 and value <= 122 {
            out = out + byte_to_string(value - 32);
        } else {
            out = out + byte_to_string(value);
        }
        i = i + 1;
    }
    out
}

fun main() {
    println(upper("Hello, VEYR 42!"));
}
```

```text
HELLO, VEYR 42!
```

`value` is always at least `1` here because `byte_at` can only return bytes
from an existing string, and strings cannot contain NUL bytes.

## Strings in functions and lists

Strings are values. Pass one to a function or return one from a function like
any other type. Although a string lives on the heap, its contents never
change, so sharing a string is safe.

```veyr title="strings-functions.veyr"
fun shout(word: String) -> String {
    word + "!"
}

fun main() {
    println(shout("go"));
    let words: List<String> = list();
    push(words, "one");
    push(words, shout("two"));
    println(join(words));
}
```

```text
go!
onetwo!
```

`join(list)` concatenates the strings in a `List<String>` without a separator.
See [Lists](/docs/language/lists/) for list operations.

## Reading and writing files

`read_file(path)` reads a whole file into a `String`. `write_file(path,
contents)` creates or replaces a file with the string's bytes. If a file
cannot be opened, read, or written, the program stops with a panic. A file
that contains a NUL byte cannot be read as a string.

```veyr title="files.veyr"
fun main() {
    write_file("notes.txt", "line one\nline two\n");
    let text = read_file("notes.txt");
    println(to_string(len(text)));
    println(text);
}
```

```text
18
line one
line two

```

`write_file` writes the string exactly; it does not add a newline of its own.
Use paths as strings, such as `"notes.txt"` or `"data/out.txt"`. VEYR has no
directory listing, delete, or path helper functions yet.

## Program arguments

The text after the program name on the command line is available as strings.
`arg_count()` returns how many arguments were passed, and `arg(index)` returns
one of them. The index starts at `0`; an out-of-range index stops the program.

```veyr title="args.veyr"
fun main() {
    println("arguments: " + to_string(arg_count()));
    var i = 0;
    while i < arg_count() {
        println(to_string(i) + ": " + arg(i));
        i = i + 1;
    }
}
```

For example, running `veyr run args.veyr -- one two` prints:

```text
arguments: 2
0: one
1: two
```

Always check `arg_count()` before calling `arg` unless you know an argument is
present. For example, `if arg_count() > 0 { println(arg(0)); }`.

## Limits

- Strings are immutable; there is no way to change one byte in place.
- No string indexing syntax (`s[i]`) and no character literal (`'a'`).
- Interpolation only formats `Int`, `Float`, `Bool`, and `String`; there are
  no width or precision specifiers, and other types need a helper function.
- `len` counts bytes, not characters.
- No `split`, `trim`, `find`, or replacement functions; write loops with
  `byte_at` and `slice` when needed.
- Ordering operators do not compare strings.
- NUL bytes are rejected in string literals and in `read_file`.

## Common mistakes

- Using `len` as a character count. `len("é")` is `2` because it has two UTF-8
  bytes.
- Slicing in the middle of a multi-byte character and expecting valid text.
- Calling `byte_to_string(0)`. The smallest allowed byte value is `1`.
- Trying to edit a string in place or assign to `s[0]`. Build a new string with
  `+`, `slice`, and `byte_to_string`.
- Forgetting that `\` starts an escape in a string. Write `\\` for a literal
  backslash.
- Writing a single `{` or `}` for a literal brace in an interpolated string.
  Use `{{` / `}}` or escape them as `\{` / `\}`.

## Related

- [Literals and values](/docs/language/literals/) lists string escapes and
  literal rules.
- [Lists](/docs/language/lists/) covers lists of strings and `join`.
- [Built-in functions](/docs/language/builtins/) lists every text operation
  plus `read_file`, `write_file`, `arg_count`, and `arg`.
- [Panics and assertions](/docs/language/panics/) explains what happens when
  a byte index or file operation fails.
