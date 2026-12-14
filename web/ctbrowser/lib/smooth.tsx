"use client";
// Smooth scrolling for wheels and trackpads (Lenis). Touch keeps the browser's own scrolling, and
// reduced motion turns it off.
import { useEffect } from "react";
import Lenis from "lenis";
import "lenis/dist/lenis.css";

export function Smooth() {
  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const lenis = new Lenis({ autoRaf: true, anchors: { offset: -72 }, lerp: 0.09 });
    return () => lenis.destroy();
  }, []);
  return null;
}
