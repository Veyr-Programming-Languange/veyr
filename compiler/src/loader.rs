//! Manifestless multi-file source loading.
//!
//! A VEYR project is an entry file plus the files it imports with
//! `import "relative/path.veyr";`. There is no manifest, workspace file, or
//! lockfile. Imports are resolved relative to the importing file, each file is
//! loaded once, dependencies are placed before their importers, and import
//! cycles are rejected.
//!
//! All files are parsed as one combined program, so a name declared in one
//! file is visible everywhere. Spans are offsets into the combined buffer;
//! rendering maps each diagnostic back to the file it came from.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::diag::{render, Diagnostic, Span};
use crate::hir::TypedProgram;
use crate::lexer::{self, TokenKind};
use crate::{parser, sema};

/// One loaded source file and where it starts in the combined program buffer.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub source: String,
    pub base: usize,
}

/// Diagnostics produced while loading, parsing, or checking a project.
#[derive(Debug, Clone)]
pub struct FileDiagnostics {
    pub files: Vec<SourceFile>,
    pub diagnostics: Vec<Diagnostic>,
}

impl FileDiagnostics {
    /// Render every diagnostic against the file its span points into.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (idx, diag) in self.diagnostics.iter().enumerate() {
            let Some(file) = file_for_span(&self.files, diag.span.start) else {
                continue;
            };
            if idx > 0 {
                out.push('\n');
            }
            let local = Diagnostic {
                message: diag.message.clone(),
                span: local_span(diag.span, file),
                notes: diag.notes.clone(),
            };
            out.push_str(&render(
                &file.path.display().to_string(),
                &file.source,
                &[local],
            ));
        }
        out
    }
}

/// Failure to build a project: either an I/O problem or language diagnostics.
#[derive(Debug)]
pub enum FileError {
    Io(String),
    Diagnostics(FileDiagnostics),
}

impl FileError {
    pub fn render(&self) -> String {
        match self {
            FileError::Io(message) => format!("error: {message}\n"),
            FileError::Diagnostics(diags) => diags.render(),
        }
    }
}

fn file_for_span(files: &[SourceFile], start: usize) -> Option<&SourceFile> {
    files
        .iter()
        .rev()
        .find(|file| file.base <= start)
        .or_else(|| files.first())
}

fn local_span(span: Span, file: &SourceFile) -> Span {
    let max = file.source.len();
    Span::new(
        span.start.saturating_sub(file.base).min(max),
        span.end.saturating_sub(file.base).min(max),
    )
}

/// Type-check an entry file and everything it imports.
pub fn check_file(entry: &Path) -> Result<TypedProgram, FileError> {
    let loaded = load(entry)?;
    let (tokens, lex_errors) = lexer::lex(&loaded.combined);
    if !lex_errors.is_empty() {
        return Err(FileError::Diagnostics(FileDiagnostics {
            files: loaded.files,
            diagnostics: lex_errors,
        }));
    }
    let (program, parse_errors) = parser::parse(tokens, loaded.combined.len());
    if !parse_errors.is_empty() {
        return Err(FileError::Diagnostics(FileDiagnostics {
            files: loaded.files,
            diagnostics: parse_errors,
        }));
    }
    sema::check(&program).map_err(|diagnostics| {
        FileError::Diagnostics(FileDiagnostics {
            files: loaded.files,
            diagnostics,
        })
    })
}

/// Compile an entry file and everything it imports to a relocatable object.
pub fn emit_object_file(entry: &Path, optimize: bool) -> Result<Vec<u8>, FileError> {
    let typed = check_file(entry)?;
    crate::codegen::compile(&typed, optimize).map_err(|message| {
        FileError::Diagnostics(FileDiagnostics {
            files: Vec::new(),
            diagnostics: vec![Diagnostic::error(message, Span::new(0, 0))],
        })
    })
}

struct Loaded {
    files: Vec<SourceFile>,
    combined: String,
    diagnostics: Vec<Diagnostic>,
}

struct Loader {
    files: Vec<SourceFile>,
    combined: String,
    seen: HashMap<PathBuf, ()>,
    stack: Vec<PathBuf>,
    pending: Vec<(PathBuf, Diagnostic)>,
}

impl Loader {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            combined: String::new(),
            seen: HashMap::new(),
            stack: Vec::new(),
            pending: Vec::new(),
        }
    }

    fn load(&mut self, path: &Path, imported_from: Option<&Path>) -> Result<(), FileError> {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.seen.contains_key(&canonical) {
            return Ok(());
        }

        let source = fs::read_to_string(&canonical).map_err(|e| match imported_from {
            Some(from) => FileError::Io(format!(
                "failed to read `{}` imported from `{}`: {e}",
                canonical.display(),
                from.display()
            )),
            None => FileError::Io(format!("failed to read `{}`: {e}", canonical.display())),
        })?;

        self.stack.push(canonical.clone());
        let (tokens, _) = lexer::lex(&source);
        let dir = canonical.parent().unwrap_or(Path::new(".")).to_path_buf();
        for (import_path, span) in import_paths(&tokens) {
            if import_path.is_empty() {
                // The parser reports the empty import path with a diagnostic.
                continue;
            }
            let resolved = dir.join(&import_path);
            let target = fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
            if self.stack.contains(&target) {
                let mut chain: Vec<String> =
                    self.stack.iter().map(|p| p.display().to_string()).collect();
                chain.push(target.display().to_string());
                self.pending.push((
                    canonical.clone(),
                    Diagnostic::error(format!("import cycle: {}", chain.join(" -> ")), span)
                        .with_note("each file is loaded once; break the cycle to build"),
                ));
                continue;
            }
            self.load(&resolved, Some(&canonical))?;
        }
        self.stack.pop();

        let base = self.combined.len();
        self.combined.push_str(&source);
        self.combined.push('\n');
        self.files.push(SourceFile {
            path: canonical.clone(),
            source,
            base,
        });
        self.seen.insert(canonical, ());
        Ok(())
    }

    fn finish(mut self) -> Loaded {
        let bases: HashMap<PathBuf, usize> = self
            .files
            .iter()
            .map(|file| (file.path.clone(), file.base))
            .collect();
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for (owner, mut diag) in self.pending.drain(..) {
            if let Some(base) = bases.get(&owner) {
                diag.span = Span::new(diag.span.start + base, diag.span.end + base);
            }
            diagnostics.push(diag);
        }
        Loaded {
            files: self.files,
            combined: self.combined,
            diagnostics,
        }
    }
}

fn import_paths(tokens: &[lexer::Token]) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].kind == TokenKind::Import {
            if let (Some(path_token), Some(semi)) = (tokens.get(i + 1), tokens.get(i + 2)) {
                if let TokenKind::String(path) = &path_token.kind {
                    if semi.kind == TokenKind::Semicolon {
                        out.push((path.clone(), tokens[i].span));
                        i += 3;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

fn load(entry: &Path) -> Result<Loaded, FileError> {
    let mut loader = Loader::new();
    loader.load(entry, None)?;
    let loaded = loader.finish();
    if !loaded.diagnostics.is_empty() {
        return Err(FileError::Diagnostics(FileDiagnostics {
            files: loaded.files,
            diagnostics: loaded.diagnostics,
        }));
    }
    Ok(loaded)
}
