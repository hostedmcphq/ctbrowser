import { readFileSync } from "node:fs";
import path from "node:path";

const ROOT = path.join(process.cwd(), "..", "..");

/**
 * The keyhole mark: a navy C open to the right, a saffron keyhole in its counter. The same paths
 * as the app's launcher icon (apps/android/.../drawable/ic_launcher_foreground.xml), cropped to
 * the mark. The C takes the text colour, so it stays readable on the dark theme.
 */
export function Mark({ size = 28 }: { size?: number }) {
  return (
    <svg className="mark" width={size} height={size} viewBox="27 27 54 54" aria-hidden="true">
      <path fill="currentColor" d="M76.384,38.902 A27,27 0 1 0 76.384,69.098 L66.436,62.388 A15,15 0 1 1 66.436,45.612 Z" />
      <path className="keyhole" d="M54,43.8 a6.2,6.2 0 1 1 0,12.4 a6.2,6.2 0 1 1 0,-12.4 z" />
      <path className="keyhole" d="M50.8,52 L57.2,52 L59,65 L49,65 Z" />
    </svg>
  );
}

/** The wordmark from tool/make_wordmark.py (Space Grotesk Bold as a path), in the text colour. */
export function Wordmark() {
  const svg = readFileSync(path.join(ROOT, "apps/ios/CTBrowser/Assets.xcassets/Wordmark.imageset/wordmark.svg"), "utf8");
  const viewBox = /viewBox="([^"]+)"/.exec(svg)![1];
  const d = / d="([^"]+)"/.exec(svg)![1];
  return (
    <svg className="wordmark" viewBox={viewBox} role="img" aria-label="CTBrowser">
      <path fill="currentColor" d={d} />
    </svg>
  );
}
