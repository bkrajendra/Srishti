/**
 * The observer can be served at `/` or under a prefix such as `/live/`, so every request
 * resolves against the page's own folder (Vite `base: "./"`) instead of the site root.
 */
export function appUrl(path: string, base: string = import.meta.env.BASE_URL): string {
  return `${base}${path.replace(/^\/+/, "")}`;
}

/** Absolute ws(s) URL for a path below the observer, e.g. `v1/world/stream`. */
export function wsUrl(path: string, page: { href: string } = location, base?: string): string {
  const url = new URL(appUrl(path, base), page.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  return url.href;
}
