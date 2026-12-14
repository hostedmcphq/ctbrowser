import type { NextConfig } from "next";

// Static HTML only (docs/decisions/2026-12-07-situs-ctbrowser.md): every page changes on deploy,
// so nothing is rendered per request. /privacy is served from privacy.html, the address Play has.
const config: NextConfig = {
  output: "export",
  trailingSlash: false,
  images: { unoptimized: true },
  experimental: { globalNotFound: true },
  // A stray lockfile in the home folder must not become the workspace root.
  turbopack: { root: import.meta.dirname },
};

export default config;
