import type { APIRoute } from 'astro';
import { absoluteUrl } from '../data/site';

export const GET: APIRoute = () => {
  const sitemap = absoluteUrl('/sitemap-index.xml');

  return new Response(`User-agent: *\nAllow: /\n\nSitemap: ${sitemap}\n`, {
    headers: { 'Content-Type': 'text/plain; charset=utf-8' },
  });
};
