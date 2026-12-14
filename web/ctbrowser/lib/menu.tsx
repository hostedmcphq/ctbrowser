"use client";
// The bar's moving parts: it turns solid once the page moves, and below 64rem the menu lives in a
// sheet behind a burger. Escape, a link, or the burger again closes the sheet.
import { useEffect, useRef, useState, type ReactNode } from "react";

export function BarBehaviour({ label, children }: { label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const bar = button.current?.closest(".bar");
    if (!bar) return;
    const onScroll = () => bar.classList.toggle("solid", scrollY > 40);
    onScroll();
    addEventListener("scroll", onScroll, { passive: true });
    return () => removeEventListener("scroll", onScroll);
  }, []);

  useEffect(() => {
    document.documentElement.classList.toggle("sheet-open", open);
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { setOpen(false); button.current?.focus(); }
    };
    const onWide = () => { if (innerWidth > 1024) setOpen(false); };
    addEventListener("keydown", onKey);
    addEventListener("resize", onWide);
    return () => { removeEventListener("keydown", onKey); removeEventListener("resize", onWide); };
  }, [open]);

  return (
    <>
      <button ref={button} type="button" className="burger" aria-expanded={open} aria-controls="sheet" aria-label={label} onClick={() => setOpen(!open)}>
        <span />
        <span />
      </button>
      <div className="sheet" id="sheet" hidden={!open} onClick={(e) => { if ((e.target as HTMLElement).closest("a")) setOpen(false); }}>
        {children}
      </div>
    </>
  );
}
