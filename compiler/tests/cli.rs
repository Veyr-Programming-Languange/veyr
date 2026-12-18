//! End-to-end tests for the `veyrc` command-line compiler.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "veyr-test-{label}-{}-{stamp}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.join(name);
        fs::write(&path, contents).expect("write source file");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn veyrc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_veyrc"))
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Compile the given source and run the resulting native executable.
fn compile_and_run(source: &str) -> Output {
    let dir = TempDir::new("program");
    let src = dir.write("main.veyr", source);
    let exe = dir.join("main");
    let build = veyrc()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("run veyrc build");
    assert!(
        build.status.success(),
        "build failed:\nstdout: {}\nstderr: {}",
        stdout_of(&build),
        stderr_of(&build)
    );
    Command::new(&exe).output().expect("run compiled program")
}

#[test]
fn hello_basic_language_features() {
    let source = r#"
fun factorial(n: Int) -> Int {
    if n <= 1 { 1 } else { n * factorial(n - 1) }
}

fun add(a: Int, b: Int) -> Int {
    return a + b;
}

fun main() {
    let fact = factorial(5);
    println("fact=" + to_string(fact));
    println(add(20, 22));
    var sum = 0;
    var i = 0;
    while i < 5 {
        i = i + 1;
        sum = sum + i;
    }
    println(sum);
    println(1.5 * 4.0);
    println(true && !false);
    println(len("veyr"));
    println("x" + "y" + to_string(3));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(
        stdout_of(&output),
        "fact=120\n42\n15\n6\ntrue\n4\nxy3\n"
    );
    assert!(stderr_of(&output).is_empty());
}

#[test]
fn structs_enums_matches_and_guards() {
    let source = r#"
struct Point { x: Int, y: Int }
enum Shape { Circle(Int), Rect(Int, Int), Empty }

fun area(s: Shape) -> Int {
    match s {
        Shape.Circle(r) => 3 * r * r,
        Shape.Rect(w, h) => w * h,
        Shape.Empty => 0,
    }
}

fun origin(p: Point) -> Bool {
    match p {
        Point { x: 0, y: 0 } => true,
        _ => false,
    }
}

fun classify(n: Int) -> String {
    match n {
        0 => "zero",
        x if x < 0 => "negative",
        x if x > 10 => "big",
        1 => "one",
        _ => "other",
    }
}

fun main() {
    println(area(Shape.Rect(4, 5)));
    println(area(Shape.Circle(2)));
    println(area(Shape.Empty));
    println(origin(Point { x: 0, y: 0 }));
    println(origin(Point { x: 1, y: 0 }));
    println(classify(0));
    println(classify(-3));
    println(classify(42));
    println(classify(1));
    println(classify(7));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(
        stdout_of(&output),
        "20\n12\n0\ntrue\nfalse\nzero\nnegative\nbig\none\nother\n"
    );
}

#[test]
fn recursive_enum_with_first_variant_recursive() {
    // `Succ` appears before `Zero`, which exercises termination of the
    // exhaustiveness checker on recursive algebraic data types.
    let source = r#"
enum Nat { Succ(Nat), Zero }

fun to_int(n: Nat) -> Int {
    match n {
        Nat.Succ(inner) => 1 + to_int(inner),
        Nat.Zero => 0,
    }
}

fun main() {
    let three = Nat.Succ(Nat.Succ(Nat.Succ(Nat.Zero)));
    println(to_int(three));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "3\n");
}

#[test]
fn loops_break_continue_and_early_return() {
    let source = r#"
fun find(limit: Int) -> Int {
    var i = 0;
    while i < limit {
        i = i + 1;
        if i * i > 30 {
            return i;
        }
    }
    return -1;
}

fun main() {
    var acc = 0;
    var i = 0;
    while i < 6 {
        i = i + 1;
        if i == 2 { continue; }
        if i == 5 { break; }
        acc = acc + i;
    }
    println(acc);
    println(i);
    println(find(100));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "8\n5\n6\n");
}

#[test]
fn short_circuit_does_not_evaluate_rhs() {
    let source = r#"
fun main() {
    let a = false && panic("evaluated and");
    let b = true || panic("evaluated or");
    println(a);
    println(b);
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "false\ntrue\n");
}

#[test]
fn release_build_runs_same_program() {
    let dir = TempDir::new("release");
    let src = dir.write(
        "main.veyr",
        "fun main() {\n    println(\"release=\" + to_string(6 * 7));\n}\n",
    );
    let exe = dir.join("main");
    let build = veyrc()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .arg("--release")
        .output()
        .expect("run veyrc build --release");
    assert!(
        build.status.success(),
        "release build failed: {}",
        stderr_of(&build)
    );
    let run = Command::new(&exe).output().expect("run release binary");
    assert!(run.status.success());
    assert_eq!(stdout_of(&run), "release=42\n");
}

#[test]
fn check_accepts_and_rejects_without_output() {
    let dir = TempDir::new("check");
    let good = dir.write("good.veyr", "fun main() { println(1); }\n");
    let ok = veyrc().arg("check").arg(&good).output().unwrap();
    assert!(ok.status.success(), "stderr: {}", stderr_of(&ok));

    let bad = dir.write(
        "bad.veyr",
        "fun main() {\n    let x: Int = \"nope\";\n}\n",
    );
    let fail = veyrc().arg("check").arg(&bad).output().unwrap();
    assert!(!fail.status.success());
    let err = stderr_of(&fail);
    assert!(err.contains("error: type mismatch"), "{err}");
    assert!(err.contains("bad.veyr:2:"), "{err}");
}

#[test]
fn failed_build_leaves_no_artifact_or_temp_files() {
    let dir = TempDir::new("failed");
    let bad = dir.write(
        "bad.veyr",
        "fun main() {\n    let x: Int = true;\n}\n",
    );
    let out = dir.join("program");
    let build = veyrc()
        .arg("build")
        .arg(&bad)
        .arg("-o")
        .arg(&out)
        .output()
        .expect("run veyrc build");
    assert!(!build.status.success());
    assert!(stderr_of(&build).contains("type mismatch"));
    assert!(!Path::new(&out).exists(), "failed build created output");

    let entries: Vec<_> = fs::read_dir(&dir.path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(entries, vec!["bad.veyr".to_string()]);
}

#[test]
fn failed_build_preserves_previous_binary_atomically() {
    let dir = TempDir::new("atomic");
    let good = dir.write("main.veyr", "fun main() { println(\"old\"); }\n");
    let exe = dir.join("program");
    let build = veyrc()
        .arg("build")
        .arg(&good)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success());

    let bad = dir.write("main.veyr", "fun main() { let x: Int = \"bad\"; }\n");
    let rebuild = veyrc()
        .arg("build")
        .arg(&bad)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(!rebuild.status.success());

    // The old binary was not truncated or replaced by a partial file.
    let run = Command::new(&exe).output().expect("run previous binary");
    assert!(run.status.success());
    assert_eq!(stdout_of(&run), "old\n");
}

#[test]
fn diagnostics_report_missing_variant_and_exit_code() {
    let dir = TempDir::new("exhaustive");
    let src = dir.write(
        "main.veyr",
        "enum Color { Red, Green, Blue }\n\nfun main() {\n    let c = Color.Red;\n    let n = match c {\n        Color.Red => 1,\n        Color.Green => 2,\n    };\n    println(n);\n}\n",
    );
    let out = veyrc().arg("check").arg(&src).output().unwrap();
    assert!(!out.status.success());
    let err = stderr_of(&out);
    assert!(err.contains("non-exhaustive pattern match"), "{err}");
    assert!(err.contains("Color.Blue"), "{err}");
    assert!(err.contains("main.veyr:5:"), "{err}");
}

#[test]
fn parse_and_lex_errors_prevent_build() {
    let dir = TempDir::new("syntax");
    let parse_bad = dir.write("parse.veyr", "fun main() { let x = 1 println(x); }\n");
    let out_parse = dir.join("parse_out");
    let res = veyrc()
        .arg("build")
        .arg(&parse_bad)
        .arg("-o")
        .arg(&out_parse)
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(stderr_of(&res).contains("error:"));
    assert!(!out_parse.exists());

    let lex_bad = dir.write("lex.veyr", "fun main() { let x = ?; }\n");
    let out_lex = dir.join("lex_out");
    let res = veyrc()
        .arg("build")
        .arg(&lex_bad)
        .arg("-o")
        .arg(&out_lex)
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert!(stderr_of(&res).contains("unexpected character"));
    assert!(!out_lex.exists());
}

#[test]
fn runtime_assert_reports_failure_and_flushes_stdout() {
    let source = r#"
fun main() {
    println("before");
    assert(1 == 2);
    println("after");
}
"#;
    let output = compile_and_run(source);
    assert!(!output.status.success());
    assert_eq!(stdout_of(&output), "before\n");
    assert!(stderr_of(&output).contains("assertion failed"));
}

#[test]
fn runtime_panic_reports_message() {
    let source = r#"
fun main() {
    panic("kaboom");
}
"#;
    let output = compile_and_run(source);
    assert!(!output.status.success());
    assert!(stderr_of(&output).contains("panic: kaboom"));
}

#[test]
fn run_command_executes_program() {
    let dir = TempDir::new("run");
    let src = dir.write(
        "main.veyr",
        "fun main() { println(\"from run\"); }\n",
    );
    let out = veyrc().arg("run").arg(&src).output().unwrap();
    assert!(out.status.success(), "stderr: {}", stderr_of(&out));
    assert_eq!(stdout_of(&out), "from run\n");
}

#[test]
fn build_default_output_uses_source_stem_in_cwd() {
    let dir = TempDir::new("defaultout");
    let src = dir.write("hello.veyr", "fun main() { println(9); }\n");
    let build = veyrc()
        .current_dir(&dir.path)
        .arg("build")
        .arg(&src)
        .output()
        .expect("run veyrc build");
    assert!(build.status.success(), "stderr: {}", stderr_of(&build));
    let exe = dir.join("hello");
    assert!(exe.exists(), "expected default output at {}", exe.display());
    let run = Command::new(&exe).output().unwrap();
    assert_eq!(stdout_of(&run), "9\n");
}

#[test]
fn fun_keyword_word_operators_and_struct_shorthand() {
    let source = r#"
struct Point { x: Int, y: Int }

fun in_box(p: Point) -> Bool {
    not (p.x < 0 or p.y < 0) and p.x <= 10 and p.y <= 10
}

fun main() {
    let x = 3;
    let y = 4;
    let p = Point { x, y };
    let q = Point { x: x, y: y };
    println(in_box(p));
    println(in_box(q));
    println(not false and true or false);
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "true\ntrue\ntrue\n");
}

#[test]
fn let_mut_has_friendly_hint_and_newlines_end_statements() {
    let dir = TempDir::new("hints");
    let let_mut = dir.write(
        "let_mut.veyr",
        "fun main() {\n    let mut x = 1;\n    x = 2;\n}\n",
    );
    let out = veyrc().arg("check").arg(&let_mut).output().unwrap();
    assert!(!out.status.success());
    let err = stderr_of(&out);
    assert!(err.contains("`var`"), "{err}");

    let semi = dir.write("semi.veyr", "fun main() {\n    let x = 1\n    println(x)\n}\n");
    let out = veyrc().arg("check").arg(&semi).output().unwrap();
    assert!(out.status.success(), "{:?}", stderr_of(&out));
}

#[test]
fn groups_global_and_local_scopes() {
    let source = r#"
struct Point { x: Int, y: Int }
enum Difficulty { Easy, Hard }

group base {
    let step = 2;
}

group game {
    let title = "demo";
    var score = 10 + base.step;
    var active = true;
    var ratio = 1.5;
    var origin = Point { x: 3, y: 4 };
    var difficulty = Difficulty.Easy;
}

fun bump(n: Int) {
    game.score = game.score + n;
}

fun main() {
    println(game.title);
    println(game.score);
    bump(5);
    println(game.score);
    game.active = false;
    game.ratio = game.ratio * 2.0;
    game.difficulty = Difficulty.Hard;
    println(game.active);
    println(game.ratio);
    println(game.origin.x + game.origin.y);
    game.origin = Point { x: 10, y: 20 };
    println(game.origin.x + game.origin.y);
    println(match game.difficulty {
        Difficulty.Easy => "easy",
        Difficulty.Hard => "hard",
    });

    let bonus = 3;
    group local_run {
        var total = game.score + bonus;
        let label = "run";
    }
    println(local_run.total);
    local_run.total = local_run.total + 1;
    println(local_run.total);
    println(local_run.label);

    var i = 0;
    while i < 2 {
        group loop_group { var n = i + 10; }
        i = i + 1;
        println(loop_group.n);
    }
    {
        group local_run { var total = 99; }
        println(local_run.total);
    }
    println(local_run.total);
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(
        stdout_of(&output),
        "demo\n12\n17\nfalse\n3\n7\n30\nhard\n20\n21\nrun\n10\n11\n99\n21\n"
    );
}

#[test]
fn group_diagnostics_cover_scope_and_mutability() {
    let dir = TempDir::new("groups-diag");
    let src = dir.write(
        "groups.veyr",
        r#"
group config {
    let limit = 10;
    var count = 0;
}
fun main() {
    config.limit = 2;
    group local { let value = (); }
    println(local.value);
}
fun helper() {
    println(local.value);
}
"#,
    );
    let out = veyrc().arg("check").arg(&src).output().unwrap();
    assert!(!out.status.success());
    let err = stderr_of(&out);
    assert!(err.contains("immutable group member `@config::limit`"), "{err}");
    assert!(err.contains("cannot have type `Unit`"), "{err}");
    assert!(err.contains("undefined variable `local`"), "{err}");
}

#[test]
fn selfhost_file_io_and_cli_args() {
    let dir = TempDir::new("selfhost-io");
    let out_path = dir.join("out.txt");
    let source = format!(
        r#"
fun main() {{
    println(arg_count());
    println(arg(0));
    write_file("{out}", "hello\n");
    print(read_file("{out}"));
}}
"#,
        out = out_path.display()
    );
    let src = dir.write("main.veyr", &source);
    let exe = dir.join("main");
    let build = veyrc()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let run = Command::new(&exe).arg("first").output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(stdout_of(&run), "1\nfirst\nhello\n");
    assert_eq!(fs::read_to_string(&out_path).unwrap(), "hello\n");
}

#[test]
fn selfhost_io_and_arg_failures_panic() {
    let missing = compile_and_run(
        r#"
fun main() {
    let text = read_file("/definitely/not/a/real/veyr-file");
    println(text);
}
"#,
    );
    assert!(!missing.status.success());
    assert!(stderr_of(&missing).contains("panic:"), "{}", stderr_of(&missing));

    let arg_missing = compile_and_run(
        r#"
fun main() {
    println(arg(0));
}
"#,
    );
    assert!(!arg_missing.status.success());
    assert!(
        stderr_of(&arg_missing).contains("argument index out of range"),
        "{}",
        stderr_of(&arg_missing)
    );

    let dir = TempDir::new("selfhost-nul");
    let nul_path = dir.join("nul.bin");
    fs::write(&nul_path, [b'a', 0, b'b']).unwrap();
    let nul_source = format!(
        r#"
fun main() {{
    let text = read_file("{path}");
    println(text);
}}
"#,
        path = nul_path.display()
    );
    let nul = compile_and_run(&nul_source);
    assert!(!nul.status.success());
    assert!(stderr_of(&nul).contains("panic:"), "{}", stderr_of(&nul));
    assert!(stderr_of(&nul).contains("NUL"), "{}", stderr_of(&nul));

    let check_dir = TempDir::new("selfhost-io-type");
    let bad = check_dir.write(
        "bad.veyr",
        "fun main() { let text = read_file(1); }\n",
    );
    let out = veyrc().arg("check").arg(&bad).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("type mismatch"), "{}", stderr_of(&out));
}

#[test]
fn selfhost_byte_string_primitives() {
    let source = r#"
fun main() {
    let s = "hé";
    println(len(s));
    println(byte_at(s, 0));
    println(byte_at(s, 1));
    println(byte_at(s, 2));
    let mid = slice(s, 1, 3);
    println(len(mid));
    let rebuilt = byte_to_string(byte_at(s, 0))
        + byte_to_string(byte_at(s, 1))
        + byte_to_string(byte_at(s, 2));
    println(rebuilt == s);
    println(byte_to_string(65));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "3\n104\n195\n169\n2\ntrue\nA\n");
}

#[test]
fn selfhost_byte_primitives_panic_on_bad_ranges() {
    let cases = [
        (
            r#"fun main() { println(byte_at("a", -1)); }"#,
            "byte index out of range",
        ),
        (
            r#"fun main() { println(byte_at("a", 1)); }"#,
            "byte index out of range",
        ),
        (
            r#"fun main() { println(len(slice("abc", 2, 1))); }"#,
            "slice range out of bounds",
        ),
        (
            r#"fun main() { println(len(slice("abc", 0, 4))); }"#,
            "slice range out of bounds",
        ),
        (
            r#"fun main() { println(byte_to_string(0)); }"#,
            "byte value out of range",
        ),
        (
            r#"fun main() { println(byte_to_string(256)); }"#,
            "byte value out of range",
        ),
    ];
    for (source, expected) in cases {
        let output = compile_and_run(source);
        assert!(!output.status.success(), "expected panic for {source}");
        let err = stderr_of(&output);
        assert!(err.contains("panic:"), "{err}");
        assert!(err.contains(expected), "{err}");
    }

    let dir = TempDir::new("selfhost-byte-type");
    let bad1 = dir.write(
        "bad1.veyr",
        "fun main() { let x = byte_at(1, 0); }\n",
    );
    let out = veyrc().arg("check").arg(&bad1).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("type mismatch"), "{}", stderr_of(&out));

    let bad2 = dir.write(
        "bad2.veyr",
        "fun main() { let x = slice(\"a\", 0); }\n",
    );
    let out = veyrc().arg("check").arg(&bad2).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("expects 3 arguments"), "{}", stderr_of(&out));
}

#[test]
fn heap_is_collected_automatically() {
    let source = r#"
group keep {
    var text = "hel" + "lo";
    var point = Point { x: 1, y: 2 };
}

struct Point { x: Int, y: Int }

fun churn() {
    var s = "x";
    var i = 0;
    while i < 22 {
        s = s + s;
        i = i + 1;
    }
}

fun survivor(n: Int) -> String {
    var s = "v";
    var i = 0;
    while i < n {
        s = s + "!";
        i = i + 1;
    }
    s
}

fun main() {
    let kept = survivor(50);
    var round = 0;
    while round < 24 {
        churn();
        round = round + 1;
    }
    println(keep.text);
    println(keep.point.x + keep.point.y);
    println(len(kept));
    println(byte_at(kept, 49));
}
"#;
    let dir = TempDir::new("gc");
    let src = dir.write("main.veyr", source);
    let exe = dir.join("main");
    let build = veyrc()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));
    let run = Command::new(&exe)
        .env("VEYR_GC_STATS", "1")
        .output()
        .unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(stdout_of(&run), "hello\n3\n51\n33\n");
    let err = stderr_of(&run);
    let collections: u64 = err
        .split("collections=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    assert!(collections > 0, "expected automatic collections, got: {err}");
}

#[test]
fn list_values_work_across_element_types() {
    let source = r#"
struct Item { name: String, qty: Int }

fun total(items: List<Item>) -> Int {
    var sum = 0;
    var i = 0;
    while i < len(items) {
        sum = sum + list_get(items, i).qty;
        i = i + 1;
    }
    sum
}

fun main() {
    var xs: List<Int> = list();
    push(xs, 10);
    push(xs, 20);
    push(xs, 30);
    println(len(xs));
    println(list_get(xs, 1));
    list_set(xs, 1, 99);
    println(list_get(xs, 1));
    println(list_pop(xs));
    println(len(xs));

    var names: List<String> = list();
    push(names, "a");
    push(names, "bc");
    println(join(names));

    var items: List<Item> = list();
    push(items, Item { name: "pen", qty: 2 });
    push(items, Item { name: "book", qty: 5 });
    println(total(items));

    var floats: List<Float> = list();
    push(floats, 1.5);
    push(floats, 2.25);
    println(list_get(floats, 0) + list_get(floats, 1));

    var flags: List<Bool> = list();
    push(flags, true);
    push(flags, false);
    println(list_get(flags, 0) and not list_get(flags, 1));

    let alias = xs;
    push(alias, 7);
    println(len(xs));

    var nested: List<List<Int>> = list();
    push(nested, xs);
    println(list_get(list_get(nested, 0), 2));
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(
        stdout_of(&output),
        "3\n20\n99\n30\n2\nabc\n7\n3.75\ntrue\n3\n7\n"
    );
}

#[test]
fn list_misuse_is_diagnosed() {
    let cases = [
        (
            "fun main() { var xs = list(); }",
            "cannot infer the element type of `list()`",
        ),
        (
            "fun main() { var xs: List<Int> = list(); push(xs, \"s\"); }",
            "type mismatch",
        ),
        (
            "fun main() { var xs: List<Int> = list(); println(xs); }",
            "cannot print values of type",
        ),
        (
            "fun main() { let n = len(1); }",
            "`len` expects a String or List",
        ),
        (
            "fun main() { var xs: List<Unit> = list(); }",
            "`List<Unit>` is not supported",
        ),
        (
            "fun main() { push(1, 2); }",
            "`push` expects a List",
        ),
        (
            "fun main() { var xs: List<Int> = list(); var ys = list_get(xs, \"x\"); }",
            "type mismatch",
        ),
        (
            "struct List { x: Int }\nfun main() {}",
            "reserved for a builtin type",
        ),
        (
            "fun main() { var xs: List<Int, Int> = list(); }",
            "expects 1 type argument",
        ),
    ];
    for (source, expected) in cases {
        let dir = TempDir::new("list-diag");
        let src = dir.write("bad.veyr", source);
        let out = veyrc().arg("check").arg(&src).output().unwrap();
        assert!(!out.status.success(), "expected failure for {source}");
        let err = stderr_of(&out);
        assert!(err.contains(expected), "source `{source}` gave:\n{err}");
    }
}

#[test]
fn list_bounds_and_empty_pop_panic() {
    let cases = [
        (
            r#"fun main() { var xs: List<Int> = list(); println(list_get(xs, 0)); }"#,
            "list index out of range",
        ),
        (
            r#"fun main() { var xs: List<Int> = list(); list_set(xs, 2, 1); }"#,
            "list index out of range",
        ),
        (
            r#"fun main() { var xs: List<Int> = list(); println(list_pop(xs)); }"#,
            "pop from empty list",
        ),
    ];
    for (source, expected) in cases {
        let output = compile_and_run(source);
        assert!(!output.status.success(), "expected panic for {source}");
        let err = stderr_of(&output);
        assert!(err.contains("panic:"), "{err}");
        assert!(err.contains(expected), "{err}");
    }
}

#[test]
fn veyr_written_lexer_tokenizes_source() {
    let dir = TempDir::new("selfhost-lexer");
    let exe = dir.join("veyr-lex");
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../selfhost/main.veyr");
    let build = veyrc()
        .arg("build")
        .arg(&entry)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let sample = dir.write(
        "sample.veyr",
        "fun main() {\n    let x = 0x10 + 1_000;\n}\n",
    );
    let run = Command::new(&exe).arg(&sample).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(
        stdout_of(&run),
        "0..3 kw fun\n\
         4..8 ident main\n\
         8..9 punct (\n\
         9..10 punct )\n\
         11..12 punct {\n\
         12..13 newline\n\
         17..20 kw let\n\
         21..22 ident x\n\
         23..24 punct =\n\
         25..29 int 16\n\
         30..31 punct +\n\
         32..37 int 1000\n\
         37..38 punct ;\n\
         38..39 newline\n\
         39..40 punct }\n\
         40..41 newline\n\
         41..41 eof\n"
    );

    let broken = dir.write(
        "broken.veyr",
        "let s = \"abc\nlet n = 0b102;\nlet q = ?;\n",
    );
    let run = Command::new(&exe).arg(&broken).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    let out = stdout_of(&run);
    assert!(out.contains("error: unterminated string literal"), "{out}");
    assert!(out.contains("error: invalid digit in integer literal"), "{out}");
    assert!(out.contains("error: unexpected character at byte"), "{out}");
}

#[test]
fn veyr_written_parser_parses_repository_sources() {
    let dir = TempDir::new("selfhost-parser");
    let exe = dir.join("veyr-parse");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let entry = root.join("selfhost/parse_main.veyr");
    let build = veyrc()
        .arg("build")
        .arg(&entry)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let sample = dir.write(
        "sample.veyr",
        r#"import "./other.veyr";

struct Point { x: Int, y: Int }

enum Shape { Circle(Point, Float), Empty }

group g { var count = 0; let label = "x"; }

fun area(s: Shape) -> Float {
    match s {
        Shape.Circle(_, r) => 3.14 * r * r,
        Shape.Empty => 0.0,
    }
}

fun main() {
    let p = Point { x: 1, y: 2 };
    println(p.x);
}
"#,
    );
    let run = Command::new(&exe).arg(&sample).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(
        stdout_of(&run),
        "import ./other.veyr\n\
         struct Point fields=2\n\
         enum Shape variants=2\n\
         group g members=2\n\
         fun area params=1 stmts=0 tail=yes\n\
         fun main params=0 stmts=2 tail=no\n"
    );

    let mut sources: Vec<PathBuf> = Vec::new();
    for sub in ["examples", "selfhost"] {
        let mut entries: Vec<PathBuf> = fs::read_dir(root.join(sub))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().map_or(false, |ext| ext == "veyr"))
            .collect();
        entries.sort();
        sources.extend(entries);
    }
    assert!(!sources.is_empty(), "expected repository sources");
    for source in sources {
        let run = Command::new(&exe).arg(&source).output().unwrap();
        assert!(run.status.success(), "{}", source.display());
        let out = stdout_of(&run);
        assert!(!out.contains("parse error"), "{}:\n{out}", source.display());
        assert!(!out.contains("lex error"), "{}:\n{out}", source.display());
    }

    let broken = dir.write("broken.veyr", "fun main( {\n    let x = ;\n}\n");
    let run = Command::new(&exe).arg(&broken).output().unwrap();
    let out = stdout_of(&run);
    assert!(out.contains("parse error"), "{out}");
}

#[test]
fn multi_file_imports_are_manifestless() {
    let dir = TempDir::new("multi-file");
    dir.write(
        "math.veyr",
        r#"
import "./base.veyr";

fun double(x: Int) -> Int {
    return add(x, x);
}
"#,
    );
    dir.write(
        "base.veyr",
        r#"
fun add(a: Int, b: Int) -> Int {
    return a + b;
}
"#,
    );
    let entry = dir.write(
        "main.veyr",
        r#"
import "./math.veyr";
import "./base.veyr";

fun main() {
    println(double(21));
    println(add(1, 2));
}
"#,
    );
    let exe = dir.join("main");
    let build = veyrc()
        .arg("build")
        .arg(&entry)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));
    let run = Command::new(&exe).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(stdout_of(&run), "42\n3\n");
}

#[test]
fn multi_file_diagnostics_point_at_the_imported_file() {
    let dir = TempDir::new("multi-file-diag");
    dir.write("broken.veyr", "fun helper() -> Int {\n    return \"nope\";\n}\n");
    let entry = dir.write(
        "main.veyr",
        "import \"./broken.veyr\";\nfun main() { println(helper()); }\n",
    );
    let out = veyrc().arg("check").arg(&entry).output().unwrap();
    assert!(!out.status.success());
    let err = stderr_of(&out);
    assert!(err.contains("broken.veyr:2:12"), "{err}");
    assert!(err.contains("type mismatch"), "{err}");
}

#[test]
fn multi_file_missing_import_and_cycles_fail_cleanly() {
    let dir = TempDir::new("multi-file-errors");
    let missing = dir.write("missing.veyr", "import \"./nope.veyr\";\nfun main() {}\n");
    let out = veyrc().arg("build").arg(&missing).arg("-o").arg(dir.join("missing")).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("failed to read"), "{}", stderr_of(&out));
    assert!(!dir.join("missing").exists());

    dir.write("a.veyr", "import \"./b.veyr\";\nfun a() {}\n");
    dir.write("b.veyr", "import \"./a.veyr\";\nfun b() {}\n");
    let entry = dir.write("cycle.veyr", "import \"./a.veyr\";\nfun main() {}\n");
    let out = veyrc().arg("check").arg(&entry).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("import cycle"), "{}", stderr_of(&out));
}

#[test]
fn multi_file_import_syntax_is_checked() {
    let dir = TempDir::new("multi-file-syntax");
    let bad = dir.write("bad.veyr", "import 42;\nfun main() {}\n");
    let out = veyrc().arg("check").arg(&bad).output().unwrap();
    assert!(!out.status.success());
    assert!(
        stderr_of(&out).contains("expected a string path after `import`"),
        "{}",
        stderr_of(&out)
    );

    let empty = dir.write("empty.veyr", "import \"\";\nfun main() {}\n");
    let out = veyrc().arg("check").arg(&empty).output().unwrap();
    assert!(!out.status.success());
    assert!(stderr_of(&out).contains("import path cannot be empty"), "{}", stderr_of(&out));
}

#[test]
fn selfhost_mutable_struct_fields() {
    let source = r#"
struct Point { x: Int, y: Int }
struct Box { p: Point, label: String }

group data {
    var b = Box { p: Point { x: 1, y: 2 }, label: "a" };
    let fixed = Point { x: 9, y: 9 };
}

fun main() {
    var p = Point { x: 10, y: 20 };
    p.x = 30;
    var b = Box { p: p, label: "box" };
    b.p.y = 40;
    b.label = "changed";
    println(p.x);
    println(b.p.x + b.p.y);
    println(b.label);
    data.b.p.x = 7;
    data.b.label = "group";
    println(data.b.p.x + data.b.p.y);
    println(data.b.label);
}
"#;
    let output = compile_and_run(source);
    assert!(output.status.success(), "program failed: {:?}", output);
    assert_eq!(stdout_of(&output), "30\n70\nchanged\n9\ngroup\n");

    let dir = TempDir::new("selfhost-field-immutable");
    let bad = dir.write(
        "bad.veyr",
        "struct Point { x: Int, y: Int }\nfun main() { let p = Point { x: 1, y: 2 }; p.x = 5; }\n",
    );
    let out = veyrc().arg("check").arg(&bad).output().unwrap();
    assert!(!out.status.success());
    assert!(
        stderr_of(&out).contains("cannot assign to a field of an immutable place"),
        "{}",
        stderr_of(&out)
    );
}

fn escape_token_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out
}

fn rust_token_line(token: &veyrc::lexer::Token) -> String {
    use veyrc::lexer::TokenKind as K;
    let text = match &token.kind {
        K::Int(n) => format!("int {n}"),
        K::Underscore => "underscore".to_string(),
        K::Float(f) => format!("float {f}"),
        K::String(s) => format!("string \"{}\"", escape_token_text(s)),
        K::Ident(s) => format!("ident {s}"),
        K::Fn => "kw fun".to_string(),
        K::Let => "kw let".to_string(),
        K::Var => "kw var".to_string(),
        K::If => "kw if".to_string(),
        K::Else => "kw else".to_string(),
        K::While => "kw while".to_string(),
        K::For => "kw for".to_string(),
        K::Match => "kw match".to_string(),
        K::Struct => "kw struct".to_string(),
        K::Enum => "kw enum".to_string(),
        K::Group => "kw group".to_string(),
        K::Import => "kw import".to_string(),
        K::In => "kw in".to_string(),
        K::Return => "kw return".to_string(),
        K::Break => "kw break".to_string(),
        K::Continue => "kw continue".to_string(),
        K::True => "kw true".to_string(),
        K::False => "kw false".to_string(),
        K::LParen => "punct (".to_string(),
        K::RParen => "punct )".to_string(),
        K::LBrace => "punct {".to_string(),
        K::RBrace => "punct }".to_string(),
        K::Comma => "punct ,".to_string(),
        K::Colon => "punct :".to_string(),
        K::ColonColon => "punct ::".to_string(),
        K::Semicolon => "punct ;".to_string(),
        K::Newline => "newline".to_string(),
        K::Dot => "punct .".to_string(),
        K::DotDot => "punct ..".to_string(),
        K::DotDotEq => "punct ..=".to_string(),
        K::At => "punct @".to_string(),
        K::InterpStart(s) => format!("interp-start \"{}\"", escape_token_text(s)),
        K::InterpMid(s) => format!("interp-mid \"{}\"", escape_token_text(s)),
        K::InterpEnd(s) => format!("interp-end \"{}\"", escape_token_text(s)),
        K::Arrow => "punct ->".to_string(),
        K::FatArrow => "punct =>".to_string(),
        K::Plus => "punct +".to_string(),
        K::Minus => "punct -".to_string(),
        K::Star => "punct *".to_string(),
        K::Slash => "punct /".to_string(),
        K::Percent => "punct %".to_string(),
        K::Assign => "punct =".to_string(),
        K::EqEq => "punct ==".to_string(),
        K::NotEq => "punct !=".to_string(),
        K::Lt => "punct <".to_string(),
        K::Le => "punct <=".to_string(),
        K::Gt => "punct >".to_string(),
        K::Ge => "punct >=".to_string(),
        K::AndAnd => "punct &&".to_string(),
        K::OrOr => "punct ||".to_string(),
        K::Bang => "punct !".to_string(),
        K::Eof => "eof".to_string(),
    };
    format!("{}..{} {}", token.span.start, token.span.end, text)
}

// Floats are formatted by the VEYR lexer with `%.15g` and by Rust with its
// shortest-roundtrip Display, so compare their values instead of their text.
fn token_lines_match(expected: &str, actual: &str) -> bool {
    if expected == actual {
        return true;
    }
    let (Some((expected_pre, expected_float)), Some((actual_pre, actual_float))) = (
        expected.split_once(" float "),
        actual.split_once(" float "),
    ) else {
        return false;
    };
    if expected_pre != actual_pre {
        return false;
    }
    match (expected_float.parse::<f64>(), actual_float.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
        _ => false,
    }
}

#[test]
fn veyr_written_lexer_matches_rust_lexer() {
    let dir = TempDir::new("lexer-parity");
    let exe = dir.join("veyr-lex");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let mut sources: Vec<PathBuf> = Vec::new();
    for sub in ["examples", "selfhost"] {
        let mut entries: Vec<PathBuf> = fs::read_dir(root.join(sub))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().map_or(false, |ext| ext == "veyr"))
            .collect();
        entries.sort();
        sources.extend(entries);
    }
    assert!(!sources.is_empty(), "expected repository sources");
    for source_path in sources {
        let source = fs::read_to_string(&source_path).unwrap();
        let (tokens, errors) = veyrc::lexer::lex(&source);
        assert!(errors.is_empty(), "{}: {errors:?}", source_path.display());
        let expected: Vec<String> = tokens.iter().map(rust_token_line).collect();
        let run = Command::new(&exe).arg(&source_path).output().unwrap();
        assert!(run.status.success(), "{} failed", source_path.display());
        let actual: Vec<String> = stdout_of(&run).lines().map(str::to_string).collect();
        assert_eq!(
            expected.len(),
            actual.len(),
            "token count differs for {}",
            source_path.display()
        );
        for (index, (expected, actual)) in expected.iter().zip(actual.iter()).enumerate() {
            assert!(
                token_lines_match(expected, actual),
                "{} token {index} differs:\nexpected: {expected}\nactual:   {actual}",
                source_path.display()
            );
        }
    }
}

#[test]
fn veyr_written_diagnostics_match_stage0_renderer() {
    let dir = TempDir::new("selfhost-diag");
    let exe = dir.join("veyr-diag");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/diag_main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let source = "fun main() {\n    let s = \"héllo\";\r\n    println(s);\n}\n";
    let source_path = dir.join("sample.veyr");
    fs::write(&source_path, source.as_bytes()).unwrap();
    let path_text = source_path.to_str().unwrap();
    let hello = source.find("héllo").unwrap();
    let accented = source.find('é').unwrap();
    let spans = [
        (0usize, 3usize),
        (hello, hello + 7),
        (accented + 1, accented + 2),
        (14, 40),
        (source.len(), source.len()),
        (source.len() + 10, source.len() + 20),
        (30, 5),
        (0, source.len()),
    ];
    for (start, end) in spans {
        let expected = veyrc::diag::render(
            path_text,
            source,
            &[veyrc::diag::Diagnostic::error(
                "boom",
                veyrc::diag::Span::new(start, end),
            )],
        );
        let run = Command::new(&exe)
            .arg(path_text)
            .arg(start.to_string())
            .arg(end.to_string())
            .arg("boom")
            .output()
            .unwrap();
        assert!(run.status.success(), "{start}..{end} failed");
        assert_eq!(expected, stdout_of(&run), "span {start}..{end} differs");
    }
}

#[test]
fn veyr_written_module_loader_resolves_imports() {
    let dir = TempDir::new("selfhost-modules");
    let exe = dir.join("veyr-modules");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/modules_main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let project = dir.join("proj");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("b.veyr"), "fun b() {}\n").unwrap();
    fs::write(project.join("a.veyr"), "import \"./b.veyr\";\nfun a() {}\n").unwrap();
    fs::write(
        project.join("entry.veyr"),
        "import \"./a.veyr\";\nimport \"./b.veyr\";\nfun main() {}\n",
    )
    .unwrap();

    let run = Command::new(&exe).arg(project.join("entry.veyr")).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(
        stdout_of(&run),
        format!(
            "{}\n{}\n{}\n",
            project.join("b.veyr").display(),
            project.join("a.veyr").display(),
            project.join("entry.veyr").display()
        )
    );

    // A cycle is reported with the full chain and does not loop forever.
    fs::write(project.join("a.veyr"), "import \"./b.veyr\";\nfun a() {}\n").unwrap();
    fs::write(project.join("b.veyr"), "import \"./a.veyr\";\nfun b() {}\n").unwrap();
    let run = Command::new(&exe).arg(project.join("entry.veyr")).output().unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    let out = stdout_of(&run);
    assert!(out.contains("error: import cycle:"), "{out}");
    assert!(out.contains("a.veyr -> "), "{out}");
}

#[test]
fn veyr_written_sema_checks_programs() {
    let dir = TempDir::new("selfhost-sema");
    let exe = dir.join("veyr-check");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/check_main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    for example in fs::read_dir(root.join("examples")).unwrap() {
        let path = example.unwrap().path();
        if path.extension().map_or(true, |ext| ext != "veyr") {
            continue;
        }
        let run = Command::new(&exe).arg(&path).output().unwrap();
        assert!(run.status.success(), "{} failed", path.display());
        let out = stdout_of(&run);
        assert!(out.starts_with("ok: "), "{}:\n{out}", path.display());
    }

    let cases = [
        (
            "fun main() {\n    let x = 1 + \"two\";\n}\n",
            "operator `+` cannot be applied to `Int` and `String`",
        ),
        (
            "fun main() {\n    println(missing);\n}\n",
            "undefined variable `missing`",
        ),
        (
            "fun main() {\n    let x = 1;\n    x = 2;\n}\n",
            "cannot assign to immutable variable `x`",
        ),
        (
            "struct P { x: Int }\nfun main() {\n    var p = P { x: 1 };\n    p.y = 2;\n}\n",
            "struct `P` has no field `y`",
        ),
        (
            "fun f(a: Int) -> Int { a }\nfun main() {\n    let x = f(1, 2);\n}\n",
            "function `f` expects 1 argument(s), found 2",
        ),
    ];
    for (index, (source, expected)) in cases.iter().enumerate() {
        let path = dir.write(&format!("bad_{index}.veyr"), source);
        let run = Command::new(&exe).arg(&path).output().unwrap();
        assert!(run.status.success(), "bad_{index} failed");
        let out = stdout_of(&run);
        assert!(!out.contains("ok:"), "bad_{index} unexpectedly passed:\n{out}");
        assert!(out.contains(expected), "bad_{index} gave:\n{out}");
    }
}

#[test]
fn veyr_written_sema_checks_exhaustiveness_and_imports() {
    let dir = TempDir::new("selfhost-sema-exhaust");
    let exe = dir.join("veyr-check");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/check_main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    let cases: &[(&str, &str, bool)] = &[
        (
            "ok_enum.veyr",
            "enum Color { Red, Green, Blue }\nfun name(c: Color) -> String {\n    match c {\n        Color.Red => \"r\",\n        Color.Green => \"g\",\n        Color.Blue => \"b\",\n    }\n}\nfun main() { println(name(Color.Red)); }\n",
            true,
        ),
        (
            "bad_enum.veyr",
            "enum Color { Red, Green, Blue }\nfun name(c: Color) -> String {\n    match c {\n        Color.Red => \"r\",\n        Color.Green => \"g\",\n    }\n}\nfun main() { println(name(Color.Red)); }\n",
            false,
        ),
        (
            "bad_bool.veyr",
            "fun f(b: Bool) -> Int {\n    match b {\n        true => 1,\n    }\n}\nfun main() { println(f(true)); }\n",
            false,
        ),
        (
            "guarded.veyr",
            "fun f(b: Bool) -> Int {\n    match b {\n        true => 1,\n        false if b => 2,\n        _ => 3,\n    }\n}\nfun main() { println(f(true)); }\n",
            true,
        ),
        (
            "bad_guard.veyr",
            "fun f(b: Bool) -> Int {\n    match b {\n        true => 1,\n        false if b => 2,\n    }\n}\nfun main() { println(f(true)); }\n",
            false,
        ),
        (
            "nested.veyr",
            "fun f(a: Bool, b: Bool) -> Int {\n    match a {\n        true => match b { true => 1, false => 2 },\n        false => match b { true => 3, false => 4 },\n    }\n}\nfun main() { println(f(true, false)); }\n",
            true,
        ),
        (
            "recursive.veyr",
            "enum Nat { Zero, Succ(Nat) }\nfun f(n: Nat) -> Int {\n    match n {\n        Nat.Zero => 0,\n        Nat.Succ(inner) => 1,\n    }\n}\nfun main() { println(f(Nat.Zero)); }\n",
            true,
        ),
        (
            "empty_enum.veyr",
            "enum Void {}\nfun f(v: Void) -> Int {\n    match v {}\n}\nfun main() {}\n",
            true,
        ),
    ];
    for (name, source, should_pass) in cases {
        let path = dir.write(name, source);
        let run = Command::new(&exe).arg(&path).output().unwrap();
        assert!(run.status.success(), "{name} failed");
        let out = stdout_of(&run);
        if *should_pass {
            assert!(out.starts_with("ok: "), "{name}:\n{out}");
        } else {
            assert!(
                out.contains("non-exhaustive pattern match"),
                "{name}:\n{out}"
            );
            assert!(!out.contains("ok:"), "{name}:\n{out}");
        }
    }

    // Import-aware checking: a project is checked as one program.
    let project = dir.join("proj");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("lib.veyr"),
        "fun twice(x: Int) -> Int { x + x }\n",
    )
    .unwrap();
    fs::write(
        project.join("main.veyr"),
        "import \"./lib.veyr\";\nfun main() { println(twice(2)); }\n",
    )
    .unwrap();
    let run = Command::new(&exe)
        .arg(project.join("main.veyr"))
        .output()
        .unwrap();
    assert!(run.status.success(), "project failed");
    let out = stdout_of(&run);
    assert!(
        out.starts_with("ok: 2 functions"),
        "import-aware check failed:\n{out}"
    );

    // The VEYR-written checker accepts its own import graph.
    let run = Command::new(&exe)
        .arg(root.join("selfhost/check_main.veyr"))
        .output()
        .unwrap();
    assert!(run.status.success(), "self-check failed");
    let out = stdout_of(&run);
    assert!(out.starts_with("ok: "), "self-check:\n{out}");
}

#[test]
fn veyr_written_sema_lowers_to_hir() {
    let dir = TempDir::new("selfhost-hir");
    let exe = dir.join("veyr-hir");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let build = veyrc()
        .arg("build")
        .arg(root.join("selfhost/hir_main.veyr"))
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));

    for example in fs::read_dir(root.join("examples")).unwrap() {
        let path = example.unwrap().path();
        if path.extension().map_or(true, |ext| ext != "veyr") {
            continue;
        }
        let run = Command::new(&exe).arg(&path).output().unwrap();
        assert!(run.status.success(), "{} failed", path.display());
        let out = stdout_of(&run);
        assert!(
            out.starts_with("hir ok: functions="),
            "{}:\n{out}",
            path.display()
        );
    }

    let good = dir.write(
        "good.veyr",
        "struct Point { x: Int, y: Int }\n\
enum Shape { Dot, Line(Point, Point) }\n\
group counters { var total = 0; }\n\
fun dist2(a: Point, b: Point) -> Int {\n\
    let dx = a.x - b.x;\n\
    let dy = a.y - b.y;\n\
    dx * dx + dy * dy\n\
}\n\
fun fb(n: Int) -> String {\n\
    match n {\n\
        1 => \"one\",\n\
        _ if n > 1 => \"many\",\n\
        _ => \"other\",\n\
    }\n\
}\n\
fun main() {\n\
    let p = Point { x: 1, y: 2 };\n\
    let q = Point { y: 4, x: 3 };\n\
    let xs: List<Int> = list();\n\
    push(xs, dist2(p, q));\n\
    let shape = Shape.Line(p, q);\n\
    var sum = match shape {\n\
        Shape.Dot => 0,\n\
        Shape.Line(a, b) => dist2(a, b),\n\
    };\n\
    group local { var bump = 1; }\n\
    local.bump = local.bump + counters.total;\n\
    counters.total = sum + len(xs);\n\
    while sum > 0 {\n\
        sum = sum - 1;\n\
        if sum == 1 { continue; }\n\
        if sum == 0 { break; }\n\
    }\n\
    println(fb(sum) + to_string(counters.total));\n\
}\n",
    );
    let run = Command::new(&exe).arg(&good).output().unwrap();
    assert!(run.status.success(), "good program failed");
    let out = stdout_of(&run);
    assert!(
        out.starts_with("hir ok: functions=3 structs=1 enums=1 groups=1 locals="),
        "good program:\n{out}"
    );

    let cases = [
        (
            "fun main() {\n    let x = 1 + \"two\";\n}\n",
            "operator `+` cannot be applied to `Int` and `String`",
        ),
        (
            "enum Color { Red, Green }\nfun main() {\n    let c = Color.Red;\n    match c { Color.Red => println(\"r\") }\n}\n",
            "non-exhaustive pattern match",
        ),
        (
            "fun main() {\n    let x = 1;\n    x = 2;\n}\n",
            "cannot assign to immutable variable `x`",
        ),
        (
            "struct P { x: Int }\nfun main() {\n    var p = P { x: 1 };\n    p.y = 2;\n}\n",
            "struct `P` has no field `y`",
        ),
    ];
    for (index, (source, expected)) in cases.iter().enumerate() {
        let path = dir.write(&format!("bad_{index}.veyr"), source);
        let run = Command::new(&exe).arg(&path).output().unwrap();
        assert!(run.status.success(), "bad_{index} failed");
        let out = stdout_of(&run);
        assert!(!out.contains("hir ok:"), "bad_{index} unexpectedly lowered:\n{out}");
        assert!(out.contains(expected), "bad_{index} gave:\n{out}");
    }
}

#[test]
fn repository_examples_compile_and_run() {
    let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut examples: Vec<PathBuf> = fs::read_dir(&examples_dir)
        .expect("read examples directory")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("veyr"))
        .collect();
    examples.sort();
    assert!(!examples.is_empty(), "no examples found");

    let dir = TempDir::new("examples");
    for (idx, example) in examples.iter().enumerate() {
        let exe = dir.join(&format!("example{idx}"));
        let build = veyrc()
            .arg("build")
            .arg(example)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap_or_else(|e| panic!("failed to run veyrc for {}: {e}", example.display()));
        assert!(
            build.status.success(),
            "example {} failed to build:\n{}",
            example.display(),
            stderr_of(&build)
        );
        let run = Command::new(&exe)
            .output()
            .unwrap_or_else(|e| panic!("failed to run {}: {e}", example.display()));
        assert!(
            run.status.success(),
            "example {} failed at runtime:\n{}",
            example.display(),
            stderr_of(&run)
        );
    }
}

// --- VEYR-written self-hosted CLI tests ----------------------------------

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn selfhost_runtime() -> PathBuf {
    repo_root().join("selfhost/runtime.veyr")
}

fn run_command_ok(mut command: Command, label: &str) -> Output {
    let output = command
        .output()
        .unwrap_or_else(|e| panic!("failed to run {label}: {e}"));
    assert!(
        output.status.success(),
        "{label} failed:\nstdout: {}\nstderr: {}",
        stdout_of(&output),
        stderr_of(&output)
    );
    output
}

fn emit_selfhost_asm(native: &Path, runtime: &Path, entry: &Path, out: &Path) {
    let output = Command::new(native)
        .arg("--runtime")
        .arg(runtime)
        .arg(entry)
        .output()
        .expect("run selfhost asm emitter");
    assert!(
        output.status.success(),
        "asm emit failed for {}:\n{}",
        entry.display(),
        stderr_of(&output)
    );
    fs::write(out, &output.stdout).expect("write emitted assembly");
}

/// Bootstrap and cache the VEYR-written `veyr` CLI using Stage0, exactly as
/// documented for source builds: Stage0 builds the asm emitter, that emitter
/// plus the VEYR runtime bootstraps the VEYR assembler, and the pair builds
/// the CLI itself.
fn selfhost_veyr() -> &'static PathBuf {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let root = repo_root();
        let cache = root.join("target/selfhost-test");
        fs::create_dir_all(&cache).expect("create selfhost test cache");

        let native = cache.join("veyr-native");
        let mut build_native = veyrc();
        build_native
            .arg("build")
            .arg(root.join("selfhost/native_main.veyr"))
            .arg("-o")
            .arg(&native);
        run_command_ok(build_native, "Stage0 build veyr-native");

        let runtime = root.join("selfhost/runtime.veyr");
        let asm_main_s = cache.join("asm_main.s");
        emit_selfhost_asm(
            &native,
            &runtime,
            &root.join("selfhost/asm_main.veyr"),
            &asm_main_s,
        );
        let veyr_asm = cache.join("veyr-asm");
        let cc = std::env::var_os("VEYR_CC").unwrap_or_else(|| "cc".into());
        let mut build_asm = Command::new(cc);
        build_asm
            .args(["-nostdlib", "-static", "-no-pie"])
            .arg(&asm_main_s)
            .arg("-o")
            .arg(&veyr_asm);
        run_command_ok(build_asm, "compile bootstrapped veyr-asm");

        let cli_s = cache.join("veyr_cli.s");
        emit_selfhost_asm(
            &native,
            &runtime,
            &root.join("selfhost/veyr_cli.veyr"),
            &cli_s,
        );
        let veyr = cache.join("veyr");
        let mut assemble_cli = Command::new(&veyr_asm);
        assemble_cli.arg(&cli_s).arg(&veyr);
        run_command_ok(assemble_cli, "assemble VEYR CLI");
        veyr
    })
}

fn selfhost_build(source: &Path, exe: &Path) -> Output {
    selfhost_veyr()
        .command()
        .arg("build")
        .arg(source)
        .arg("--runtime")
        .arg(selfhost_runtime())
        .arg("-o")
        .arg(exe)
        .output()
        .expect("run VEYR CLI build")
}

trait PathCommand {
    fn command(&self) -> Command;
}

impl PathCommand for PathBuf {
    fn command(&self) -> Command {
        Command::new(self)
    }
}

fn selfhost_compile_and_run(source: &str) -> Output {
    let dir = TempDir::new("selfhost-program");
    let src = dir.write("main.veyr", source);
    let exe = dir.join("main");
    let build = selfhost_build(&src, &exe);
    assert!(
        build.status.success(),
        "VEYR CLI build failed:\nstdout: {}\nstderr: {}",
        stdout_of(&build),
        stderr_of(&build)
    );
    Command::new(&exe).output().expect("run VEYR-built exe")
}

#[test]
fn veyr_written_cli_matches_stage0_on_examples() {
    let dir = TempDir::new("veyr-cli-examples");
    let examples_dir = repo_root().join("examples");
    let mut examples: Vec<PathBuf> = fs::read_dir(&examples_dir)
        .expect("read examples directory")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("veyr"))
        .collect();
    examples.sort();
    assert!(!examples.is_empty(), "no examples found");

    for (index, example) in examples.iter().enumerate() {
        let stage0_exe = dir.join(&format!("stage0-{index}"));
        let build0 = veyrc()
            .arg("build")
            .arg(example)
            .arg("-o")
            .arg(&stage0_exe)
            .output()
            .unwrap();
        assert!(
            build0.status.success(),
            "Stage0 build failed for {}:\n{}",
            example.display(),
            stderr_of(&build0)
        );
        let run0 = Command::new(&stage0_exe).output().unwrap();
        assert!(run0.status.success(), "Stage0 example failed: {:?}", run0);

        let stage1_exe = dir.join(&format!("stage1-{index}"));
        let build1 = selfhost_build(example, &stage1_exe);
        assert!(
            build1.status.success(),
            "VEYR CLI build failed for {}:\n{}",
            example.display(),
            stderr_of(&build1)
        );
        let run1 = Command::new(&stage1_exe).output().unwrap();
        assert!(
            run1.status.success(),
            "VEYR CLI example failed for {}:\n{}",
            example.display(),
            stderr_of(&run1)
        );
        assert_eq!(
            stdout_of(&run1),
            stdout_of(&run0),
            "runtime output differs for {}",
            example.display()
        );
        assert_eq!(stderr_of(&run1), stderr_of(&run0));

        let via_run = selfhost_veyr()
            .command()
            .arg("run")
            .arg(example)
            .arg("--runtime")
            .arg(selfhost_runtime())
            .output()
            .unwrap();
        assert!(
            via_run.status.success(),
            "VEYR CLI run failed for {}:\n{}",
            example.display(),
            stderr_of(&via_run)
        );
        assert_eq!(
            stdout_of(&via_run),
            stdout_of(&run0),
            "run output differs for {}",
            example.display()
        );
    }
}

#[test]
fn veyr_written_runtime_language_features_match_stage0() {
    let source = r#"
struct Point { x: Int, y: Int }
enum Shape { Dot, Line(Point, Point), Rect(Int, Int) }
struct Item { name: String, qty: Int }

group state {
    var total = 0;
    let label = "sum";
    var origin = Point { x: 1, y: 2 };
}

fun area(s: Shape) -> Int {
    match s {
        Shape.Dot => 0,
        Shape.Line(a, b) => b.x - a.x + b.y - a.y,
        Shape.Rect(w, h) => w * h,
    }
}

fun classify(n: Int) -> String {
    match n {
        0 => "zero",
        x if x < 0 => "neg",
        1 => "one",
        _ => "other",
    }
}

fun find(limit: Int) -> Int {
    var i = 0;
    while i < limit {
        i = i + 1;
        if i * i > 30 {
            return i;
        }
    }
    return -1;
}

fun item_total(items: List<Item>) -> Int {
    var sum = 0;
    var i = 0;
    while i < len(items) {
        sum = sum + list_get(items, i).qty;
        i = i + 1;
    }
    sum
}

fun main() {
    var xs: List<Int> = list();
    push(xs, 10);
    push(xs, 20);
    push(xs, 30);
    println(len(xs));
    list_set(xs, 1, 99);
    println(list_get(xs, 1));
    println(list_pop(xs));
    println(len(xs));

    var names: List<String> = list();
    push(names, "ab");
    push(names, "cd");
    println(join(names));

    var items: List<Item> = list();
    push(items, Item { name: "pen", qty: 2 });
    push(items, Item { name: "book", qty: 5 });
    println(item_total(items));

    var nested: List<List<Int>> = list();
    push(nested, xs);
    println(list_get(list_get(nested, 0), 0));

    println(area(Shape.Dot));
    println(area(Shape.Line(Point { x: 1, y: 2 }, Point { x: 4, y: 6 })));
    println(area(Shape.Rect(4, 5)));
    println(classify(0));
    println(classify(-3));
    println(classify(42));

    var p = Point { x: 1, y: 2 };
    p.x = p.x + 4;
    println(p.x);
    state.origin.y = 9;
    state.total = p.x + state.origin.y;
    println(state.label + "=" + to_string(state.total));

    group local { var bump = 3; }
    local.bump = local.bump + 2;
    println(local.bump);

    println(not false and true or false);
    println(7 / 2);
    println(7 % 3);
    println(1.5 * 4.0 + 0.25);
    println(to_float(3) / 2.0);
    println(0.1 + 0.2);
    println(to_string(true) + ":" + to_string(42));

    let text = "hé";
    println(len(text));
    println(byte_at(text, 0));
    println(byte_at(text, 1));
    println(byte_at(text, 2));
    let mid = slice(text, 1, 3);
    println(len(mid));
    println(byte_to_string(65));
    println(find(100));
}
"#;
    let dir = TempDir::new("veyr-cli-features");
    let src = dir.write("main.veyr", source);
    let stage0_exe = dir.join("stage0");
    let build0 = veyrc()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&stage0_exe)
        .output()
        .unwrap();
    assert!(build0.status.success(), "Stage0 build failed:\n{}", stderr_of(&build0));
    let run0 = Command::new(&stage0_exe).output().unwrap();
    assert!(run0.status.success(), "Stage0 run failed: {:?}", run0);

    let stage1_exe = dir.join("stage1");
    let build1 = selfhost_build(&src, &stage1_exe);
    assert!(build1.status.success(), "VEYR build failed:\n{}", stderr_of(&build1));
    let run1 = Command::new(&stage1_exe).output().unwrap();
    assert!(run1.status.success(), "VEYR run failed:\n{}", stderr_of(&run1));

    assert_eq!(stdout_of(&run1), stdout_of(&run0));
    assert_eq!(stderr_of(&run1), stderr_of(&run0));
    assert_eq!(
        stdout_of(&run1),
        "3\n99\n30\n2\nabcd\n7\n10\n0\n7\n20\nzero\nneg\nother\n5\nsum=14\n5\ntrue\n3\n1\n6.25\n1.5\n0.3\ntrue:42\n3\n104\n195\n169\n2\nA\n6\n"
    );
}

#[test]
fn veyr_written_cli_file_io_and_program_args() {
    let dir = TempDir::new("veyr-cli-io");
    let out_path = dir.join("io.txt");
    let source = format!(
        r#"
fun main() {{
    println(arg_count());
    var i = 0;
    while i < arg_count() {{
        println(arg(i));
        i = i + 1;
    }}
    write_file("{path}", "hello\n");
    print(read_file("{path}"));
}}
"#,
        path = out_path.display()
    );
    let src = dir.write("io.veyr", &source);
    let exe = dir.join("io");
    let build = selfhost_build(&src, &exe);
    assert!(build.status.success(), "build failed:\n{}", stderr_of(&build));
    let run = Command::new(&exe)
        .arg("one")
        .arg("two")
        .output()
        .unwrap();
    assert!(run.status.success(), "run failed:\n{}", stderr_of(&run));
    assert_eq!(stdout_of(&run), "2\none\ntwo\nhello\n");
    assert_eq!(fs::read_to_string(&out_path).unwrap(), "hello\n");

    let via_run = selfhost_veyr()
        .command()
        .arg("run")
        .arg(&src)
        .arg("--runtime")
        .arg(selfhost_runtime())
        .arg("--")
        .arg("one")
        .arg("two")
        .output()
        .unwrap();
    assert!(via_run.status.success(), "run failed:\n{}", stderr_of(&via_run));
    assert_eq!(stdout_of(&via_run), "2\none\ntwo\nhello\n");
}

#[test]
fn veyr_written_runtime_panics_asserts_and_exit_codes() {
    let panic_out = selfhost_compile_and_run(
        r#"
fun main() {
    println("before");
    panic("kaboom");
}
"#,
    );
    assert!(!panic_out.status.success());
    assert_eq!(panic_out.status.code(), Some(134));
    assert_eq!(stdout_of(&panic_out), "before\n");
    assert!(stderr_of(&panic_out).contains("panic: kaboom"), "{}", stderr_of(&panic_out));

    let assert_out = selfhost_compile_and_run(
        r#"
fun main() {
    println("before");
    assert(1 == 2);
    println("after");
}
"#,
    );
    assert!(!assert_out.status.success());
    assert_eq!(assert_out.status.code(), Some(134));
    assert_eq!(stdout_of(&assert_out), "before\n");
    assert!(stderr_of(&assert_out).contains("assertion failed"), "{}", stderr_of(&assert_out));

    let list_out = selfhost_compile_and_run(
        r#"fun main() { var xs: List<Int> = list(); println(list_get(xs, 0)); }"#,
    );
    assert!(!list_out.status.success());
    assert!(stderr_of(&list_out).contains("list index out of range"), "{}", stderr_of(&list_out));

    let byte_out = selfhost_compile_and_run(r#"fun main() { println(byte_at("a", 2)); }"#);
    assert!(!byte_out.status.success());
    assert!(stderr_of(&byte_out).contains("byte index out of range"), "{}", stderr_of(&byte_out));

    let arg_out = selfhost_compile_and_run(r#"fun main() { println(arg(0)); }"#);
    assert!(!arg_out.status.success());
    assert!(stderr_of(&arg_out).contains("argument index out of range"), "{}", stderr_of(&arg_out));

    // `veyr run` propagates the child program's normal exit status.
    let dir = TempDir::new("veyr-cli-exit");
    let src = dir.write(
        "exit.veyr",
        "fun main() {\n    if arg_count() > 0 { panic(\"boom\"); }\n}\n",
    );
    let ok = selfhost_veyr()
        .command()
        .arg("run")
        .arg(&src)
        .arg("--runtime")
        .arg(selfhost_runtime())
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "stderr: {}", stderr_of(&ok));
    let failed = selfhost_veyr()
        .command()
        .arg("run")
        .arg(&src)
        .arg("--runtime")
        .arg(selfhost_runtime())
        .arg("--")
        .arg("trigger")
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(134));
    assert!(stderr_of(&failed).contains("panic: boom"), "{}", stderr_of(&failed));
}

#[test]
fn veyr_written_cli_check_diagnostics_and_imports() {
    let dir = TempDir::new("veyr-cli-diagnostics");
    let good = dir.write(
        "good.veyr",
        "struct P { x: Int }\nfun main() { let p = P { x: 2 }; println(p.x); }\n",
    );
    let ok = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&good)
        .output()
        .unwrap();
    assert!(ok.status.success(), "stderr: {}", stderr_of(&ok));
    assert_eq!(stdout_of(&ok), "");
    assert_eq!(stderr_of(&ok), "");

    let bad = dir.write(
        "bad.veyr",
        "fun main() {\n    let x: Int = true;\n    println(y);\n}\n",
    );
    let out = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&bad)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = stderr_of(&out);
    assert!(err.contains("error: type mismatch: expected `Int`, found `Bool`"), "{err}");
    assert!(err.contains("error: undefined variable `y`"), "{err}");
    assert!(err.contains(&format!("--> {}:2:", bad.display())), "{err}");
    assert!(err.contains(&format!("--> {}:3:", bad.display())), "{err}");
    assert!(err.contains('^'), "{err}");

    let lex_bad = dir.write("lex.veyr", "fun main() { let x = ?; }\n");
    let lex = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&lex_bad)
        .output()
        .unwrap();
    assert_eq!(lex.status.code(), Some(1));
    assert!(stderr_of(&lex).contains("unexpected character"), "{}", stderr_of(&lex));

    let parse_bad = dir.write("parse.veyr", "fun main( {\n    let x = ;\n}\n");
    let parse = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&parse_bad)
        .output()
        .unwrap();
    assert_eq!(parse.status.code(), Some(1));
    assert!(stderr_of(&parse).contains("error:"), "{}", stderr_of(&parse));

    let missing_file = dir.join("missing.veyr");
    let missing = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&missing_file)
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        stderr_of(&missing).contains("failed to read") && stderr_of(&missing).contains("missing.veyr"),
        "{}",
        stderr_of(&missing)
    );

    // Missing imported files fail gracefully without panicking and create no output.
    let missing_import = dir.write(
        "missing_import.veyr",
        "import \"./nope.veyr\";\nfun main() {}\n",
    );
    let missing_out = dir.join("missing_import_out");
    let check_imp = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&missing_import)
        .output()
        .unwrap();
    assert_eq!(check_imp.status.code(), Some(1));
    assert!(stderr_of(&check_imp).contains("failed to read"), "{}", stderr_of(&check_imp));
    assert!(stderr_of(&check_imp).contains("nope.veyr"), "{}", stderr_of(&check_imp));
    let build_imp = selfhost_build(&missing_import, &missing_out);
    assert_eq!(build_imp.status.code(), Some(1));
    assert!(!missing_out.exists());

    // Import cycles are reported with the chain.
    dir.write("cycle_a.veyr", "import \"./cycle_b.veyr\";\nfun a() {}\n");
    dir.write("cycle_b.veyr", "import \"./cycle_a.veyr\";\nfun b() {}\n");
    let cycle = dir.write(
        "cycle.veyr",
        "import \"./cycle_a.veyr\";\nfun main() {}\n",
    );
    let cycle_out = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&cycle)
        .output()
        .unwrap();
    assert_eq!(cycle_out.status.code(), Some(1));
    assert!(stderr_of(&cycle_out).contains("import cycle:"), "{}", stderr_of(&cycle_out));

    // Imported-file diagnostics retain the imported path and source line.
    dir.write("broken.veyr", "fun helper() -> Int {\n    return \"nope\";\n}\n");
    let imported_bad = dir.write(
        "imported_bad.veyr",
        "import \"./broken.veyr\";\nfun main() { println(helper()); }\n",
    );
    let imported_diag = selfhost_veyr()
        .command()
        .arg("check")
        .arg(&imported_bad)
        .output()
        .unwrap();
    assert_eq!(imported_diag.status.code(), Some(1));
    let imported_err = stderr_of(&imported_diag);
    assert!(imported_err.contains("broken.veyr:2:"), "{imported_err}");
    assert!(imported_err.contains("type mismatch"), "{imported_err}");

    // Manifestless multi-file build and run.
    dir.write("math.veyr", "fun double(x: Int) -> Int { x + x }\n");
    let multiline = dir.write(
        "multi.veyr",
        "import \"./math.veyr\";\nfun main() { println(double(21)); }\n",
    );
    let multi_exe = dir.join("multi");
    let build = selfhost_build(&multiline, &multi_exe);
    assert!(build.status.success(), "stderr: {}", stderr_of(&build));
    let run = Command::new(&multi_exe).output().unwrap();
    assert!(run.status.success());
    assert_eq!(stdout_of(&run), "42\n");
}

#[test]
fn veyr_written_cli_build_is_atomic_and_self_contained() {
    let dir = TempDir::new("veyr-cli-atomic");
    let src = dir.write("app.veyr", "fun main() { println(\"old\"); }\n");
    let exe = dir.join("app");
    let build = selfhost_build(&src, &exe);
    assert!(build.status.success(), "stderr: {}", stderr_of(&build));
    let first = Command::new(&exe).output().unwrap();
    assert!(first.status.success());
    assert_eq!(stdout_of(&first), "old\n");

    // A failed rebuild leaves the previous binary intact and no temp files.
    let _bad = dir.write("app.veyr", "fun main() { let x: Int = true; }\n");
    let failed = selfhost_build(&src, &exe);
    assert_eq!(failed.status.code(), Some(1));
    assert!(stderr_of(&failed).contains("type mismatch"), "{}", stderr_of(&failed));
    let preserved = Command::new(&exe).output().unwrap();
    assert!(preserved.status.success());
    assert_eq!(stdout_of(&preserved), "old\n");

    // A failed build of a new output leaves no artifact.
    let bad = dir.write("bad.veyr", "fun main() { let x: Int = true; }\n");
    let new_exe = dir.join("never");
    let failed_new = selfhost_build(&bad, &new_exe);
    assert_eq!(failed_new.status.code(), Some(1));
    assert!(!new_exe.exists());

    let leftovers: Vec<String> = fs::read_dir(&dir.path)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("veyr-tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temporary files left behind: {leftovers:?}");

    // Default output uses the source stem in the current directory; -O works.
    let default_dir = TempDir::new("veyr-cli-default");
    let hello = default_dir.write(
        "hello.veyr",
        "fun main() { println(\"default\"); }\n",
    );
    let build_default = selfhost_veyr()
        .command()
        .current_dir(&default_dir.path)
        .arg("build")
        .arg(&hello)
        .arg("--release")
        .arg("--runtime")
        .arg(selfhost_runtime())
        .output()
        .unwrap();
    assert!(
        build_default.status.success(),
        "stderr: {}",
        stderr_of(&build_default)
    );
    let default_exe = default_dir.join("hello");
    assert!(default_exe.exists(), "default output missing");
    let run_default = Command::new(&default_exe).output().unwrap();
    assert!(run_default.status.success());
    assert_eq!(stdout_of(&run_default), "default\n");

    // Installed layout: `<prefix>/bin/veyr` finds `<prefix>/lib/veyr/runtime.veyr`.
    let install = TempDir::new("veyr-cli-install");
    let bin_dir = install.path.join("bin");
    let lib_dir = install.path.join("lib/veyr");
    fs::create_dir_all(&bin_dir).unwrap();
    fs::create_dir_all(&lib_dir).unwrap();
    let installed_veyr = bin_dir.join("veyr");
    fs::copy(selfhost_veyr(), &installed_veyr).expect("copy veyr binary");
    fs::copy(selfhost_runtime(), lib_dir.join("runtime.veyr")).expect("copy runtime");
    let work = TempDir::new("veyr-cli-install-work");
    let hello2 = work.write("hello.veyr", "fun main() { println(\"installed\"); }\n");
    let installed_exe = work.join("hello");
    let build_installed = Command::new(&installed_veyr)
        .current_dir(&work.path)
        .arg("build")
        .arg(&hello2)
        .arg("-o")
        .arg(&installed_exe)
        .output()
        .unwrap();
    assert!(
        build_installed.status.success(),
        "installed build failed:\n{}",
        stderr_of(&build_installed)
    );
    let run_installed = Command::new(&installed_exe).output().unwrap();
    assert!(run_installed.status.success());
    assert_eq!(stdout_of(&run_installed), "installed\n");

    // Explicitly missing runtime fails cleanly with no output artifact.
    let missing_runtime_exe = dir.join("missing_runtime");
    let missing_runtime = selfhost_veyr()
        .command()
        .arg("build")
        .arg(&src)
        .arg("-o")
        .arg(&missing_runtime_exe)
        .arg("--runtime")
        .arg(dir.join("not_runtime.veyr"))
        .output()
        .unwrap();
    assert_eq!(missing_runtime.status.code(), Some(1));
    assert!(stderr_of(&missing_runtime).contains("failed to read runtime source"), "{}", stderr_of(&missing_runtime));
    assert!(!missing_runtime_exe.exists());
}

#[test]
fn veyr_written_runtime_collects_unreachable_cycles() {
    let source = r#"
struct Node { children: List<Node> }

group keep {
    let text = "kept";
    let nums: List<Int> = list();
}

fun empty() -> List<Node> {
    var xs: List<Node> = list();
    xs
}

fun make_cycle() {
    var n = Node { children: empty() };
    push(n.children, n);
    push(n.children, n);
    push(n.children, n);
    push(n.children, n);
    push(n.children, n);
}

fun main() {
    push(keep.nums, 123);
    let stack_live = "stack-live";
    var i = 0;
    while i < 200000 {
        make_cycle();
        i = i + 1;
    }
    println(keep.text);
    println(list_get(keep.nums, 0));
    println(stack_live);
    println("cycles-done");
}
"#;
    let dir = TempDir::new("veyr-cli-gc");
    let src = dir.write("gc.veyr", source);
    let exe = dir.join("gc");
    let build = selfhost_build(&src, &exe);
    assert!(build.status.success(), "stderr: {}", stderr_of(&build));
    let run = Command::new(&exe)
        .env("VEYR_GC_STATS", "1")
        .output()
        .unwrap();
    assert!(run.status.success(), "stderr: {}", stderr_of(&run));
    assert_eq!(stdout_of(&run), "kept\n123\nstack-live\ncycles-done\n");
    let err = stderr_of(&run);
    let collections: u64 = err
        .split("collections=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .expect("GC stats collections");
    let threshold: u64 = err
        .split("threshold=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .expect("GC stats threshold");
    assert!(collections > 0, "expected collections, got: {err}");
    assert!(
        threshold <= 16 * 1024 * 1024,
        "heap threshold grew unexpectedly (cycles retained?): {err}"
    );
}

#[test]
fn veyr_written_cli_help_version_and_usage_errors() {
    let version = selfhost_veyr().command().arg("version").output().unwrap();
    assert!(version.status.success());
    assert_eq!(stdout_of(&version), "veyr 0.1.0\n");

    let help = selfhost_veyr().command().arg("help").output().unwrap();
    assert!(help.status.success());
    let help_text = stdout_of(&help);
    assert!(help_text.contains("build <file.veyr>"), "{help_text}");
    assert!(help_text.contains("run <file.veyr>"), "{help_text}");
    assert!(help_text.contains("check <file.veyr>"), "{help_text}");

    let no_command = selfhost_veyr().command().output().unwrap();
    assert_eq!(no_command.status.code(), Some(2));
    assert!(stderr_of(&no_command).contains("no command given"), "{}", stderr_of(&no_command));

    let unknown = selfhost_veyr().command().arg("frobnicate").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(stderr_of(&unknown).contains("unknown command"), "{}", stderr_of(&unknown));

    let missing_input = selfhost_veyr().command().arg("build").output().unwrap();
    assert_eq!(missing_input.status.code(), Some(2));
    assert!(stderr_of(&missing_input).contains("missing input"), "{}", stderr_of(&missing_input));

    let unknown_option = selfhost_veyr()
        .command()
        .args(["build", "--bogus"])
        .output()
        .unwrap();
    assert_eq!(unknown_option.status.code(), Some(2));
    assert!(stderr_of(&unknown_option).contains("unknown option"), "{}", stderr_of(&unknown_option));

    let bad_check_option = selfhost_veyr()
        .command()
        .args(["check", "-o", "out"])
        .output()
        .unwrap();
    assert_eq!(bad_check_option.status.code(), Some(2));
    assert!(
        stderr_of(&bad_check_option).contains("not valid for this command"),
        "{}",
        stderr_of(&bad_check_option)
    );

    let missing_runtime_arg = selfhost_veyr()
        .command()
        .args(["build", "file.veyr", "--runtime"])
        .output()
        .unwrap();
    assert_eq!(missing_runtime_arg.status.code(), Some(2));
    assert!(
        stderr_of(&missing_runtime_arg).contains("requires a path argument"),
        "{}",
        stderr_of(&missing_runtime_arg)
    );
}

#[test]
fn veyr_written_cli_reaches_a_byte_identical_fixed_point() {
    let dir = TempDir::new("veyr-cli-fixed-point");
    let root = repo_root();
    let cli_source = root.join("selfhost/veyr_cli.veyr");
    let runtime = selfhost_runtime();

    let stage2 = dir.join("veyr-stage2");
    let build2 = selfhost_build(&cli_source, &stage2);
    assert!(build2.status.success(), "stage2 build failed:\n{}", stderr_of(&build2));
    let version2 = Command::new(&stage2).arg("version").output().unwrap();
    assert!(version2.status.success());
    assert_eq!(stdout_of(&version2), "veyr 0.1.0\n");

    let stage3 = dir.join("veyr-stage3");
    let build3 = Command::new(&stage2)
        .arg("build")
        .arg(&cli_source)
        .arg("--runtime")
        .arg(&runtime)
        .arg("-o")
        .arg(&stage3)
        .output()
        .unwrap();
    assert!(build3.status.success(), "stage3 build failed:\n{}", stderr_of(&build3));

    let stage2_bytes = fs::read(&stage2).expect("read stage2");
    let stage3_bytes = fs::read(&stage3).expect("read stage3");
    assert_eq!(stage2_bytes, stage3_bytes, "Stage2 and Stage3 differ");
    assert!(!stage2_bytes.is_empty());

    let version3 = Command::new(&stage3).arg("version").output().unwrap();
    assert!(version3.status.success());
    assert_eq!(stdout_of(&version3), "veyr 0.1.0\n");
}
