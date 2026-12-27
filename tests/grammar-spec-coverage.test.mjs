// Keeps grammar/grammar.ebnf from lagging the spec
// (decisions/2026-12-26-grammar-tip-sync.md).
import assert from "node:assert/strict";
import test from "node:test";
import {existsSync, readFileSync} from "node:fs";

const root = new URL("../", import.meta.url);
const grammar = readFileSync(new URL("grammar/grammar.ebnf", root), "utf8");
const productions = new Set(
  [...grammar.replace(/\(\*[\s\S]*?\*\)/g, "").matchAll(/^([a-z_][a-z0-9_]*)\s*=/gm)].map((m) => m[1]),
);
const coverage = JSON.parse(readFileSync(new URL("grammar/spec-coverage.json", root), "utf8"));

test("every mapped spec document exists", () => {
  for (const {doc} of coverage.documents) {
    assert.ok(existsSync(new URL(doc, root)), `spec-coverage.json names a missing document: ${doc}`);
  }
});

test("every mapped production exists in grammar.ebnf", () => {
  for (const {doc, productions: names} of coverage.documents) {
    assert.ok(names.length > 0, `${doc} maps to no productions`);
    for (const name of names) {
      assert.ok(productions.has(name), `${doc} maps to undefined production '${name}'`);
    }
  }
});

test("every document cited by a note in the grammar body is mapped", () => {
  // The file header lists general sources; everything after the first
  // production is a per-production citation and must be in the map.
  const body = grammar.slice(grammar.search(/^[a-z_][a-z0-9_]*\s*=/m)).replace(/-\n\s+/g, "-");
  const cited = new Set(
    [...body.matchAll(/\b((?:language|spec|decisions|architecture)\/[A-Za-z0-9_\-/.]+?\.md)/g)].map((m) => m[1]),
  );
  const mapped = new Set(coverage.documents.map((d) => d.doc));
  for (const doc of cited) {
    assert.ok(mapped.has(doc), `grammar cites ${doc} but grammar/spec-coverage.json does not map it`);
  }
});

test("the 2026-12-22 production names are all still defined", () => {
  // Backend claims (conformance/backend-grammar-conformance.json) name these.
  const claims = JSON.parse(readFileSync(new URL("conformance/backend-grammar-conformance.json", root), "utf8"));
  for (const backend of claims.backends) {
    for (const p of backend.productions) assert.ok(productions.has(p), `${backend.repo}: ${p}`);
  }
});
