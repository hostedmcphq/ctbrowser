"use client";
// The 3D layer behind a page: a fixed canvas, the keyhole flash, and the shade that keeps text
// readable on the scene's side. The page's director (lib/scene/home-dom.ts or page-dom.ts) wires
// the page's own controls at once and loads three.js when the browser is idle, unless the tier is
// poster (reduced motion, Save-Data, no WebGL2).
import { useEffect, useRef } from "react";
import type { Lang, PageId } from "./copy";
import { detectTier } from "./scene/tier";

export type StageKind = "home" | PageId;

export function Stage({ kind, lang }: { kind: StageKind; lang: Lang }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let dead = false;
    const tier = detectTier();
    (async () => {
      const mod = kind === "home" ? await import("./scene/home-dom") : await import("./scene/page-dom");
      if (dead || !canvas.current) return;
      stop = mod.mount(canvas.current, { lang, kind, tier });
    })();
    return () => {
      dead = true;
      stop?.();
    };
  }, [kind, lang]);
  return (
    <>
      <canvas id="scene" ref={canvas} aria-hidden="true" />
      <div id="veil" aria-hidden="true" />
      <div id="shade" aria-hidden="true" />
      <div className="stage-poster" aria-hidden="true" />
    </>
  );
}
