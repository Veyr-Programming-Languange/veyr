export const categories = [
  { id: 'Start', label: 'Get started', icon: 'fa-solid fa-rocket' },
  { id: 'Language', label: 'Language', icon: 'fa-solid fa-code' },
  { id: 'Architecture', label: 'How it works', icon: 'fa-solid fa-layer-group' },
  { id: 'Reference', label: 'Reference', icon: 'fa-solid fa-book-open' },
] as const;

export const repoUrl = 'https://github.com/Veyr-Programming-Languange/veyr';

export function docHref(id: string): string {
  return id === 'introduction' ? '/docs/' : `/docs/${id}/`;
}
