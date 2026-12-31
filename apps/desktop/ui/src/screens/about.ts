// About CTBrowser (docs/06 §18; Android About.kt): the version, the open source licences of every part
// the app ships (ui/licences.js, tool/make_licenses.py --desktop) and the filter lists' authors.
// Share diagnostics opens its report (diagnostics.ts); Rate waits for a store listing.
import { call } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { card, go, note, notify, page, row, show } from "./kit.js";
import { diagnosticsPage } from "./diagnostics.js";
import { registerScreen } from "./screen.js";

const HOME = "ctbrowser://about";

interface Component {
  name: string;
  version: string;
  license: string;
  url: string;
  texts: number[];
}

interface Licences {
  groups: { id: string; components: Component[] }[];
  lists: { title: string; url: string; license: string }[];
  /** Each text as its paragraphs, which the texts share. */
  texts: number[][];
  paragraphs: string[];
}

/** The licences, read once (a module of the chrome's own, which its CSP lets it import). */
let licences: Promise<Licences> | null = null;
function load(): Promise<Licences> {
  const url = "../../licences.js";
  licences ??= import(url).then((m: { default: Licences }) => m.default);
  return licences;
}

registerScreen("about", async (sub, host) => {
  if (sub === "licences") return licencesPage(host);
  if (sub === "lists") return listsPage(host);
  if (sub === "diagnostics") return diagnosticsPage(host, HOME);
  if (sub.startsWith("report/")) return diagnosticsPage(host, HOME, Number(sub.slice(7)));
  const { version } = await call<{ version: string }>("about_info");
  const body = page(t("about_ctbrowser"));
  host.append(body);
  body.append(
    card(
      row({
        title: t("version"),
        value: version,
        onClick: async () => {
          await navigator.clipboard.writeText(`CTBrowser ${version}`);
          notify(t("copied"));
        },
      }),
    ),
    h("h2", { class: "section-title" }, t("feedback")),
    card(row({ title: t("share_diagnostics"), subtitle: t("share_diagnostics_explained"), onClick: () => go(`${HOME}/diagnostics`) })),
    h("h2", { class: "section-title" }, t("open_source")),
    card(
      row({ title: t("open_source_licences"), subtitle: t("open_source_licences_explained"), onClick: () => go(`${HOME}/licences`) }),
      row({ title: t("filter_list_authors"), subtitle: t("filter_list_authors_explained"), onClick: () => go(`${HOME}/lists`) }),
    ),
  );
});

async function licencesPage(host: HTMLElement): Promise<void> {
  const data = await load();
  const titles: Record<string, string> = { rust: t("licences_rust"), web: t("licences_web"), design: t("licences_design") };
  const body = page(t("open_source_licences"), HOME);
  for (const group of data.groups) {
    body.append(
      h("h2", { class: "section-title" }, titles[group.id] ?? group.id),
      card(
        ...group.components.map((c) =>
          row({
            title: c.name,
            subtitle: c.version ? t("version_x_licence_y", c.version, c.license) : t("licence_x", c.license),
            onClick: () => void show(c.name, c.texts.flatMap((i) => data.texts[i].map((part) => data.paragraphs[part])).join("\n\n")),
          }),
        ),
      ),
    );
  }
  host.append(body);
}

async function listsPage(host: HTMLElement): Promise<void> {
  const data = await load();
  const body = page(t("filter_list_authors"), HOME);
  body.append(
    note(t("list_credits_note")),
    card(
      ...data.lists.map((l) =>
        row({ title: l.title, subtitle: t("licence_x", l.license), onClick: () => void call("tab_open", { url: l.url, incognito: false }) }),
      ),
    ),
    note(t("starter_list_credit")),
  );
  host.append(body);
}
