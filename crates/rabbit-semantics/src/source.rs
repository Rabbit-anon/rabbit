//! Source-facing entry point into the compiler-owned typed semantic pipeline.
//!
//! Genesis syntax is unchanged. Parsing and typed lowering happen once in
//! rabbit-semantics::compiler; the resulting graph is checked by CFG dataflow.

use crate::compiler::{compile_and_check, CompileCheckError};
use crate::Policy;

pub type SourceCheckError = CompileCheckError;

/// Compile and semantically check source using the canonical fixed-point solver.
pub fn check_source(source: &str, policy: &Policy) -> Result<(), SourceCheckError> {
    compile_and_check(source, policy).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{CompileError, SemanticType};

    #[test]
    fn accepts_supported_source_through_typed_graph_and_dataflow() {
        let source = "sprout main() { seed count: Int = 6 * (7 + 1); echo(count); }";
        assert_eq!(check_source(source, &Policy::default()), Ok(()));
        let graph = crate::compiler::compile_source(source).unwrap();
        assert_eq!(graph.value_types.get("count"), Some(&SemanticType::Int));
    }

    #[test]
    fn rejects_use_before_definition_during_typed_lowering() {
        let error = check_source("sprout main() { echo(missing); }", &Policy::default()).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::UndefinedName(_))));
    }

    #[test]
    fn rejects_duplicate_source_binding() {
        let source = "sprout main() { seed x: Int = 1; seed x: Int = 2; }";
        let error = check_source(source, &Policy::default()).unwrap_err();
        assert!(matches!(error, CompileCheckError::Semantic(ref diagnostic)
            if diagnostic.code == "DuplicateBinding"));
    }

    #[test]
    fn preserves_parser_errors_as_compile_failures() {
        let error = check_source("sprout main() { seed x: Int = 1 }", &Policy::default()).unwrap_err();
        assert!(matches!(error, CompileCheckError::Compile(CompileError::Parse(_))));
    }
}
