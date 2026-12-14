import localFont from "next/font/local";
import { Space_Grotesk } from "next/font/google";

/** Text: the app's own font, whose l, I and 1 never look alike (DESIGN.md §4). Same files as the app. */
export const atkinson = localFont({
  src: [
    { path: "../fonts/atkinson_regular.ttf", weight: "400", style: "normal" },
    { path: "../fonts/atkinson_semibold.ttf", weight: "600", style: "normal" },
  ],
  variable: "--font-text",
  display: "swap",
});

/** Headlines: the brand font, the one the wordmark is drawn from (DESIGN.md §4). Self-hosted at build. */
export const grotesk = Space_Grotesk({ subsets: ["latin", "latin-ext"], weight: "700", variable: "--font-brand", display: "swap" });
