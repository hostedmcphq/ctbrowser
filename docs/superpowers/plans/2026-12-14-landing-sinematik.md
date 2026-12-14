# ctbrowser.com sinematik multi-halaman · Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ganti landing satu halaman di `web/ctbrowser` dengan situs gelap multi-halaman (beranda perjalanan 3D dan lima halaman topik, en dan id) yang memakai set piece three.js dari mockup `spikes/landing-mockup/`.

**Architecture:**
- Halaman tetap server component statis, dengan semua teks di HTML.
- Satu client component `Stage` memasang `<canvas>`. Saat browser senggang ia mengimpor modul DOM per halaman (`lib/scene/home-dom.ts` atau `page-dom.ts`), yang lalu mengimpor modul three.js (`home-scene.ts` atau `page-scene.ts`) bila tingkatnya bukan poster.
- Set piece adalah modul TS kecil di `lib/scene/pieces/`, dengan satu `world.ts` bersama.

**Tech Stack:** Next.js 16.5 (static export), React 19, TypeScript 7, three@0.187.0, lenis@1.3.30, `node --test` untuk fungsi murni, Playwright MCP untuk verifikasi.

**Spec:** `docs/superpowers/specs/2026-12-14-landing-sinematik-design.md`

## Global Constraints

- Static export saja. Tanpa render per request. CSP di `public/_headers` tidak diubah.
- `/privacy` dan `/terms` (serta `/id/…`) tetap kebijakan privasi dan ketentuan.
- Path halaman topik: `/ad-blocker`, `/security`, `/private-browsing`, `/features`, `/download`, dan yang sama di bawah `/id`.
- Token warna hanya dari spec §5. Saffron hanya untuk "CTBrowser bertindak". Alert `#F2B8B5` hanya untuk pelacak.
- Font: Atkinson (teks) dan Space Grotesk 700 (judul) lewat `lib/fonts.ts` yang ada. Font canvas dibaca dari `--font-text`.
- Teks: tanpa em dash, tanpa klaim yang tidak bersumber (fact sheet dari string app, listing Play, konfigurasi build). Semua platform berstatus "Segera".
- Tingkat: `full` (DPR ≤ 1,75, bloom 0,5 res), `lite` (DPR ≤ 1,25, bloom 0,35 res, partikel lebih sedikit), `poster` (tanpa WebGL). `?tier=` memaksa.
- Anggaran: chunk adegan ≤ 200 KB gzip, JS awal ≤ +10 KB gzip ditambah Lenis, gambar baru ≤ 120 KB per file.
- Glass hanya di bar. Target sentuh ≥ 44 px. Satu h1 per halaman.

## Review Focus

- Layar ponsel 390 px dengan tingkat `lite`: panel teks tidak menutupi subjek, tanpa overflow horizontal, dan burger bisa dibuka dan ditutup dengan Escape.
- Reduced motion atau tanpa WebGL2: halaman lengkap tanpa canvas, demo mikro di keadaan akhir, penggeser bukti tetap mengganti gambar.
- Scroll mundur di beranda: badge, baris log, dan potongan pelacak kembali sesuai posisi, tidak hanya bertambah.
- Pindah bahasa di setiap halaman topik menuju halaman yang sama di bahasa lain, dan tangkapan layar di adegan sesuai bahasa.
- Tab tersembunyi dan resize: render berhenti saat tersembunyi, dan kamera serta pergeseran subjek dihitung ulang saat ukuran berubah.

---

### Task 1: Dependensi, fungsi murni, dan world

**Files:**
- Modify: `web/ctbrowser/package.json`
- Create: `web/ctbrowser/lib/scene/where.ts`, `web/ctbrowser/lib/scene/tier.ts`, `web/ctbrowser/lib/scene/util.ts`, `web/ctbrowser/lib/scene/world.ts`
- Test: `web/ctbrowser/lib/scene/where.test.ts`

**Interfaces:**
- Produces:
  - `where(tops: number[], heights: number[], scrollY: number, vh: number, step: Record<number, number>): { p: number[]; at: { i: number; j: number; f: number }; active: number }`
  - `pickTier(env: { forced: string | null; reduce: boolean; saveData: boolean; webgl2: boolean; width: number; cores: number; memory: number }): Tier`, with `type Tier = "full" | "lite" | "poster"`
  - `detectTier(): Tier` reads the browser and sets `html[data-tier]`.
  - `createWorld(canvas: HTMLCanvasElement, opts: { tier: Tier }): World`, with `World` exposing:
    - `{ scene, camera, renderer, portrait, look(pos, tgt, sx), render(time, dim), resize(), lowerQuality(), dispose() }`
  - Helpers in `util.ts`, ported from the mockup:
    - tokens
    - `C_D`, `KEY_D`, `shapes`, `place`
    - `clamp`, `smooth`, `lerp`, `easeOut`, `rng`
    - `canvasTexture`, `glowTexture`, `softTexture`, `labelTexture`, `imageTexture`, `lightSprite`

- [ ] **Step 1: Write the failing tests**
  - `where`: at the middle of chapter 2, `at` is `{i:2, j:2, f:0}`. Near the border between 0 and 1 (inside the half step), `at.i` is 0, `at.j` is 1, and `0 < f < 1`. Scrolling back gives the same values as scrolling forward.
  - `pickTier`:
    - `forced: "lite"` gives `"lite"`.
    - `reduce` gives `"poster"`.
    - `!webgl2` gives `"poster"`.
    - `width: 390` gives `"lite"`.
    - `width: 1440, cores: 8, memory: 8` gives `"full"`.
- [ ] **Step 2:** `cd web/ctbrowser && node --test lib/scene/` fails with a missing module.
- [ ] **Step 3:** Add `three@0.187.0`, `lenis@1.3.30` and dev `@types/three@0.187.0`. Port `where` from `spikes/landing-mockup/page.js` and the tier rules from `common.js` as pure functions. Port `util.js` and `world.js` to TS:
  - `labelTexture` reads `getComputedStyle(document.documentElement).getPropertyValue("--font-text")`.
  - `world` stops on `visibilitychange`.
- [ ] **Step 4:** `node --test lib/scene/` passes, and `npx tsc --noEmit -p .` is clean.
- [ ] **Step 5:** Commit `feat(site): scene foundation, scroll mapping and tiers`.

### Task 2: Set piece

**Files:**
- Create in `web/ctbrowser/lib/scene/pieces/`: `mark.ts`, `phone.ts`, `sparks.ts`, `ads.ts`, `trackers.ts`, `tunnel.ts`, `engine.ts`, `vault.ts`, `devices.ts`, `tabs.ts`
- Create: `web/ctbrowser/public/scene/` with
  - `ads728x90.svg`, `promo-300x250-win.svg`, `adsbanner-loans.svg` (from `web/demo/img`)
  - `desktop-root.webp`, `desktop-privacy.webp` (from the mockup's `t2-*.png`, WebP q82)

**Interfaces:**
- Consumes: Task 1 `util.ts`.
- Produces: each piece has `create…(opts)` and returns `{ group: THREE.Group; update(args): number | void }`, with the same `update` arguments as in the mockup. The changes:
  - `createPhone({ shots: string })` and `createVault({ lite, shots })`, where `shots` is `/shots/en` or `/shots/id`.
  - `createTabs({ shots })` and `createDevices({ shots })` use `/scene/desktop-*.webp` for the desktop screenshots.
  - `createEngine()`: the glow core stays ≤ 0.18 opacity, with scale ≤ 2.6. In the mockup the screen went yellow (g5).

- [ ] **Step 1:** Port each mockup file to TS with no behaviour change except the asset paths and the engine fix.
- [ ] **Step 2:** `npx tsc --noEmit -p .` is clean.
- [ ] **Step 3:** Commit `feat(site): 3D set pieces from the mockup`.

### Task 3: Shell gelap: bar, menu, footer, Lenis, rute

**Files:**
- Modify:
  - `web/ctbrowser/lib/shell.tsx`: `Frame` gets the bar with the menu, plus the footer.
  - `web/ctbrowser/lib/site.css`: dark only, mockup tokens and components.
  - `web/ctbrowser/lib/copy.ts`: `nav` and `footer` for the five pages.
  - `web/ctbrowser/lib/pages.tsx`
- Create:
  - `web/ctbrowser/lib/menu.tsx` (client: burger, `solid` on scroll)
  - `web/ctbrowser/lib/smooth.tsx` (client: Lenis)
  - `web/ctbrowser/lib/stage.tsx` (client: canvas, veil, scene import)
  - `app/(en)/{ad-blocker,security,private-browsing,features,download}/page.tsx` and the same under `app/(id)/id/`

**Interfaces:**
- Produces:
  - `PAGES: readonly ["ad-blocker", "security", "private-browsing", "features", "download"]` and `type PageId`.
  - `Frame({ lang, page, children })`, unchanged signature.
  - `Stage({ kind, lang }: { kind: "home" | PageId; lang: Lang })`.
  - `topic(lang, id: PageId)` in `pages.tsx` returns `{ metadata, Page }`.

- [ ] **Step 1:** Build the shell and routes. Each topic page has a temporary "hero" containing only the title.
- [ ] **Step 2:** `npm run build` produces `out/ad-blocker.html` … `out/id/download.html`, with `out/privacy.html` still present.
- [ ] **Step 3:** In Playwright at 1440 and 390, every menu link is 200 and has `aria-current`. Burger opens, Escape closes. Language switch leads to the same page.
- [ ] **Step 4:** Commit `feat(site): dark shell with menu, footer and topic routes`.

### Task 4: Beranda perjalanan

**Files:**
- Modify: `web/ctbrowser/lib/landing.tsx` (chapters 0 to 7 from the mockup's `index.html`), `lib/copy.ts` (home in en and id)
- Create:
  - `web/ctbrowser/lib/scene/home-dom.ts`, ported from `page.js`
  - `web/ctbrowser/lib/scene/home-scene.ts`, ported from `scene-home.js`

**Interfaces:**
- Consumes: `where`, `detectTier`, `createWorld`, every piece, and `Stage` with `kind="home"`.
- Produces: `mount(canvas: HTMLCanvasElement, opts: { lang: Lang; copy: HomeLive }): () => void`, which returns cleanup. `HomeLive` is the caption text that changes (slider on/off), read from `data-*` in the HTML, so the client module holds no copy.

- [ ] **Step 1:** Write the HTML from the mockup:
  - IDs: `#count`, `#blocking`, `#log-rows`, `#wipe`, `#wipe-cap`, `#strip`, `#kb`, `.sec li`.
  - Chapter links point to the topic pages.
  - Without a tier (no JS), the end state is shown.
- [ ] **Step 2:** Port the director and the scene. Count-up uses `Intl.NumberFormat(lang === "id" ? "id-ID" : "en-US")`.
- [ ] **Step 3:** Run Playwright `?tier=full` at y = 0, 1, 3, 5, 6 and the end.
  - Badge 7 shows 7 lit rows at p≈0.55.
  - Turning the switch off gives 0 and the ads land.
  - The slider holds the screen.
  - No console errors.
  - `?tier=poster`: no canvas, and the slider changes the image.
- [ ] **Step 4:** Commit `feat(site): home journey`.

### Task 5: Lima halaman topik

**Files:**
- Create:
  - `web/ctbrowser/lib/topics.tsx` (layout: page hero, blocks, UI cards, grid-3, platforms)
  - `web/ctbrowser/lib/copy-topics.ts` (content of the five pages, en and id, from the fact sheet)
  - `web/ctbrowser/lib/scene/page-dom.ts`
  - `web/ctbrowser/lib/scene/page-scene.ts`

**Interfaces:**
- Consumes: `Stage` with `kind: PageId`, and the pieces from Task 2.
- Produces: `mount(canvas, { lang, kind }): () => void`. Set piece per page:

  | Page | Set piece |
  |---|---|
  | ad-blocker | phone, ads, loop |
  | security | mark and tunnel, camera through the keyhole following scroll |
  | private-browsing | vault |
  | features | tabs, grid following scroll |
  | download | devices |

  The scene dims (`dim` 0 to 0.75) once the hero has scrolled past.

- [ ] **Step 1:** Write the content from the fact sheet. Each claim cites a source in a code comment (file and key).
- [ ] **Step 2:** Port the scene and the micro-demos (`onView`).
- [ ] **Step 3:** Playwright, for every page at 1440 and 390, `full` and `poster`: no console errors, no overflow, the subject sits beside the text (desktop) or above it (phone).
- [ ] **Step 4:** Commit `feat(site): topic pages`.

### Task 6: Verifikasi akhir dan dokumen

**Files:**
- Modify: `docs/decisions/2026-12-07-situs-ctbrowser.md` (dial and the new site map), the site memory
- Delete: nothing (the mockup stays in `spikes/`, not committed)

- [ ] **Step 1:**
  - `npm run build`.
  - Measure the scene chunk (gzip -9) and the initial JS.
  - Check em dashes across all of `out/**/*.html`.
- [ ] **Step 2:** `npx wrangler dev`, then click every link, page by page, in both languages (R-35). Confirm CSP is sent and there are no CSP violations in the console.
- [ ] **Step 3:** Update the decision doc with the measurements, then commit `docs: ctbrowser.com v2 measurements`.
