---
title: Groups
description: "Keep related values together with named groups in VEYR, access them with @group::member, and understand global and local groups."
category: Language
order: 46
---

A group keeps related values together under a name. Groups are useful for
settings, shared state, and small namespaces of values. A group can be
declared at the top level, where it is global, or inside a block, where it is
local to that block.

## Declaring a group

A group declaration has this shape:

```text
group group_name {
    let name = value
    var counter: Int = 0
}
```

Each line inside the braces is a member declaration. Members are separated by
line breaks or semicolons:

- Members start with `let` (cannot be assigned) or `var` (can be assigned).
- Every member has a name and a starting value after `=`.
- A type note after `:` is optional; write it when the starting value does
  not make the type clear, or when you want to be explicit.
- Each member ends at a newline, `;`, or the closing `}`; semicolons are
  optional.
- Member names must be unique inside one group.
- Members cannot have type `Unit`. Every member must be a value that exists
  at runtime.
- If a member's starting value always stops the program, its type cannot be
  inferred; write a type note in that case.

Groups are not values. You cannot assign a group to a variable, pass it to a
function, or return it.

## Reading and changing members

Access a member with `@group_name::member_name`. The dotted form
`group_name.member_name` also works. Read a member like any value; assign to
it to change it.

```veyr title="group-basic.veyr"
group settings {
    let name = "demo"
    var count = 0
}

fun main() {
    println(@settings::name)
    @settings::count = @settings::count + 1
    @settings::count = @settings::count + 1
    println(to_string(@settings::count))
}
```

```text
demo
2
```

`@settings::name` is a value of type `String`, so it can be passed to
`println` or joined with `+`. `@settings::count` is a `var` member, so it can
be assigned a new `Int`.

### What is not valid

- `group::member` without `@` is not valid VEYR. Write `@group::member` or
  `group.member`.
- `Shape::Circle` and other enum `::` paths are rejected with a hint to use
  `Shape.Circle`.
- A bare group name such as `settings` is not a value. The compiler notes that
  it is a group and suggests `@settings::member`.
- A misspelled member name in `@settings::member` is an error; the message
  names the group and the missing member and shows the `@group::member`
  form.

## Member types and mutation

Members can hold any type that can be represented at runtime: `Int`, `Float`,
`Bool`, `String`, structs, enums, lists, and other values built from them.
Members cannot be `Unit`.

- A `let` member cannot be assigned. `@g::name = ...` is a compile error.
- A `var` member can be assigned. `@g::name = ...` is allowed.
- Fields of a struct stored in a `var` member can be changed:
  `@g::point.x = 5`.
- Fields of a struct stored in a `let` member cannot be changed. The field
  belongs to an immutable place.
- A list stored in a `let` member is still a shared list handle. You cannot
  assign a different list to `@g::xs`, but `push(@g::xs, value)` and
  `list_set(@g::xs, i, value)` change the list's contents.

```veyr title="group-mutation.veyr"
struct Point {
    x: Int,
    y: Int,
}

group state {
    let immutable = 10;
    var mutable = 20;
    var point = Point { x: 1, y: 2 };
    let items: List<Int> = list();
}

fun main() {
    @state::mutable = @state::mutable + 5;
    @state::point.x = 9;

    push(@state::items, 42);

    println(to_string(@state::immutable));
    println(to_string(@state::mutable));
    println(to_string(@state::point.x));
    println(to_string(list_get(@state::items, 0)));
}
```

```text
10
25
9
42
```

Trying to assign to a `let` member or to a field reached through one is a
compile error:

```text
error: cannot assign to immutable group member `@state::immutable`; declare it with `var` in the group
```

```text
error: cannot assign to a field of an immutable place; declare the binding with `var`
```

## Global groups

A group written at the top level of a file is global. All global groups are set
up before `main` runs, in the order they appear in the program.

A global member's starting value can:

- use literals, arithmetic, and other expressions;
- call functions that are defined in the program;
- read earlier global groups, or call functions that use them.

It cannot:

- refer to its own group during setup;
- refer to a group declared later in the file.

```veyr title="group-global.veyr"
group defaults {
    let step = 2;
}

group totals {
    var start = @defaults::step + 1;
    var doubled = double(@defaults::step);
}

fun double(n: Int) -> Int {
    n * 2
}

fun main() {
    println(to_string(@totals::start));
    println(to_string(@totals::doubled));
}
```

```text
3
4
```

Functions can read and change global group members throughout the program,
using the `let`/`var` rules above.

```veyr title="group-global-functions.veyr"
group counter {
    var value = 0;
}

fun bump(by: Int) {
    @counter::value = @counter::value + by;
}

fun main() {
    bump(3);
    bump(4);
    println(to_string(@counter::value));
}
```

```text
7
```

A group's own starting values run before any `main` statements. For example,
a global group field can call a function that updates another earlier group;
keep setup simple and free of unexpected order dependencies.

## Local groups

A group declared inside a block is local. It is created when execution reaches
the declaration, and its members are set up again each time that declaration
is reached. The group name and its members are visible only from that
declaration to the end of the enclosing block.

```veyr title="group-local.veyr"
fun count_rounds(limit: Int) -> Int {
    var total = 0;
    var n = 0;
    while n < limit {
        group round {
            var value = total + 2;
        }
        @round::value = @round::value + 1;
        total = total + @round::value;
        n = n + 1;
    }
    total
}

fun main() {
    println(to_string(count_rounds(3)));
}
```

```text
21
```

In this example, `round` is created three times. Each time, `@round::value`
starts from `total + 2`, becomes `total + 3`, and is added to `total`. The
total grows by `3`, then `6`, then `9`, reaching `21`. The local group does
not keep its old value between rounds.

A local group may use variables that are already declared in the surrounding
block:

```veyr title="group-local-values.veyr"
fun main() {
    let bonus = 7;
    group round {
        var total = bonus + 1;
        let label = "round";
    }
    @round::total = @round::total + 1;
    println(@round::label + ": " + to_string(@round::total));
}
```

```text
round: 9
```

Using a local group outside the block where it was declared is an error:

```text
error: undefined group `round`
```

### Local group names and shadowing

- A local group must be declared after any variable it uses in its starting
  values.
- A local group name cannot match a variable or parameter in scope at the
  point where the group is declared.
- A local group cannot share a name with another group in the same block.
- A local group can reuse the name of a group from an outer scope. Inside the
  block, the local group hides the outer one.
- A local group name cannot match a function, struct, enum, built-in function,
  or built-in type name.

```veyr title="group-shadow.veyr"
group config {
    var label = "global";
}

fun main() {
    group config {
        var label = "local";
    }
    println(@config::label);
    {
        group config {
            var label = "inner";
        }
        println(@config::label);
    }
    println(@config::label);
}
```

```text
local
inner
local
```

The local group hides the global group from the point where it is declared to
the end of its block. A nested block can declare another group with the same
name again, hiding the previous one while that block runs.

## Initialization order inside a group

The members of one group are set up in the order they are written. Within a
group, a starting value cannot refer to the group being declared or to another
member of the same group. Write shared calculations before the group or in
functions.

```veyr title="group-order.veyr"
group settings {
    let base = 10;
    var size = 4;
}

group derived {
    let total = @settings::base * @settings::size;
}

fun main() {
    println(to_string(@derived::total));
}
```

```text
40
```

## Naming rules

A group name must be unique in its scope. It cannot be the same as:

- a variable, parameter, or pattern binding in scope;
- a function name;
- a struct or enum name;
- a built-in function name such as `println` or `push`;
- a built-in type name such as `Int` or `List`.

Conversely, once a group is in scope, you cannot declare a variable,
parameter, or pattern binding with the same name. Choose a different name for
one of them.

## Common mistakes

- Writing `group::member` without `@` instead of `@group::member`, or
  writing `Shape::Circle` instead of `Shape.Circle`.
- Assigning to a `let` member, or changing a field reached through a `let`
  member.
- Expecting a local group member to keep its value between loop iterations.
  Local groups are reinitialized every time execution reaches their
  declaration.
- Referring to a local group after its block ends.
- Using a group name as a value. Access one of its members instead.
- Declaring a member with type `Unit`; this is not supported.

## Related

- [Variables](/docs/language/variables/) covers local values, `let`/`var`,
  and shared heap values.
- [Structs](/docs/language/structs/) explains fields and field mutation.
- [Pattern matching](/docs/language/pattern-matching/) shows matching on
  group member values.
- [Working with multiple files](/docs/language/modules/) explains how names in
  other files are visible.
- [Language basics](/docs/language/basics/) gives an overview of the
  language.
