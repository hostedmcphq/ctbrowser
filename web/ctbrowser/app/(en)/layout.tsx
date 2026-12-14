import type { ReactNode } from "react";
import { Root } from "@/lib/shell";

export default function Layout({ children }: { children: ReactNode }) {
  return <Root lang="en">{children}</Root>;
}
