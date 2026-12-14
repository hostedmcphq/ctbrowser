// ctbrowser.com: static assets, and /api/trending for the browser's empty omnibox
// (docs/decisions/2026-12-07-trending.md). Only /api/* runs this script (run_worker_first);
// pages stay free static assets. No logs, nothing stored about who asked.
import { geoFrom, termsFrom } from "./trending.ts";

interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
}

const HOUR = 3600;

async function trending(request: Request): Promise<Response> {
  const url = new URL(request.url);
  const cf = (request as Request & { cf?: { country?: string } }).cf;
  const geo = geoFrom(url.searchParams.get("geo"), cf?.country);
  const cache = (caches as unknown as { default: Cache }).default;
  // `v=2`: away from empty answers kept before they stopped being cached.
  const key = new Request(`https://ctbrowser.com/api/trending?geo=${geo}&v=2`);
  const hit = await cache.match(key);
  if (hit) return hit;

  let terms: string[] = [];
  // What Google answered, kept in the response for diagnosis (a status, never anything about the asker).
  let upstream = "none";
  try {
    // `v=2`: a new cache key, away from answers kept before failures stopped being cached.
    const feed = await fetch(`https://trends.google.com/trending/rss?geo=${geo}&v=2`, {
      headers: { "user-agent": "ctbrowser.com trending cache" },
      // Only a good answer is kept: a refusal or an error page in one data centre must not
      // empty the list there for an hour.
      cf: { cacheTtlByStatus: { "200-299": HOUR, "300-599": 0 }, cacheEverything: true },
    } as RequestInit);
    upstream = String(feed.status);
    if (feed.ok) terms = termsFrom(await feed.text());
  } catch {
    upstream = "error";
    terms = [];
  }
  // An empty answer (no feed for the country, or Google failing) is not kept: the next asker tries again.
  const age = terms.length ? HOUR : 0;
  const colo = (request as Request & { cf?: { colo?: string } }).cf?.colo ?? "";
  const response = new Response(JSON.stringify({ geo, terms, upstream, colo }), {
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": age ? `public, max-age=${age}` : "no-store",
      "x-content-type-options": "nosniff",
      "x-ct-upstream": upstream,
    },
  });
  if (terms.length) await cache.put(key, response.clone());
  return response;
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const path = new URL(request.url).pathname;
    if (path === "/api/trending" && request.method === "GET") return trending(request);
    if (path.startsWith("/api/")) return new Response("Not found", { status: 404 });
    return env.ASSETS.fetch(request);
  },
};
