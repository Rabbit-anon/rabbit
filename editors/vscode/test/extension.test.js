const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");

const root = path.resolve(__dirname, "..");
const readJson = (relativePath) =>
  JSON.parse(fs.readFileSync(path.join(root, relativePath), "utf8"));

test("manifest registers .rt as official and .rabbit as compatibility", () => {
  const manifest = readJson("package.json");
  const language = manifest.contributes.languages.find((item) => item.id === "rabbit");

  assert.ok(language, "RABBIT language contribution must exist");
  assert.deepEqual(language.extensions, [".rt", ".rabbit"]);
  assert.deepEqual(language.aliases, ["RABBIT", "rabbit"]);
});

test("manifest points to existing grammar, configuration, and snippets", () => {
  const manifest = readJson("package.json");
  const language = manifest.contributes.languages.find((item) => item.id === "rabbit");
  const grammar = manifest.contributes.grammars.find((item) => item.language === "rabbit");
  const snippets = manifest.contributes.snippets.find((item) => item.language === "rabbit");

  assert.equal(grammar.scopeName, "source.rabbit");
  for (const relativePath of [language.configuration, grammar.path, snippets.path]) {
    assert.ok(fs.existsSync(path.join(root, relativePath)), `missing ${relativePath}`);
  }
});

test("grammar covers the current lexer keywords, types, booleans, and operators", () => {
  const grammar = readJson("syntaxes/rabbit.tmLanguage.json");
  const source = JSON.stringify(grammar);

  for (const token of [
    "genesis", "sprout", "seed", "echo", "if", "else", "for", "in",
    "Int", "Bool", "true", "false", "let", "mut", "while", "loop",
    "break", "continue"
  ]) {
    assert.ok(source.includes(token), `grammar is missing token ${token}`);
  }

  const commentPattern = grammar.patterns.find((pattern) => pattern.name === "comment.line.double-slash.rabbit");
  assert.ok(commentPattern, "grammar is missing line-comment highlighting");
  assert.ok(new RegExp(commentPattern.match).test("// comment"), "grammar does not recognize // comments");

  const operatorPattern = new RegExp(
    grammar.patterns.find((pattern) => pattern.name === "keyword.operator.rabbit").match
  );
  for (const operator of ["&&", "||", "..", "==", "!=", "<=", ">=", "<", ">", "=", "!", "+", "-", "*", "/"]) {
    assert.ok(operatorPattern.test(operator), `grammar does not recognize operator ${operator}`);
  }
});

test("language configuration matches implemented delimiters and line comments", () => {
  const config = readJson("language-configuration.json");

  assert.deepEqual(config.brackets, [["{", "}"], ["(", ")"]]);
  assert.equal(config.comments.lineComment, "//");
});

test("all snippets are valid editor snippet definitions", () => {
  const snippets = readJson("snippets/rabbit.json");
  assert.ok(Object.keys(snippets).length >= 4, "expected the starter RABBIT snippets");
  for (const [name, snippet] of Object.entries(snippets)) {
    assert.ok(name.length > 0, "snippet name must not be empty");
    assert.ok(typeof snippet.prefix === "string" && snippet.prefix.length > 0, `${name} needs a prefix`);
    assert.ok(Array.isArray(snippet.body), `${name} needs a body array`);
    assert.ok(snippet.body.every((line) => typeof line === "string"), `${name} body must contain strings`);
  }
});
