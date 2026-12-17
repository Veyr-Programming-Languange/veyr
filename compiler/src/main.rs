//! `veyrc` command-line driver.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use veyrc::{check_file, emit_object_file, FileError, runtime_source};

const USAGE: &str = "\
veyrc — VEYR programming language compiler

USAGE:
    veyrc <command> [options]

COMMANDS:
    build <file.veyr> [-o <output>] [--release]   Compile to a native executable
    run <file.veyr> [--release] [-- args...]      Compile and run
    check <file.veyr>                             Type-check without codegen
    version                                       Print compiler version
    help                                          Show this help

OPTIONS:
    -o, --output <path>   Output executable path for `build` (default: source file stem)
    -O, --release         Enable optimizing code generation
    -h, --help            Show help
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("error: no command given\n\n{USAGE}");
        return ExitCode::from(2);
    };
    match command {
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        "version" | "-V" | "--version" => {
            println!("veyrc {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "check" => cmd_check(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "run" => cmd_run(&args[1..]),
        other => {
            eprintln!("error: unknown command `{other}`\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

struct ParsedArgs {
    input: String,
    output: Option<String>,
    optimize: bool,
    help: bool,
    program_args: Vec<String>,
}

fn parse_args(
    args: &[String],
    allow_output: bool,
    allow_program_args: bool,
) -> Result<ParsedArgs, String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut optimize = false;
    let mut help = false;
    let mut program_args = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" && allow_program_args {
            program_args.extend(args[i + 1..].iter().cloned());
            break;
        }
        match arg.as_str() {
            "-h" | "--help" => help = true,
            "-O" | "--release" => optimize = true,
            "-o" | "--output" => {
                if !allow_output {
                    return Err(format!("option `{arg}` is not valid for this command"));
                }
                i += 1;
                let Some(value) = args.get(i) else {
                    return Err(format!("option `{arg}` requires a path argument"));
                };
                if output.is_some() {
                    return Err("output path was specified more than once".to_string());
                }
                output = Some(value.clone());
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option `{other}`"));
            }
            positional => {
                if input.is_some() {
                    return Err(format!("unexpected extra input file `{positional}`"));
                }
                input = Some(positional.to_string());
            }
        }
        i += 1;
    }
    let input = match input {
        Some(input) => input,
        None if help => String::new(),
        None => return Err("missing input `.veyr` file".to_string()),
    };
    Ok(ParsedArgs {
        input,
        output,
        optimize,
        help,
        program_args,
    })
}

fn cmd_check(args: &[String]) -> ExitCode {
    let parsed = match parse_args(args, false, false) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };
    if parsed.help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let path = PathBuf::from(&parsed.input);
    match check_file(&path) {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprint!("{}", err.render());
            ExitCode::from(1)
        }
    }
}

fn cmd_build(args: &[String]) -> ExitCode {
    let parsed = match parse_args(args, true, false) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };
    if parsed.help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let path = PathBuf::from(&parsed.input);
    let output = match parsed.output {
        Some(out) => PathBuf::from(out),
        None => {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("out");
            PathBuf::from(stem)
        }
    };
    match compile_to_executable(&path, parsed.optimize, &output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CompileError::Language(err)) => {
            eprint!("{}", err.render());
            ExitCode::from(1)
        }
        Err(CompileError::Message(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
    }
}

fn cmd_run(args: &[String]) -> ExitCode {
    let parsed = match parse_args(args, false, true) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };
    if parsed.help {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let path = PathBuf::from(&parsed.input);
    let workdir = match TempDir::new("veyr-run") {
        Ok(d) => d,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(1);
        }
    };
    let exe = workdir.path().join("program");
    if let Err(err) = compile_to_executable(&path, parsed.optimize, &exe) {
        return match err {
            CompileError::Language(err) => {
                eprint!("{}", err.render());
                ExitCode::from(1)
            }
            CompileError::Message(msg) => {
                eprintln!("error: {msg}");
                ExitCode::from(1)
            }
        };
    }
    match Command::new(&exe).args(&parsed.program_args).status() {
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            ExitCode::from((code & 0xff) as u8)
        }
        Err(e) => {
            eprintln!("error: failed to execute compiled program: {e}");
            ExitCode::from(1)
        }
    }
}

enum CompileError {
    Language(FileError),
    Message(String),
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "{prefix}-{}-{stamp}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&path)
            .map_err(|e| format!("failed to create temporary directory `{}`: {e}", path.display()))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_tool(mut command: Command, what: &str) -> Result<(), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let output = command
        .output()
        .map_err(|e| format!("failed to run `{program}` while {what}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut detail = String::new();
    if !stderr.trim().is_empty() {
        detail.push_str(stderr.trim());
    }
    if !stdout.trim().is_empty() {
        if !detail.is_empty() {
            detail.push('\n');
        }
        detail.push_str(stdout.trim());
    }
    if detail.is_empty() {
        detail = format!("process exited with {}", output.status);
    }
    Err(format!("{what} failed:\n{detail}"))
}

fn compiler_driver() -> OsString {
    env::var_os("VEYR_CC").unwrap_or_else(|| OsString::from("cc"))
}

fn compile_to_executable(
    input: &Path,
    optimize: bool,
    output: &Path,
) -> Result<(), CompileError> {
    let object = emit_object_file(input, optimize).map_err(CompileError::Language)?;

    let dir = TempDir::new("veyr-build").map_err(CompileError::Message)?;
    let object_path = dir.path().join("module.o");
    let runtime_c = dir.path().join("runtime.c");
    let runtime_o = dir.path().join("runtime.o");
    fs::write(&object_path, &object)
        .map_err(|e| CompileError::Message(format!("failed to write object file: {e}")))?;
    fs::write(&runtime_c, runtime_source())
        .map_err(|e| CompileError::Message(format!("failed to write runtime source: {e}")))?;

    let cc = compiler_driver();
    let mut compile_runtime = Command::new(&cc);
    compile_runtime
        .arg("-O2")
        .arg("-c")
        .arg(&runtime_c)
        .arg("-o")
        .arg(&runtime_o);
    run_tool(compile_runtime, "compiling the VEYR runtime").map_err(CompileError::Message)?;

    let Some(file_name) = output.file_name() else {
        return Err(CompileError::Message(format!(
            "invalid output path `{}`: expected a file path",
            output.display()
        )));
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_output = output.with_file_name(format!(
        ".{}.tmp-{}-{stamp}-{counter}",
        file_name.to_string_lossy(),
        std::process::id()
    ));

    let mut link = Command::new(&cc);
    link.arg(&object_path).arg(&runtime_o).arg("-o").arg(&temp_output);
    if let Err(msg) = run_tool(link, "linking the executable") {
        let _ = fs::remove_file(&temp_output);
        return Err(CompileError::Message(msg));
    }
    if let Err(e) = fs::rename(&temp_output, output) {
        let _ = fs::remove_file(&temp_output);
        return Err(CompileError::Message(format!(
            "failed to write output executable `{}`: {e}",
            output.display()
        )));
    }
    Ok(())
}
