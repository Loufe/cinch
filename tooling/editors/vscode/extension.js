// Register syntax even in restricted mode. Starting a configured compiler
// requires workspace trust because the executable can live in the project.
const { workspace } = require('vscode');
const { LanguageClient } = require('vscode-languageclient/node');
const path = require('path');

const DEFAULT_COMMAND = path.join(__dirname, 'bin', 'cinch-lsp');

// Keep in step with `contributes.languages` in package.json.
const LANGUAGE_IDS = ['cinch', 'cinch-core'];

let client;

function activate(context) {
  if (workspace.isTrusted) return start();
  context.subscriptions.push(workspace.onDidGrantWorkspaceTrust(start));
}

function start() {
  const config = workspace.getConfiguration('cinch');
  const command = config.get('lsp.command') || DEFAULT_COMMAND;

  client = new LanguageClient(
    'cinch',
    'Cinch Language Server',
    { command, args: config.get('lsp.args', []) },
    {
      documentSelector: LANGUAGE_IDS.map((language) => ({
        scheme: 'file',
        language,
      })),
    },
  );
  return client.start();
}

function deactivate() {
  return client && client.stop();
}

module.exports = { activate, deactivate };
