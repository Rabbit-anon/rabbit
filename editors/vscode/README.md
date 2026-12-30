# RABBIT Language Support for Visual Studio Code

Declarative Visual Studio Code language support for RABBIT source files.

## Features

- Recognizes `.rt` as the official RABBIT source extension.
- Continues to recognize `.rabbit` for compatibility.
- Syntax highlighting for the currently implemented lexer tokens and Genesis 0/Genesis 1 keywords.
- Bracket matching, automatic brace/parenthesis pairing, and indentation after opening braces.
- Line comments use `//`; block comments are not supported.
- Snippets for a minimal program, Genesis 1 program, integer binding, and output statement.

This extension intentionally does not provide language-server features. It has no compiler integration, diagnostics, autocomplete, go-to-definition, refactoring, formatter, debugger, or runtime launcher. Those require stable toolchain/editor protocols and are not implemented by this package.

The RABBIT lexer supports `//` line comments through LF, CR, or end-of-file. The TextMate grammar and editor configuration recognize the same line-comment syntax. Block comments and string literals are not currently defined.

## Run locally

1. Open this `editors/vscode` folder in Visual Studio Code.
2. Press `F5` to launch an Extension Development Host.
3. In the new window, create or open a `.rt` file.
4. Confirm the language mode in the status bar is **RABBIT** and test highlighting/snippets.

## Package for local installation

Install the Visual Studio Code Extension Manager CLI (`@vscode/vsce`) in your development environment, then run:

```sh
vsce package
```

This creates a `.vsix` package in the current directory. Install it in VS Code with:

```sh
code --install-extension rabbit-language-support-0.1.0.vsix
```

## Validation

Run the dependency-free metadata and grammar tests:

```sh
npm test
```

The tests use Node.js built-in test/assert modules. No npm runtime dependencies are required.
