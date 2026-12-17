'use strict';

const path = require('node:path');

/**
 * Parse `veyr check` output into plain diagnostic objects.
 *
 * Each result has:
 *   filePath  absolute path of the file to annotate
 *   line      1-based line
 *   column    1-based column
 *   length    span width in characters (at least 1)
 *   severity  "error" or "warning"
 *   message   rendered message, including any notes
 */
function parseCheckOutput(outputText, entryFilePath) {
  const results = [];
  if (!outputText) {
    return results;
  }

  const lines = outputText.replace(/\r\n?/g, '\n').split('\n');
  const entryDir = path.dirname(entryFilePath);
  const entryAbsolute = path.normalize(entryFilePath);

  for (let i = 0; i < lines.length; i++) {
    const head = /^(error|warning):\s*(.*)$/.exec(lines[i]);
    if (!head) {
      continue;
    }

    const severity = head[1];
    let message = head[2];
    const location = i + 1 < lines.length ? parseLocation(lines[i + 1]) : null;

    if (!location) {
      results.push({
        filePath: entryAbsolute,
        line: 1,
        column: 1,
        length: 1,
        severity,
        message,
      });
      continue;
    }

    // Consume the location line, then the rendered source line, caret, and notes.
    i++;
    let length = 1;
    const notes = [];
    i++;
    while (i < lines.length) {
      const current = lines[i];
      if (/^(error|warning):\s*/.test(current)) {
        i--;
        break;
      }
      const note = /^\s*=\s*note:\s*(.*)$/.exec(current);
      if (note) {
        notes.push(note[1]);
      }
      const caret = /^\s*\|\s*(\^+)\s*$/.exec(current);
      if (caret) {
        length = Math.max(1, caret[1].length);
      }
      i++;
    }

    if (notes.length > 0) {
      message += `\n${notes.map((note) => `Note: ${note}`).join('\n')}`;
    }

    const filePath = path.normalize(
      path.isAbsolute(location.file) ? location.file : path.join(entryDir, location.file),
    );

    results.push({
      filePath,
      line: location.line,
      column: location.column,
      length,
      severity,
      message,
    });
  }

  return results;
}

function parseLocation(line) {
  const match = /^\s*-->\s+(.+):(\d+):(\d+)\s*$/.exec(line);
  if (!match) {
    return null;
  }
  return {
    file: match[1],
    line: Math.max(1, Number.parseInt(match[2], 10)),
    column: Math.max(1, Number.parseInt(match[3], 10)),
  };
}

module.exports = { parseCheckOutput };
