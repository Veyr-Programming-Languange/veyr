---
title: VS Code extension
description: "Add VEYR language support to Visual Studio Code with syntax highlighting, snippets, diagnostics, and build, run, and check commands."
category: Start
order: 25
---

The VEYR extension adds language support for `.veyr` files to Visual Studio
Code. It highlights VEYR syntax, provides snippets, shows `veyr check` errors
in the Problems panel, and runs the compiler from the editor.

## Install

Install the [VEYR toolchain](/docs/getting-started/installation/) first so
the `veyr` command works.

The extension source is in
[`editors/vscode`](https://github.com/Veyr-Programming-Languange/veyr/tree/main/editors/vscode).
Package and install it from a checkout:

```sh title="Terminal"
cd editors/vscode
npx @vscode/vsce package
code --install-extension veyr-0.1.0.vsix
```

## What it does

- **Syntax highlighting** for keywords, types, functions, member access,
  string interpolation, and nested block comments.
- **Snippets** for functions, structs, enums, groups, imports, loops,
  `match`, and printing.
- **Diagnostics**: runs `veyr check` when a VEYR file is opened or saved and
  shows errors in the Problems panel and inline. Errors in imported files are
  attached to those files.
- **Commands** in the Command Palette while a VEYR file is active:
  `VEYR: Check File`, `VEYR: Run File`, and `VEYR: Build File`. Each saves the
  file first. Run and build open a VEYR terminal in the file's folder.
- **File icon**: the Bodoni V mark identifies `.veyr` files in light and dark
  themes.

## Compiler location

The extension uses the first `veyr` it finds:

1. the `veyr.executablePath` setting, if set;
2. `dist/bin/veyr` in the workspace folder;
3. `~/.local/bin/veyr`;
4. `veyr` on `PATH`.

## Settings

| Setting | Default | Description |
| --- | --- | --- |
| `veyr.executablePath` | `""` | Path to the `veyr` executable. Relative paths with a slash resolve from the workspace folder; a bare name is looked up on `PATH`. |
| `veyr.checkOnSave` | `true` | Run `veyr check` and refresh diagnostics when a VEYR file is saved. |

If the extension cannot find the compiler, set `veyr.executablePath` to the
output of `command -v veyr` or to the workspace's `dist/bin/veyr`.
