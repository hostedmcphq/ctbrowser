// Downloads (docs/09 §6, docs/decisions/2026-12-06-halaman-unduhan.md; Android Downloads.kt): files by
// day, a search, kind chips, and per file Open, Show in its folder, Delete file and Remove from list.
// Open and Show only for a finished file; a running one cannot be cancelled (the engine offers no
// way to stop a download).
import { call, core } from "../ipc.js";
import { h, icon } from "../dom.js";
import { lang, t } from "../i18n.js";
import { hostOf } from "../types.js";
import { action, card, headerSearch, notify, onLeave, onOtherProfile, plainPage, redraw, row, rowMenu, typedSearch } from "./kit.js";
import { registerScreen } from "./screen.js";

type Kind = "images" | "videos" | "audio" | "documents" | "apk" | "archives" | "pages" | "other";

interface Download {
  id: number;
  url: string;
  file_name: string;
  mime_type: string | null;
  total_bytes: number | null;
  status: "Pending" | "Running" | "Paused" | "Done" | "Failed" | "Cancelled";
  local_uri: string | null;
  created_at: number;
}

const GENERIC = new Set(["", "application/octet-stream", "binary/octet-stream", "application/force-download", "application/unknown"]);
const DOCUMENT_MIMES = new Set(["application/pdf", "application/msword", "application/rtf", "application/epub+zip", "text/csv", "text/plain"]);
const ARCHIVE_MIMES = new Set([
  "application/zip",
  "application/x-zip-compressed",
  "application/x-rar-compressed",
  "application/vnd.rar",
  "application/x-7z-compressed",
  "application/x-tar",
  "application/gzip",
  "application/x-gzip",
  "application/x-bzip2",
  "application/x-xz",
]);
const PAGE_MIMES = new Set(["multipart/related", "message/rfc822", "application/x-mimearchive"]);
const BY_EXTENSION: Record<string, Kind> = {};
for (const [kind, exts] of [
  ["images", "jpg jpeg png gif webp heic heif bmp svg avif"],
  ["videos", "mp4 m4v mkv webm mov avi 3gp ts"],
  ["audio", "mp3 m4a aac ogg oga opus wav flac amr"],
  ["documents", "pdf doc docx xls xlsx ppt pptx odt ods odp txt csv rtf epub"],
  ["apk", "apk xapk apks apkm"],
  ["archives", "zip rar 7z tar gz tgz bz2 xz"],
  ["pages", "mht mhtml webarchive"],
] as [Kind, string][]) {
  for (const ext of exts.split(" ")) BY_EXTENSION[ext] = kind;
}

/** A file's kind, as Android's DownloadKind.of: the MIME type unless generic, then the extension. */
export function kindOf(name: string, mime: string | null): Kind {
  const m = (mime ?? "").split(";")[0].trim().toLowerCase();
  if (!GENERIC.has(m)) {
    if (m.startsWith("image/")) return "images";
    if (m.startsWith("video/")) return "videos";
    if (m.startsWith("audio/")) return "audio";
    if (m === "application/vnd.android.package-archive") return "apk";
    if (DOCUMENT_MIMES.has(m) || m.startsWith("application/vnd.openxmlformats-officedocument") || m.startsWith("application/vnd.ms-") || m.startsWith("application/vnd.oasis.opendocument")) {
      return "documents";
    }
    if (ARCHIVE_MIMES.has(m)) return "archives";
    if (PAGE_MIMES.has(m)) return "pages";
  }
  const dot = name.lastIndexOf(".");
  return (dot < 0 ? undefined : BY_EXTENSION[name.slice(dot + 1).toLowerCase()]) ?? "other";
}

/** A size as Android's short file size: 1000 to the kB, one decimal under 10. */
export function size(bytes: number): string {
  const units = ["B", "kB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = new Intl.NumberFormat(lang(), { maximumFractionDigits: unit > 0 && value < 10 ? 1 : 0 });
  return `${digits.format(value)} ${units[unit]}`;
}

/** The chips in Android's order, with their icons. */
function chips(): [Kind, string, string][] {
  return [
    ["images", t("images"), "image"],
    ["videos", t("videos"), "movie"],
    ["audio", t("audio"), "music-note"],
    ["documents", t("documents"), "description"],
    ["apk", t("apk"), "android"],
    ["archives", t("archives"), "folder-zip"],
    ["pages", t("pages"), "article"],
    ["other", t("other"), "draft"],
  ];
}

/** The icon of a download's kind (the chips' icons). */
export function kindIcon(name: string, mime: string | null): string {
  const kind = kindOf(name, mime);
  return chips().find(([k]) => k === kind)?.[2] ?? "draft";
}

/** The chosen chip and the search, kept while the app runs. */
let chosen: Kind | null = null;
let query = "";
onOtherProfile(() => {
  chosen = null;
  query = "";
});
/** The next redraw while a file runs, and whether leaving the page stops it. */
let tick = 0;
let ticking = false;

/** A running download's progress: "1.2 MB of 3.4 MB", or what came so far without a total. */
export function progressText(bytes: number, total: number | null): string {
  return total ? t("x_of_x", size(bytes), size(total)) : size(bytes);
}

/** The status line of a download; `bytes` is what came so far while it runs (the downloads panel). */
export function downloadStatus(d: Download, bytes?: number): string {
  if (d.status === "Running" && bytes) return progressText(bytes, d.total_bytes);
  return status(d);
}

export type { Download };

function status(d: Download): string {
  const site = hostOf(d.url).replace(/^www\./, "");
  switch (d.status) {
    case "Pending":
      return t("waiting_to_start");
    case "Running":
      return t("downloading_x_2", d.total_bytes ? size(d.total_bytes) : site);
    case "Paused":
      return t("paused_waiting_for_the_network");
    case "Failed":
      return t("failed");
    case "Cancelled":
      return t("cancelled");
    default:
      return [d.total_bytes ? size(d.total_bytes) : null, site || null].filter(Boolean).join(" • ");
  }
}

registerScreen("downloads", async (_sub, host) => {
  const [all, recent] = await Promise.all([
    core<Download[]>("downloads.listDownloads"),
    call<(Download & { bytes: number })[]>("downloads_recent").catch(() => []),
  ]);
  // What came so far of each running file (the downloads panel's numbers).
  const bytes = new Map((recent ?? []).map((d) => [d.id, d.bytes]));
  const body = plainPage();
  const list = h("div", { class: "downloads" });
  const kinds = new Set(all.map((d) => kindOf(d.file_name, d.mime_type)));
  if (chosen && !kinds.has(chosen)) chosen = null;
  const chip = (k: Kind | null, label: string, glyph: string): HTMLElement =>
    h(
      "button",
      {
        class: "chip",
        type: "button",
        "aria-pressed": String(chosen === k),
        onclick: () => {
          chosen = k;
          redraw();
        },
      },
      icon(chosen === k ? "check" : glyph),
      label,
    );
  const fill = (): void => {
    const q = query.trim().toLowerCase();
    const shown = all
      .filter((d) => !chosen || kindOf(d.file_name, d.mime_type) === chosen)
      .filter((d) => !q || d.file_name.toLowerCase().includes(q))
      .sort((a, b) => b.created_at - a.created_at);
    list.replaceChildren();
    if (shown.length === 0) {
      list.append(h("p", { class: "screen-empty" }, all.length === 0 ? t("files_you_download_show_up_here") : t("no_downloads_match")));
      return;
    }
    const day = new Intl.DateTimeFormat(lang(), { dateStyle: "medium" });
    let last = "";
    let box: HTMLElement | null = null;
    for (const d of shown) {
      const label = day.format(d.created_at);
      if (label !== last || !box) {
        last = label;
        box = card();
        list.append(h("h2", { class: "section-title" }, label), box);
      }
      box.append(fileRow(d, bytes.get(d.id)));
    }
  };
  headerSearch({
    placeholder: t("search_downloads"),
    value: query,
    onInput: typedSearch(
      (q) => {
        query = q;
      },
      fill,
      150,
    ),
  });
  // A running file's bar moves: the page is drawn again each second while one runs.
  window.clearTimeout(tick);
  if (all.some((d) => d.status === "Running")) {
    tick = window.setTimeout(redraw, 1000);
    if (!ticking) {
      ticking = true;
      onLeave(() => {
        window.clearTimeout(tick);
        ticking = false;
      });
    }
  }
  if (all.length > 0) {
    body.append(h("div", { class: "chips", role: "group" }, chip(null, t("all"), "check"), ...chips().filter(([k]) => kinds.has(k)).map(([k, label, glyph]) => chip(k, label, glyph))));
  }
  body.append(list);
  fill();
  host.append(body);
});

/** A file's row (52 px): its kind's icon, name and status; Show in folder and ⋮ at the end, and
 * the same menu on right-click. A running file shows a 2 px bar. */
function fileRow(d: Download, came: number | undefined): HTMLElement {
  const done = d.status === "Done";
  const running = d.status === "Running" || d.status === "Pending";
  const glyph = chips().find(([k]) => k === kindOf(d.file_name, d.mime_type))?.[2] ?? "draft";
  const more = action("more-vert", t("more_options_for_x", d.file_name), () => menu(d));
  more.classList.add("row-more");
  const el = row({
    icon: glyph,
    title: d.file_name,
    subtitle: d.status === "Running" && came ? progressText(came, d.total_bytes) : status(d),
    onClick: done ? () => void call("download_open", { id: d.id }) : undefined,
    actions: running ? [] : [...(done ? [action("folder", t("show"), () => void call("download_show", { id: d.id }))] : []), more],
  });
  el.classList.add("file-row");
  if (d.status === "Failed") el.querySelector(".row-sub")?.classList.add("alert");
  if (d.status === "Running" && d.total_bytes) {
    el.append(h("progress", { class: "file-progress", max: String(d.total_bytes), value: String(came ?? 0), "aria-label": d.file_name }));
  }
  if (!running) {
    el.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      menu(d);
    });
  }
  return el;
}

/** A file's menu: Open, Show and Delete file for a finished one; Cancel for one waiting for Wi-Fi;
 * Remove from list for every one. */
function menu(d: Download): void {
  const done = d.status === "Done";
  const items = [
    ...(d.status === "Paused" ? [{ id: "cancel", label: t("cancel") }] : []),
    ...(done
      ? [
          { id: "open", label: t("open") },
          { id: "show", label: t("show") },
          { id: "delete", label: t("delete_file") },
        ]
      : []),
    { id: "remove", label: t("remove_from_list") },
  ];
  rowMenu(items, (picked) => void act(d, picked));
}

async function act(d: Download, picked: string): Promise<void> {
  try {
    if (picked === "open") await call("download_open", { id: d.id });
    else if (picked === "show") await call("download_show", { id: d.id });
    else if (picked === "cancel") {
      await call("download_cancel", { id: d.id });
      redraw();
    }
    else if (picked === "delete") {
      await call("download_remove", { id: d.id, deleteFile: true });
      notify(t("deleted_x_2", d.file_name));
      redraw();
    } else if (picked === "remove") {
      await call("download_remove", { id: d.id, deleteFile: false });
      redraw();
    }
  } catch (error) {
    notify(String(error));
  }
}
