# VEYR for Visual Studio Code

Language support for the [VEYR programming language](https://github.com/Veyr-Programming-Languange/veyr).

## Features

- Syntax highlighting for `.veyr` files: keywords, types, functions, member access, string interpolation, and nested block comments.
- Snippets for functions, structs, enums, groups, imports, loops, `match`, and printing.
- Compiler diagnostics from `veyr check` in the Problems panel on open and save, including errors in imported files.
- Commands to check, run, and build the current `.veyr` file in a VEYR terminal.
- A Bodoni V file icon for `.veyr` files in light and dark themes.

## Requirements

Install the VEYR toolchain (`veyr` 0.1.0 or newer, Linux x86_64) so the `veyr`
command is available. The extension looks for the compiler in this order:

1. `veyr.executablePath`, if set.
2. `dist/bin/veyr` in the workspace folder.
3. `~/.local/bin/veyr`.
4. `veyr` on `PATH`.

## Commands

| Command | What it does |
| --- | --- |
| `VEYR: Check File` | Saves the file if needed and runs `veyr check`, filling the Problems panel. |
| `VEYR: Run File` | Saves the file and runs `veyr run <file>` in a terminal. |
| `VEYR: Build File` | Saves the file and runs `veyr build <file>` in a terminal rooted at the file's folder. Without `-o`, the executable is written beside the source and named after it. |

## Settings

| Setting | Default | Description |
| --- | --- | --- |
| `veyr.executablePath` | `""` | Path to the `veyr` executable. Relative paths with a slash resolve from the workspace folder; a bare name is looked up on `PATH`. |
| `veyr.checkOnSave` | `true` | Run `veyr check` and refresh diagnostics when a VEYR file is saved. |

## Installation from source

```sh
cd editors/vscode
npx @vscode/vsce package
code --install-extension veyr-0.1.0.vsix
```

Run the extension's unit tests with `npm test`.

## License

MIT
