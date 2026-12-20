// Settings › Backup and restore (docs/09 §11.5; Android BackupRestore.kt): what the person set up, in
// one file locked with a password. The core makes and opens it (rust/src/app/backup.rs).
import { call } from "../ipc.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";
import { rebuild } from "./adblock.js";
import { card, note, notify, prompt, redraw, row } from "./kit.js";

/** Asks for the password; blank is no answer. */
async function password(action: string): Promise<string | null> {
  const typed = await prompt(action, { placeholder: t("password"), action, label: t("password") });
  return typed?.trim() || null;
}

async function backUp(): Promise<void> {
  const typed = await password(t("back_up"));
  if (!typed) return;
  try {
    await call<string>("backup_create", { password: typed });
    notify(t("backup_saved"), { label: t("show"), run: () => void call("bookmarks_export_show") });
  } catch {
    notify(t("backup_could_not_be_saved"));
  }
}

async function restore(chosen: File): Promise<void> {
  const typed = await password(t("restore"));
  if (!typed) return;
  try {
    await call("backup_restore", { file: await chosen.text(), password: typed });
  } catch {
    notify(t("backup_wrong"));
    return;
  }
  await rebuild();
  notify(t("backup_restored"));
  redraw();
  // Lists the backup turned on that were never downloaded come now.
  void call("filters_update", { force: false });
}

export async function backupSettings(): Promise<HTMLElement[]> {
  const file = h("input", { type: "file", hidden: true });
  file.addEventListener("change", () => {
    const chosen = file.files?.[0];
    file.value = "";
    if (chosen) void restore(chosen);
  });
  return [
    card(
      row({ title: t("back_up"), subtitle: t("backup_summary"), onClick: () => void backUp() }),
      row({ title: t("restore_a_backup"), onClick: () => file.click() }),
      file,
    ),
    note(t("backup_password_note")),
  ];
}
