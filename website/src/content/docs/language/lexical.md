---
title: Writing code
description: "How VEYR source is written: names, keywords, comments, symbols, whitespace, and the basic rules for writing VEYR code."
category: Language
order: 31
---

VEYR source is plain text. Spaces, tabs, and line breaks separate words, and
comments are ignored by the compiler. A few characters have special meanings,
such as braces, semicolons, quotes, and operators.

## Names

A name starts with an ASCII letter (`a` to `z`, `A` to `Z`) or `_`, then
continues with ASCII letters, digits, or `_`. Names are case-sensitive.

```veyr title="identifiers.veyr"
fun main() {
    let answer = 42;
    let _hidden = "also a normal name";
    let snake_case = 1_000;
    let total2 = answer + snake_case;
    println(to_string(total2));
}
```

```text
1042
```

Rules to remember:

- A name cannot start with a digit: `2fast` is a number followed by text and
  is not a valid name.
- The single character `_` is not a name. It is the wildcard pattern used in
  [pattern matching](/docs/language/pattern-matching/).
- `_hidden` is a normal name. It is not a wildcard and can be used anywhere a
  name is expected.
- Non-ASCII letters cannot be part of a name. They can appear inside text
  strings and comments.

## Keywords

These words are reserved and cannot be used as names:

| Keyword | Used for |
| --- | --- |
| `fun` | Declaring a function |
| `struct`, `enum` | Declaring your own types |
| `group` | Declaring a group of related values |
| `import` | Loading another file |
| `let`, `var` | Declaring values |
| `if`, `else` | Choosing between branches |
| `while`, `for` | Repeating code |
| `in` | Iterating with `for` |
| `match` | Matching against patterns |
| `return` | Leaving a function early |
| `break`, `continue` | Controlling a `while` loop |
| `true`, `false` | Boolean values |

The words `and`, `or`, and `not` are also reserved. They are the usual
spellings for logic; the symbols `&&`, `||`, and `!` remain accepted aliases.
See [Operators](/docs/language/operators/) for how they behave.

`fn` and `func` are not used by VEYR. If a top-level item starts with them,
the compiler adds a note telling you to use `fun` instead.

## Names reserved by the language

Beyond keywords, some names are kept free so the language stays predictable:

- Built-in function names such as `println`, `len`, `push`, and `panic` cannot
  be used for functions, variables, parameters, pattern bindings, or groups.
- Built-in type names `Int`, `Float`, `Bool`, `String`, `Unit`, and `List`
  cannot be redefined as structs or enums.
- User-defined function names cannot match a struct or enum name.
- Group names cannot conflict with nearby variable, parameter, function, or
  type names. [Groups](/docs/language/groups/) lists the full rules.

Names starting with `__veyr_` are reserved for the compiler's runtime.

## Comments

VEYR has two kinds of comments:

- `//` starts a comment that runs to the end of the line.
- `/* ... */` starts a block comment. Block comments can be nested.

```veyr title="comments.veyr"
// A line comment
/* A block comment
   that spans lines */
/* outer /* inner */ still outer */
fun main() {
    // Comments are treated like spaces.
    println("done");
}
```

```text
done
```

A block comment that never closes is an error:

```text
error: unterminated block comment
 --> notes.veyr:1:1
  |
1 | /* forgot to close
  | ^^^^^^^^^^^^^^^^^
```

Comments do not appear inside string literals: `"// not a comment"` is just
text.

## Whitespace

Spaces, tabs, carriage returns, and line breaks separate tokens. VEYR does not
care how many spaces you use or how you indent lines, as long as a name or
number is not split in the middle. Most code in these docs uses four spaces per
indentation level, but that is a style choice, not a rule.

Line breaks end statements. A semicolon `;` can be used instead, so semicolons
are optional:

```veyr title="newlines.veyr"
fun main() {
    let total = 1 +
        2
    println("total is {total}")
}
```

```text
total is 3
```

- A statement ends at a newline, `;`, or the closing `}` of its block.
- Newlines are ignored inside `(...)` call arguments and after binary
  operators or commas, so long expressions can span lines.
- A line beginning with a binary operator or `.` continues the expression on
  the line before it.
- Newlines separate fields, enum variants, match arms, and struct fields
  just like commas do.

Line breaks are also used to check string literals: a normal text string cannot
contain a raw line break. Write `\n` to put a newline inside a string.

## Symbols

Some punctuation marks are read as one or two characters:

| Symbols | Meaning in the language |
| --- | --- |
| `( )` | Function parameters and calls, grouping expressions, `()` for `Unit` |
| `{ }` | Blocks, struct, enum, and group bodies; `{expr}` inside strings |
| `[ ]` | Not used by VEYR |
| `,` | Separates fields, arguments, variants, and match arms |
| `;` | Optional statement terminator |
| `.` | Field access, enum variants, method calls, and the optional dotted group form `group.member` |
| `@` | Starts a group member access such as `@config::count` |
| `::` | Separates the group and member in `@group::member` |
| `:` | Type annotations, struct field definitions and patterns |
| `->` | Function return type |
| `=>` | Match arm pattern and body |
| `..`, `..=` | Exclusive and inclusive `for` ranges |
| `=` | Assignment and starting values |
| `==`, `!=`, `<`, `<=`, `>`, `>=` | Comparisons |
| `+`, `-`, `*`, `/`, `%` | Arithmetic |
| `&&`, `||`, `!` | Logic (symbol aliases for `and`, `or`, `not`) |
| `"` | Starts and ends a string literal |

Two-character symbols are `->`, `=>`, `..`, `..=`, `==`, `!=`, `<=`, `>=`,
`&&`, and `||`. Everything else is a single-character symbol. For example,
`->` is one symbol, not `-` followed by `>`.

`@` starts a group member access such as `@config::count`. The `::` token is
part of that form; enum paths keep using a dot, so `Shape::Circle(r)` is
rejected with a hint to write `Shape.Circle(r)`. The dotted group form
`config.count` also works.

A character that is not part of VEYR produces an error. For example, a single
`&` or `|` suggests the doubled form:

```text
error: unexpected character `&` (did you mean `&&`?)
 --> bad.veyr:2:15
  |
2 |     let ok = a & b;
  |              ^
```

There are no character literals in VEYR. Use a string such as `"a"` and the
text and byte functions described in [Text and bytes](/docs/language/text/).

## Writing readable source

A few habits make VEYR files easier to read:

- Put one top-level item after another with blank lines between them.
- Use names that say what a value means, such as `total`, `count`, or
  `radius`.
- Use `let` by default and change to `var` only when a value must change.
- Let the compiler help you: run `veyr check file.veyr` as you write.

## Related

- [Literals and values](/docs/language/literals/) explains the contents of
  numbers, strings, Booleans, and `()`.
- [Variables](/docs/language/variables/) explains how names are declared and
  used.
- [Language basics](/docs/language/basics/) gives an overview of the program
  structure.
