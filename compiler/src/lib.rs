//! VEYR compiler library.
//!
//! Pipeline: source -> lexer -> parser -> AST -> semantic analysis / HIR ->
//! native object (Cranelift) -> linked executable (system C toolchain).

pub mod ast;
pub mod codegen;
pub mod diag;
pub mod hir;
pub mod lexer;
pub mod loader;
pub mod parser;
pub mod sema;

pub use loader::{check_file, emit_object_file, FileDiagnostics, FileError, SourceFile};

use diag::{Diagnostic, Span};
use hir::TypedProgram;

/// Run the front end (lex, parse, type-check) on a source string.
pub fn check_source(source: &str) -> Result<TypedProgram, Vec<Diagnostic>> {
    let (tokens, lex_errors) = lexer::lex(source);
    if !lex_errors.is_empty() {
        return Err(lex_errors);
    }
    let (program, parse_errors) = parser::parse(tokens, source.len());
    if !parse_errors.is_empty() {
        return Err(parse_errors);
    }
    sema::check(&program)
}

/// Compile source text to a relocatable ELF object.
pub fn emit_object(source: &str, optimize: bool) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let typed = check_source(source)?;
    codegen::compile(&typed, optimize).map_err(|message| {
        vec![Diagnostic::error(message, Span::new(0, 0))]
    })
}

/// The C runtime source linked into VEYR executables.
pub fn runtime_source() -> &'static str {
    codegen::runtime_source()
}
