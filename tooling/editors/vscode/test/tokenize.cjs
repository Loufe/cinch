// TextMate uses Oniguruma. In particular, character classes that compile
// in JS can break the entire grammar in the editor.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const tm = require('vscode-textmate');
const onig = require('vscode-oniguruma');

async function tokenize(language, source) {
  const file = path.join(__dirname, '../syntaxes', language + '.tmLanguage.json');
  const registry = new tm.Registry({
    onigLib: Promise.resolve(onig),
    loadGrammar: async () => tm.parseRawGrammar(fs.readFileSync(file, 'utf8'), file),
  });
  const grammar = await registry.loadGrammar('source.' + language);
  const seen = new Set();
  let stack = tm.INITIAL;
  for (const line of fs.readFileSync(source, 'utf8').split('\n')) {
    const result = grammar.tokenizeLine(line, stack);
    stack = result.ruleStack;
    for (const token of result.tokens) {
      seen.add(line.slice(token.startIndex, token.endIndex) + ' ' + token.scopes.at(-1));
    }
  }
  registry.dispose();
  return seen;
}

async function main() {
  const wasm = fs.readFileSync(require.resolve('vscode-oniguruma/release/onig.wasm'));
  await onig.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
  const source = path.resolve(__dirname, '../../../../seed/tests/cinch/shape_syntax/surface.cinch');
  const tokens = await tokenize('cinch', source);
  for (const token of [
    'shape storage.type.declaration.cinch',
    'effects storage.type.declaration.cinch',
    '.. keyword.operator.spread.cinch',
    'output variable.other.property.cinch',
    'forall keyword.other.cinch',
    'Engine entity.name.type.cinch',
  ]) assert(tokens.has(token), token);
  const core = await tokenize('cinch-core', path.join(__dirname, 'fixture.core'));
  assert(core.has('( punctuation.section.group.cinch-core'));
  console.log('Both grammars tokenized with TextMate and Oniguruma.');
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
