import type { Metadata } from "next";
import { COPY } from "@/lib/copy";
import { Frame, Root } from "@/lib/shell";

// Any address the site does not have (404.html). English, with the Indonesian line below it.
export const metadata: Metadata = { title: `${COPY.en.notFound.title} · CTBrowser`, robots: { index: false } };

export default function GlobalNotFound() {
  return (
    <Root lang="en">
      <Frame lang="en" page="">
        <main className="missing">
          <h1>{COPY.en.notFound.title}</h1>
          <p>{COPY.en.notFound.text}</p>
          <p>
            <a href="/">{COPY.en.notFound.home}</a>
          </p>
          <p lang="id">
            {COPY.id.notFound.title}. <a href="/id">{COPY.id.notFound.home}</a>
          </p>
        </main>
      </Frame>
    </Root>
  );
}
