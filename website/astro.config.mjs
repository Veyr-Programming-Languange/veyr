import { defineConfig } from 'astro/config';
import sitemap from '@astrojs/sitemap';
import expressiveCode from 'astro-expressive-code';
import { ExpressiveCodeTheme } from '@expressive-code/core';
import { readFileSync } from 'node:fs';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const readJson = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf-8'));
const veyrGrammar = readJson('./src/grammars/veyr.tmLanguage.json');
const veyrTheme = new ExpressiveCodeTheme(readJson('./src/themes/veyr-dark.json'));

const site = (process.env.PUBLIC_SITE_URL || 'https://veyr-programming-languange.github.io').replace(/\/+$/, '');
const base = process.env.PUBLIC_BASE_PATH || '/veyr';
const basePrefix = base.replace(/\/+$/, '');

// Prefix root-relative links written inside Markdown content with the site base.
function prefixRootLinks() {
  return {
    name: 'veyr-prefix-root-links',
    hooks: {
      'astro:build:done': async ({ dir, logger }) => {
        if (!basePrefix) return;
        const root = fileURLToPath(dir);
        let changed = 0;
        const pattern = /(\s(?:href|src)=["'])(\/(?!\/)[^"']*)(["'])/g;

        async function walk(directory) {
          const entries = await readdir(directory, { withFileTypes: true });
          for (const entry of entries) {
            const target = join(directory, entry.name);
            if (entry.isDirectory()) {
              await walk(target);
              continue;
            }
            if (!entry.name.endsWith('.html')) continue;
            const html = await readFile(target, 'utf-8');
            const next = html.replace(pattern, (match, before, url, after) => {
              if (url === basePrefix || url.startsWith(`${basePrefix}/`)) return match;
              changed += 1;
              return `${before}${basePrefix}${url}${after}`;
            });
            if (next !== html) await writeFile(target, next);
          }
        }

        await walk(root);
        logger.info(`Prefixed ${changed} root-relative link(s) with ${basePrefix}`);
      },
    },
  };
}

export default defineConfig({
  site,
  base,
  output: 'static',
  integrations: [
    prefixRootLinks(),
    sitemap({
      filter: (page) => !page.endsWith('/404/') && !page.endsWith('/404'),
    }),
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
