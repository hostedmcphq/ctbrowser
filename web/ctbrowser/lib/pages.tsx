import { COPY, type Lang, type PageId } from "./copy";
import { TOPICS } from "./copy-topics";
import { Landing } from "./landing";
import { LegalBody, legalSummary, legalText, legalTitle, type Doc } from "./legal";
import { Frame, pageMetadata } from "./shell";
import { Topic } from "./topics";

/** The landing page of [lang] and its metadata. */
export const landing = (lang: Lang) => ({
  metadata: pageMetadata(lang, "", COPY[lang].title, COPY[lang].description),
  Page: function LandingPage() {
    return (
      <Frame lang={lang} page="">
        <Landing lang={lang} />
      </Frame>
    );
  },
});

/** One of the five topic pages in [lang]. */
export const topic = (lang: Lang, id: PageId) => {
  const t = TOPICS[lang][id];
  return {
    metadata: pageMetadata(lang, `/${id}`, t.meta.title, t.meta.description),
    Page: function TopicPage() {
      return (
        <Frame lang={lang} page={`/${id}`}>
          <Topic lang={lang} id={id} />
        </Frame>
      );
    },
  };
};

/** The privacy policy or the terms in [lang], from its document. */
export const legal = (lang: Lang, doc: Doc) => {
  const text = legalText(doc, lang);
  return {
    metadata: pageMetadata(lang, `/${doc}`, `${legalTitle(text)} · CTBrowser`, legalSummary(text)),
    Page: function LegalPage() {
      return (
        <Frame lang={lang} page={`/${doc}`}>
          <main className="doc">
            <LegalBody text={text} />
          </main>
        </Frame>
      );
    },
  };
};
