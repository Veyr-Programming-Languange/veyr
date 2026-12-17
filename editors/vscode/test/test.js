'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const test = require('node:test');
const { parseCheckOutput } = require('../lib/check-output');

const extensionRoot = path.resolve(__dirname, '..');

test('parses located errors, notes, and relative imported files', () => {
  const entry = '/tmp/veyr-demo/app.veyr';
  const output = [
    'error: type mismatch: expected `Int`, found `Bool`',
    '  --> /tmp/veyr-demo/app.veyr:2:18',
    '  |',
    '2 |     let x: Int = true',
    '  |                  ^^^^',
    '   = note: expected `Int`',
    '',
    'error: unknown name `missing`',
    '  --> lib.veyr:5:9',
    '  |',
    '5 |     let y = missing',
    '  |             ^^^^^^^',
    '',
  ].join('\n');

  const diagnostics = parseCheckOutput(output, entry);

  assert.equal(diagnostics.length, 2);
  assert.deepEqual(diagnostics[0], {
    filePath: '/tmp/veyr-demo/app.veyr',
    line: 2,
    column: 18,
    length: 4,
    severity: 'error',
    message: 'type mismatch: expected `Int`, found `Bool`\nNote: expected `Int`',
  });
  assert.deepEqual(diagnostics[1], {
    filePath: '/tmp/veyr-demo/lib.veyr',
    line: 5,
    column: 9,
    length: 7,
    severity: 'error',
    message: 'unknown name `missing`',
  });
});

test('falls back to the entry file for errors without a location', () => {
  const entry = '/tmp/veyr-demo/app.veyr';
  const diagnostics = parseCheckOutput(
    'error: missing `main` function; a VEYR program needs `fun main() { ... }`\n',
    entry,
  );

  assert.deepEqual(diagnostics, [
    {
      filePath: entry,
      line: 1,
      column: 1,
      length: 1,
      severity: 'error',
      message: 'missing `main` function; a VEYR program needs `fun main() { ... }`',
    },
  ]);
});

test('parses warnings and empty output', () => {
  assert.deepEqual(parseCheckOutput('', '/tmp/app.veyr'), []);
  assert.deepEqual(parseCheckOutput(null, '/tmp/app.veyr'), []);

  const diagnostics = parseCheckOutput(
    [
      'warning: unused value',
      '  --> /tmp/app.veyr:1:1',
      '  |',
      '1 | let x = 1',
      '  | ^^^',
      '',
    ].join('\n'),
    '/tmp/app.veyr',
  );
  assert.equal(diagnostics.length, 1);
  assert.equal(diagnostics[0].severity, 'warning');
  assert.equal(diagnostics[0].length, 3);
});

test('manifest contributions point at files that exist', () => {
  const manifest = JSON.parse(
    fs.readFileSync(path.join(extensionRoot, 'package.json'), 'utf8'),
  );
  const contributes = manifest.contributes;

  assert.equal(manifest.name, 'veyr');
  assert.equal(manifest.main, './extension.js');
  assert.ok(fs.existsSync(path.join(extensionRoot, manifest.main)));

  const language = contributes.languages.find((item) => item.id === 'veyr');
  assert.ok(language, 'veyr language contribution');
  assert.deepEqual(language.extensions, ['.veyr']);
  assert.ok(language.icon.light && language.icon.dark);

  const referenced = [
    language.configuration,
    language.icon.light,
    language.icon.dark,
    contributes.grammars[0].path,
    contributes.snippets[0].path,
    manifest.icon,
  ];
  for (const relative of referenced) {
    assert.ok(
      fs.existsSync(path.join(extensionRoot, relative)),
      `missing ${relative}`,
    );
  }

  const grammar = JSON.parse(
    fs.readFileSync(
      path.join(extensionRoot, contributes.grammars[0].path),
      'utf8',
    ),
  );
  assert.equal(grammar.scopeName, 'source.veyr');
  assert.ok(grammar.fileTypes.includes('veyr'));
  assert.ok(grammar.patterns.some((pattern) => pattern.include === '#comments'));
  assert.ok('block-comment' in grammar.repository);

  const snippets = JSON.parse(
    fs.readFileSync(path.join(extensionRoot, contributes.snippets[0].path), 'utf8'),
  );
  for (const name of ['fun main', 'struct', 'enum', 'group', 'match', 'for range']) {
    assert.ok(snippets[name], `snippet ${name}`);
  }

  const commandIds = contributes.commands.map((command) => command.command);
  assert.deepEqual(commandIds, ['veyr.check', 'veyr.run', 'veyr.build']);
  for (const command of commandIds) {
    assert.ok(
      manifest.activationEvents.includes(`onCommand:${command}`),
      `activation event for ${command}`,
    );
  }

  const icon = fs.readFileSync(path.join(extensionRoot, manifest.icon));
  assert.equal(icon.subarray(1, 4).toString('ascii'), 'PNG');
  assert.equal(icon.readUInt32BE(16), 128);
  assert.equal(icon.readUInt32BE(20), 128);
});
