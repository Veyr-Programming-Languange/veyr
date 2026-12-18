---
title: Examples
description: "Complete, runnable VEYR programming language examples with real output, from fizzbuzz and groups to shapes and pattern matching."
category: Language
order: 75
---

Every program on this page is complete and ready to run. Programs whose title
starts with `examples/` live in the repository's `examples/` directory; the
others are short standalone programs you can copy into a `.veyr` file. Save a
program, then run it with `veyr run file.veyr`.

## Hello

```veyr title="examples/hello.veyr"
// VEYR's traditional first program.

fun factorial(n: Int) -> Int {
    if n <= 1 {
        1
    } else {
        n * factorial(n - 1)
    }
}

fun greet(name: String) -> String {
    "Hello, " + name + "!"
}

fun main() {
    println(greet("VEYR"));
    println("5! = " + to_string(factorial(5)));
}
```

```text
Hello, VEYR!
5! = 120
```

## FizzBuzz

```veyr title="examples/fizzbuzz.veyr"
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
    var i = 1;
    while i <= 20 {
        println(fizzbuzz(i));
        i = i + 1;
    }
}
```

```text
1
2
Fizz
4
Buzz
Fizz
7
8
Fizz
Buzz
11
Fizz
13
14
FizzBuzz
16
17
Fizz
19
Buzz
```

## Friendly spelling and struct shorthand

```veyr title="examples/friendly.veyr"
// Readable spelling: `fun`, `and`/`or`/`not`, and struct shorthand.

struct Point {
    x: Int,
    y: Int,
}

fun in_box(p: Point) -> Bool {
    not (p.x < 0 or p.y < 0) and p.x <= 10 and p.y <= 10
}

fun main() {
    let x = 3;
    let y = 4;
    let p = Point { x, y }; // same as Point { x: x, y: y }
    println("point = " + to_string(p.x) + "," + to_string(p.y));
    println("in box: " + to_string(in_box(p)));
    println("ready: " + to_string(not false and true));
}
```

```text
point = 3,4
in box: true
ready: true
```

## New syntax in one program

Optional semicolons, word logic, `for` ranges, list methods, positional struct
construction, and string interpolation:

```veyr title="readable.veyr"
struct Point {
    x: Int
    y: Int
}

fun main() {
    let p = Point(3, 4)
    let squares: List<Int> = list()

    for i in 0..=3 {
        squares.push(i * i)
    }

    var total = 0
    for value in squares {
        print("{value},")
        total = total + value
    }
    println("")

    var indexed = 0
    for i in 0..len(squares) {
        indexed = indexed + squares.get(i)
    }
    println("point {p.x},{p.y} total {total} indexed {indexed}")
    println("ready: {not false and true}")
}
```

```text
0,1,4,9,
point 3,4 total 14 indexed 14
ready: true
```

## Structs, enums, and shapes

```veyr title="examples/shapes.veyr"
// Structs, enums, pattern matching, and floats.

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

fun describe(shape: Shape) -> String {
    match shape {
        Shape.Circle(Point { x, y }, radius) if radius > 10.0 => {
            "large circle at " + to_string(x) + "," + to_string(y)
        }
        Shape.Circle(_, _) => "small circle",
        Shape.Rect(Point { x, y }, width, height) => {
            "rect " + to_string(width) + "x" + to_string(height) +
                " at " + to_string(x) + "," + to_string(y)
        }
        Shape.Empty => "nothing",
    }
}

fun main() {
    let origin = Point { x: 0.0, y: 0.0 };
    let square = Shape.Rect(origin, 4.0, 5.0);
    let big = Shape.Circle(Point { x: 1.5, y: -2.0 }, 12.0);
    let empty = Shape.Empty;

    println(area(square));
    println(area(big));
    println(area(empty));
    println(describe(square));
    println(describe(big));
    println(describe(empty));
}
```

```text
20
452.38896
0
rect 4x5 at 0,0
large circle at 1.5,-2
nothing
```

## Pattern guards and text

```veyr title="examples/guards.veyr"
// Pattern guards and string operations.

enum Token {
    Number(Int),
    Word(String),
    End,
}

fun describe(token: Token) -> String {
    match token {
        Token.Number(n) if n < 0 => "negative",
        Token.Number(0) => "zero",
        Token.Number(n) if n % 2 == 0 => "even " + to_string(n),
        Token.Number(_) => "odd",
        Token.Word(w) if len(w) > 3 => "long word: " + w,
        Token.Word(w) => "word: " + w,
        Token.End => "end",
    }
}

fun main() {
    println(describe(Token.Number(-7)));
    println(describe(Token.Number(0)));
    println(describe(Token.Number(42)));
    println(describe(Token.Number(7)));
    println(describe(Token.Word("hi")));
    println(describe(Token.Word("hello")));
    println(describe(Token.End));
}
```

```text
negative
zero
even 42
odd
word: hi
long word: hello
end
```

## Groups and shared state

```veyr title="examples/groups.veyr"
// Groups collect related variables into one named scope.
// At the top level a group is global; inside a block it is local.
// Access members with `@group::member` (or `group.member`).

struct Student {
    berat: Int,
}

enum Status {
    Active,
    Graduated,
}

group settings {
    let step = 2;
    var enabled = true;
}

group siswa {
    let name = "Ada";
    var berat = 10 + @settings::step;
    var info = Student { berat: 42 };
    var status = Status.Active;
}

fun reward(points: Int) {
    @siswa::berat = @siswa::berat + points * @settings::step;
    @siswa::info = Student { berat: @siswa::berat };
}

fun main() {
    println(@siswa::name);
    println(@siswa::berat);
    println(@siswa::info.berat);
    reward(5);
    println(@siswa::berat);
    println(@siswa::info.berat);
    @siswa::status = Status.Graduated;
    println(match @siswa::status {
        Status.Active => "active"
        Status.Graduated => "graduated"
    });

    let bonus = 7;
    group round {
        var total = @siswa::berat + bonus;
        let label = "round";
    }
    @round::total = @round::total + 1;
    println(@round::label + ": " + to_string(@round::total));

    @settings::enabled = false;
    println(@settings::enabled);
}
```

```text
Ada
12
42
22
22
graduated
round: 30
false
```

## Fibonacci and greatest common divisor

Recursive functions can call themselves, and functions can call each other in
any order.

```veyr title="fib-gcd.veyr"
fun fib(n: Int) -> Int {
    if n <= 1 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}

fun gcd(a: Int, b: Int) -> Int {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fun main() {
    println("fib(10) = " + to_string(fib(10)));
    println("fib(15) = " + to_string(fib(15)));
    println("gcd(48, 18) = " + to_string(gcd(48, 18)));
    println("gcd(81, 54) = " + to_string(gcd(81, 54)));
}
```

```text
fib(10) = 55
fib(15) = 610
gcd(48, 18) = 6
gcd(81, 54) = 27
```

## Reversing text and checking palindromes

Strings are handled through bytes and built-in functions. This example visits
each byte from the end and builds a new string.

```veyr title="reverse-palindrome.veyr"
fun reverse(word: String) -> String {
    var out = "";
    var i = len(word) - 1;
    while i >= 0 {
        out = out + byte_to_string(byte_at(word, i));
        i = i - 1;
    }
    out
}

fun main() {
    println(reverse("VEYR"));
    println(reverse("hello"));
    println(reverse(""));
    println(to_string("level" == reverse("level")));
    println(to_string("world" == reverse("world")));
}
```

```text
RYEV
olleh

true
false
```

## Counting a byte

There is no built-in `split` or `find`, but loops over bytes make short work
of simple text checks.

```veyr title="count-char.veyr"
fun count_char(word: String, target: String) -> Int {
    let wanted = byte_at(target, 0);
    var count = 0;
    var i = 0;
    while i < len(word) {
        if byte_at(word, i) == wanted {
            count = count + 1;
        }
        i = i + 1;
    }
    count
}

fun main() {
    println(to_string(count_char("banana", "a")));
    println(to_string(count_char("banana", "n")));
    println(to_string(count_char("banana", "z")));
}
```

```text
3
2
0
```

## List statistics

Lists are grown with `push` and visited with an index and `while`.

```veyr title="list-stats.veyr"
fun main() {
    let numbers: List<Int> = list();
    push(numbers, 4);
    push(numbers, 9);
    push(numbers, 2);
    push(numbers, 7);

    var sum = 0;
    var max = list_get(numbers, 0);
    var i = 0;
    while i < len(numbers) {
        let value = list_get(numbers, i);
        sum = sum + value;
        if value > max {
            max = value;
        }
        i = i + 1;
    }

    println("sum: " + to_string(sum));
    println("max: " + to_string(max));
    let removed = list_pop(numbers);
    println("removed: " + to_string(removed));
    println("left: " + to_string(len(numbers)));
}
```

```text
sum: 22
max: 9
removed: 7
left: 3
```

## Binary search on a list

A complete algorithm using a list, loops, early return, and a helper function.

```veyr title="binary-search.veyr"
fun search(items: List<Int>, target: Int) -> Int {
    var low = 0;
    var high = len(items);
    while low < high {
        let mid = low + (high - low) / 2;
        let value = list_get(items, mid);
        if value == target {
            return mid;
        } else if value < target {
            low = mid + 1;
        } else {
            high = mid;
        }
    };
    -1
}

fun main() {
    let squares: List<Int> = list();
    var i = 1;
    while i <= 10 {
        push(squares, i * i);
        i = i + 1;
    }

    println(to_string(search(squares, 1)));
    println(to_string(search(squares, 64)));
    println(to_string(search(squares, 50)));
}
```

```text
0
7
-1
```

## Running these examples

Each program can be checked without building, run directly, or built into a
standalone program:

```sh
veyr check examples/hello.veyr
veyr run examples/hello.veyr
veyr build examples/hello.veyr -o hello
./hello
```

For all commands and options, see [Commands](/docs/reference/cli/). For the
rules behind each feature, start at [Language basics](/docs/language/basics/).
