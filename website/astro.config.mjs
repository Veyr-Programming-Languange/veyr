import { defineConfig } from 'astro/config';
import expressiveCode from 'astro-expressive-code';
import { ExpressiveCodeTheme } from '@expressive-code/core';
import { readFileSync } from 'node:fs';

const readJson = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf-8'));
const veyrGrammar = readJson('./src/grammars/veyr.tmLanguage.json');
const veyrTheme = new ExpressiveCodeTheme(readJson('./src/themes/veyr-dark.json'));

export default defineConfig({
  output: 'static',
  integrations: [
    expressiveCode({
      themes: [veyrTheme],
      styleOverrides: {
        borderRadius: '12px',
        borderColor: 'transparent',
        codeBackground: '#120d0d',
        codeFontFamily: "'JetBrains Mono Variable', ui-monospace, SFMono-Regular, monospace",
        codeFontSize: '0.875rem',
        codeLineHeight: '1.7',
        frames: {
          editorTabBarBackground: '#1f1615',
          editorActiveTabBackground: '#120d0d',
          editorActiveTabForeground: '#f6ede3',
          editorActiveTabIndicatorTopColor: '#d7aa84',
          terminalBackground: '#120d0d',
          terminalTitlebarBackground: '#1f1615',
          terminalTitlebarForeground: '#a39488',
          shadowColor: 'transparent',
        },
      },
      shiki: {
        langs: [veyrGrammar],
      },
    }),
  ],
  devToolbar: { enabled: false },
});
