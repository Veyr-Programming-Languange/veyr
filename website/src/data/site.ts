export const siteName = 'VEYR Programming Language';
export const siteDescription =
  'VEYR is a friendly, self-hosted programming language created by Rzfan03. Clear syntax, helpful errors, automatic memory management, and standalone Linux x86_64 programs.';

const defaultOrigin = 'https://veyr-programming-languange.github.io';

export const basePath = (import.meta.env.BASE_URL || '/').replace(/\/+$/, '');

export const siteOrigin = (import.meta.env.PUBLIC_SITE_URL || defaultOrigin).replace(/\/+$/, '');

export const siteUrl = `${siteOrigin}${basePath}`;

export const author = {
  name: 'Rzfan03',
  alias: 'Zennius',
  url: 'https://github.com/Rzfan03',
} as const;

export const categories = [
  { id: 'Start', label: 'Get started', icon: 'fa-solid fa-rocket' },
  { id: 'Language', label: 'Language', icon: 'fa-solid fa-code' },
  { id: 'Architecture', label: 'How it works', icon: 'fa-solid fa-layer-group' },
  { id: 'Reference', label: 'Reference', icon: 'fa-solid fa-book-open' },
] as const;

export const repoUrl = 'https://github.com/Veyr-Programming-Languange/veyr';

export function withBase(path: string): string {
  if (!path.startsWith('/') || path.startsWith('//')) return path;
  if (!basePath) return path;
  return path === '/' ? `${basePath}/` : `${basePath}${path}`;
}

export function absoluteUrl(path = '/'): string {
  return new URL(withBase(path), siteOrigin).href;
}

export function docPath(id: string): string {
  return id === 'introduction' ? '/docs/' : `/docs/${id}/`;
}

export function docHref(id: string): string {
  return withBase(docPath(id));
}
