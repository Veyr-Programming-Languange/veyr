'use strict';

const cp = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vscode = require('vscode');
const { parseCheckOutput } = require('./lib/check-output');

const LANGUAGE_ID = 'veyr';
const DIAGNOSTIC_SOURCE = 'veyr';
const CHECK_TIMEOUT_MS = 15000;
const OUTPUT_LIMIT = 4 * 1024 * 1024;

/** @type {vscode.DiagnosticCollection} */
let diagnostics;
/** @type {vscode.OutputChannel} */
let output;
/** @type {Set<string>} */
let warnedExecutableErrors = new Set();

// Entry file path -> Map<diagnostic file URI string, vscode.Diagnostic[]>
const checkResults = new Map();
// Entry file path -> latest check request number, so older results are discarded
const checkSequences = new Map();

function activate(context) {
  diagnostics = vscode.languages.createDiagnosticCollection('veyr');
  output = vscode.window.createOutputChannel('VEYR');

  context.subscriptions.push(
    diagnostics,
    output,
    vscode.workspace.onDidOpenTextDocument((document) => {
      if (shouldCheck(document)) {
        void checkDocument(document, { notify: false });
      }
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (shouldCheck(document) && checkOnSave(document.uri)) {
        void checkDocument(document, { notify: false });
      }
    }),
    vscode.workspace.onDidCloseTextDocument((document) => {
      if (document.languageId !== LANGUAGE_ID || document.uri.scheme !== 'file') {
        return;
      }
      const closedKey = normalizeFsPath(document.uri.fsPath);
      checkSequences.delete(closedKey);
      if (checkResults.delete(closedKey)) {
        publishDiagnostics();
      }
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration('veyr.executablePath')) {
        return;
      }
      warnedExecutableErrors = new Set();
      for (const document of vscode.workspace.textDocuments) {
        if (shouldCheck(document)) {
          void checkDocument(document, { notify: false });
        }
      }
    }),
    vscode.commands.registerCommand('veyr.check', commandCheck),
    vscode.commands.registerCommand('veyr.run', commandRun),
    vscode.commands.registerCommand('veyr.build', commandBuild),
  );

  for (const document of vscode.workspace.textDocuments) {
    if (shouldCheck(document)) {
      void checkDocument(document, { notify: false });
    }
  }
}

function deactivate() {}

function shouldCheck(document) {
  return (
    document.languageId === LANGUAGE_ID &&
    document.uri.scheme === 'file' &&
    !document.isDirty
  );
}

function checkOnSave(resource) {
  return vscode.workspace.getConfiguration('veyr', resource).get('checkOnSave', true);
}

function normalizeFsPath(filePath) {
  return path.normalize(filePath);
}

function checkDocument(document, { notify }) {
  const filePath = document.uri.fsPath;
  const entryKey = normalizeFsPath(filePath);
  const executable = resolveExecutable(document.uri);
  const sequence = (checkSequences.get(entryKey) || 0) + 1;
  checkSequences.set(entryKey, sequence);

  return new Promise((resolve) => {
    cp.execFile(
      executable,
      ['check', filePath],
      {
        cwd: path.dirname(filePath),
        timeout: CHECK_TIMEOUT_MS,
        maxBuffer: OUTPUT_LIMIT,
        windowsHide: true,
      },
      (error, stdout, stderr) => {
        if (checkSequences.get(entryKey) !== sequence) {
          resolve(false);
          return;
        }

        const combined = `${stderr || ''}${stdout || ''}`;

        if (error && (error.code === 'ENOENT' || error.code === 'EACCES')) {
          checkResults.delete(entryKey);
          publishDiagnostics();
          reportExecutableProblem(
            `VEYR: cannot run \`${executable}\`. Install the VEYR toolchain or set \`veyr.executablePath\`.`,
            notify,
          );
          resolve(false);
          return;
        }

        if (error && error.killed) {
          reportExecutableProblem(
            `VEYR: \`veyr check\` timed out after ${CHECK_TIMEOUT_MS / 1000} seconds.`,
            notify,
          );
          resolve(false);
          return;
        }

        const parsed = parseCheckOutput(combined, filePath);
        if (error && parsed.length === 0) {
          parsed.push({
            filePath,
            line: 1,
            column: 1,
            length: 1,
            severity: 'error',
            message: combined.trim() || error.message || 'VEYR check failed',
          });
        }

        if (combined.trim()) {
          output.appendLine(combined.trimEnd());
        }

        const byUri = new Map();
        for (const item of parsed) {
          const uri = vscode.Uri.file(item.filePath).toString();
          const range = new vscode.Range(
            item.line - 1,
            item.column - 1,
            item.line - 1,
            item.column - 1 + item.length,
          );
          const diagnostic = new vscode.Diagnostic(
            range,
            item.message,
            item.severity === 'warning'
              ? vscode.DiagnosticSeverity.Warning
              : vscode.DiagnosticSeverity.Error,
          );
          diagnostic.source = DIAGNOSTIC_SOURCE;
          const list = byUri.get(uri) || [];
          list.push(diagnostic);
          byUri.set(uri, list);
        }

        checkResults.set(entryKey, byUri);
        publishDiagnostics();

        if (notify) {
          const count = parsed.length;
          if (count === 0) {
            vscode.window.setStatusBarMessage('VEYR: no errors', 2500);
          } else {
            vscode.window.setStatusBarMessage(
              `VEYR: ${count} ${count === 1 ? 'problem' : 'problems'}`,
              3000,
            );
          }
        }

        resolve(!error);
      },
    );
  });
}

function publishDiagnostics() {
  const merged = new Map();
  const seen = new Set();

  for (const byUri of checkResults.values()) {
    for (const [uri, list] of byUri) {
      const target = merged.get(uri) || [];
      for (const diagnostic of list) {
        const range = diagnostic.range;
        const key = [
          uri,
          range.start.line,
          range.start.character,
          range.end.line,
          range.end.character,
          diagnostic.message,
        ].join('|');
        if (!seen.has(key)) {
          seen.add(key);
          target.push(diagnostic);
        }
      }
      if (target.length > 0) {
        merged.set(uri, target);
      }
    }
  }

  diagnostics.clear();
  for (const [uri, list] of merged) {
    diagnostics.set(vscode.Uri.parse(uri), list);
  }
}

function reportExecutableProblem(message, force) {
  output.appendLine(message);
  if (force || !warnedExecutableErrors.has(message)) {
    warnedExecutableErrors.add(message);
    vscode.window.showErrorMessage(message);
  }
}

function resolveExecutable(resource) {
  const configured = (
    vscode.workspace.getConfiguration('veyr', resource).get('executablePath') || ''
  ).trim();

  if (configured) {
    const expanded = expandHome(configured);
    if (path.isAbsolute(expanded) || !/[\\/]/.test(expanded)) {
      return expanded;
    }
    const folder = vscode.workspace.getWorkspaceFolder(resource);
    return folder && folder.uri.scheme === 'file'
      ? path.join(folder.uri.fsPath, expanded)
      : expanded;
  }

  const candidates = [];
  const folder = vscode.workspace.getWorkspaceFolder(resource);
  if (folder && folder.uri.scheme === 'file') {
    candidates.push(path.join(folder.uri.fsPath, 'dist', 'bin', 'veyr'));
  }
  const home = os.homedir();
  if (home) {
    candidates.push(path.join(home, '.local', 'bin', 'veyr'));
  }
  for (const candidate of candidates) {
    if (isExecutableFile(candidate)) {
      return candidate;
    }
  }
  return process.platform === 'win32' ? 'veyr.exe' : 'veyr';
}

function expandHome(value) {
  if (value === '~') {
    return os.homedir();
  }
  if (value.startsWith('~/') || value.startsWith('~\\')) {
    return path.join(os.homedir(), value.slice(2));
  }
  return value;
}

function isExecutableFile(filePath) {
  try {
    if (!fs.statSync(filePath).isFile()) {
      return false;
    }
    fs.accessSync(filePath, fs.constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function activeVeyrDocument() {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== LANGUAGE_ID) {
    vscode.window.showWarningMessage('Open a VEYR file first.');
    return undefined;
  }
  return editor.document;
}

async function saveDocumentIfNeeded(document) {
  if (!document.isDirty && !document.isUntitled) {
    return true;
  }
  return document.save();
}

async function commandCheck() {
  const document = activeVeyrDocument();
  if (!document) {
    return;
  }
  if (!(await saveDocumentIfNeeded(document))) {
    return;
  }
  await checkDocument(document, { notify: true });
}

async function commandRun() {
  const document = activeVeyrDocument();
  if (!document || !(await saveDocumentIfNeeded(document))) {
    return;
  }
  runInTerminal('run', document);
}

async function commandBuild() {
  const document = activeVeyrDocument();
  if (!document || !(await saveDocumentIfNeeded(document))) {
    return;
  }
  runInTerminal('build', document);
}

function runInTerminal(subcommand, document) {
  if (document.uri.scheme !== 'file') {
    vscode.window.showWarningMessage('Save the VEYR file before running it.');
    return;
  }
  const filePath = document.uri.fsPath;
  const executable = resolveExecutable(document.uri);
  const terminal = vscode.window.createTerminal({
    name: 'VEYR',
    cwd: path.dirname(filePath),
  });
  terminal.show();
  terminal.sendText(
    `${shellQuote(executable)} ${subcommand} ${shellQuote(filePath)}`,
  );
}

function shellQuote(value) {
  if (process.platform === 'win32') {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return `'${value.replace(/'/g, "'\\''")}'`;
}

module.exports = { activate, deactivate };
