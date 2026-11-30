//! TypeScript to JavaScript with oxc: strip types only, no syntax lowering.

use std::path::Path;

use oxc::allocator::Allocator;
use oxc::codegen::Codegen;
use oxc::diagnostics::OxcDiagnostic;
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::SourceType;
use oxc::transformer::{TransformOptions, Transformer};

use crate::{ExecutorError, Result};

/// Transpile one TypeScript module to JavaScript.
///
/// Types are stripped and `enum`/`namespace` are compiled; everything else, including
/// `import`/`export`, is kept as written (the runtime rejects imports).
///
/// # Errors
///
/// Returns [`ExecutorError::Transpile`] with oxc's diagnostics, one per line, if the code can't
/// be parsed or transformed.
pub fn transpile(code: &str) -> Result<String> {
    let allocator = Allocator::default();
    let fail = |diagnostics: &[OxcDiagnostic]| {
        ExecutorError::Transpile(
            diagnostics
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
    };

    let parsed = Parser::new(&allocator, code, SourceType::ts()).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(fail(&parsed.diagnostics));
    }
    let mut program = parsed.program;

    let semantic = SemanticBuilder::new().with_enum_eval(true).build(&program);
    if !semantic.diagnostics.is_empty() {
        return Err(fail(&semantic.diagnostics));
    }

    let transformed = Transformer::new(
        &allocator,
        Path::new("script.ts"),
        &TransformOptions::default(),
    )
    .build_with_scoping(semantic.semantic.into_scoping(), &mut program);
    if !transformed.diagnostics.is_empty() {
        return Err(fail(&transformed.diagnostics));
    }

    Ok(Codegen::new().build(&program).code)
}
