// The chrome uses the same Atkinson Hyperlegible Next files as Android (DESIGN.md §4); copied at
// build time into ui/fonts (git-ignored), never duplicated in the repo.
import { copyFileSync, mkdirSync } from "node:fs";

const from = new URL("../../android/app/src/main/res/font/", import.meta.url);
const to = new URL("./fonts/", import.meta.url);
mkdirSync(to, { recursive: true });
for (const name of ["atkinson_regular.ttf", "atkinson_semibold.ttf"]) copyFileSync(new URL(name, from), new URL(name, to));
