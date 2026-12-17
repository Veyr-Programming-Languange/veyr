---
title: Install VEYR
description: "Install the VEYR programming language toolchain on Linux x86_64 with one command, or build the self-hosted compiler from source."
category: Start
order: 10
---

Installing VEYR gives you the `veyr` command and its runtime source file,
`runtime.veyr`. On Linux x86_64, one command sets both up for you.

## One-line install

Open a terminal and run:

```sh title="Terminal"
curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh
```

The installer:

- checks that your system is Linux x86_64;
- downloads the latest release from GitHub and checks its SHA-256 checksum;
- installs `veyr` to `~/.local/bin/veyr` and the runtime to
  `~/.local/lib/veyr/runtime.veyr`;
- adds `~/.local/bin` to your shell setup if it is not already on `PATH`;
- prints the installed version.

Open a new terminal, or run the `export PATH=...` line printed at the end,
then check that everything works:

```sh title="Terminal"
veyr version
```

When no release is published yet, the same command builds the toolchain from
source instead. That fallback needs `git`, Rust and Cargo, and a C compiler
available as `cc`.

### Choose a version or folder

Install a specific release:

```sh title="Terminal"
curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh -s -- --version v0.1.0
```

Install somewhere other than `~/.local`:

```sh title="Terminal"
curl -fsSL https://raw.githubusercontent.com/Veyr-Programming-Languange/veyr/main/scripts/install.sh | sh -s -- --prefix "$HOME/tools/veyr"
```

With a custom folder, add its `bin` directory to your `PATH` yourself:

```sh title="Terminal"
export PATH="$HOME/tools/veyr/bin:$PATH"
```

## Which systems are supported

VEYR 0.1.0 runs on Linux x86_64 only, and programs it builds are Linux x86_64
programs.

- **Windows:** there is no Windows `.exe` download yet. Use WSL with an
  x86_64 Linux distribution and run the one-line install command inside WSL.
- **macOS:** there is no macOS build yet. Use an x86_64 Linux virtual machine
  or container.

## Try it

```sh title="Terminal"
veyr version
veyr help
```

`veyr` finds `runtime.veyr` on its own from the installed layout. You can also
point to it with `--runtime <path>`:

```sh title="Terminal"
veyr build hello.veyr --runtime ~/.local/lib/veyr/runtime.veyr -o hello
```

New to the language? Follow the [Quick start](/docs/getting-started/quick-start/)
to write and run your first program. Keep reading to build from source.

## Build from source

Build from the repository checkout when you want to work on the compiler
itself. You need:

- Linux x86_64
- Rust and Cargo (tested with Rust 1.99) for the first build
- A C compiler available as `cc`, or set `VEYR_CC=/path/to/cc`
- A POSIX shell

From the repository root:

```sh title="Terminal"
sh scripts/bootstrap-selfhost.sh
./dist/bin/veyr version
```

The script builds the first VEYR compiler, uses it to build the final tool, and
places everything in `dist/`. You can choose a different output folder as the
first argument:

```sh title="Terminal"
sh scripts/bootstrap-selfhost.sh /opt/veyr
```

The result is a self-contained folder:

```text
dist/
├── bin/
│   └── veyr                 # The VEYR command-line tool
├── lib/
│   └── veyr/
│       └── runtime.veyr     # Runtime source, found automatically
└── LICENSE                  # MIT
```

Try the build from the repository root:

```sh title="Terminal"
./dist/bin/veyr run examples/hello.veyr
./dist/bin/veyr build examples/shapes.veyr -o shapes
./shapes
```

The repository build is not installed globally. You can run it as
`./dist/bin/veyr`, or install the same files under `~/.local` yourself to use
`veyr` everywhere:

```sh title="Terminal"
mkdir -p ~/.local/bin ~/.local/lib/veyr
cp dist/bin/veyr ~/.local/bin/veyr
cp dist/lib/veyr/runtime.veyr ~/.local/lib/veyr/runtime.veyr
```

## Check the repository

The test suite checks both the temporary first-stage compiler and the
VEYR-written toolchain. It covers matching behavior, error messages, safe
builds, memory cleanup, and the point where the compiler can rebuild itself
into the same file:

```sh title="Terminal"
cargo test
```

For the full list of tests, see
[How VEYR builds itself](/docs/architecture/self-hosting/#verification).
