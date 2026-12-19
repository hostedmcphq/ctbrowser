// The HTTP sign-in sheet (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 6; Android
// Sheets sign-in): a site asks for a user name and password. Drawn in the overlay under the
// omnibox; Sign in answers the waiting request (`prompt_answer`), and anything that closes the
// overlay answers it as dismissed (src-tauri/src/prompts.rs).
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";
import { fitOverlay, sheetField, sheetForm, sheetLine } from "./sheet.js";

/** src-tauri `prompts::ask` data for kind `signin`, with the request's id. */
export interface SigninData {
  id: number;
  host: string;
  /** The page is plain http: the password goes unencrypted. */
  http: boolean;
}

export interface SigninField {
  name: "user" | "password";
  type: "text" | "password";
  label: string;
}

export interface SigninSpec {
  title: string;
  line: string;
  note: string | null;
  fields: SigninField[];
  cancel: string;
  submit: string;
}

/** What the sheet says and asks (Android: title Sign in, the host's line, the http warning). */
export function signinSpec(d: SigninData): SigninSpec {
  return {
    title: t("sign_in"),
    line: t("x_asks_you_to_sign_in", d.host),
    note: d.http ? t("sign_in_not_private") : null,
    fields: [
      { name: "user", type: "text", label: t("user_name") },
      { name: "password", type: "password", label: t("password") },
    ],
    cancel: t("cancel"),
    submit: t("sign_in"),
  };
}

/** The sheet's height in the overlay before it is drawn, with or without the http warning. */
export function signinHeight(d: SigninData): number {
  return d.http ? 330 : 280;
}

export function renderSignin(data: unknown, body: HTMLElement): void {
  const d = data as SigninData;
  const s = signinSpec(d);
  const inputs = s.fields.map((f) =>
    h("input", { class: "sheet-field", type: f.type, name: f.name, autocomplete: "off", autocapitalize: "off", spellcheck: "false", "aria-label": f.label }),
  );
  const [user, password] = inputs as [HTMLInputElement, HTMLInputElement];
  const form = sheetForm({
    title: s.title,
    body: [sheetLine(s.line), s.note ? sheetLine(s.note, true) : null, ...s.fields.map((f, i) => sheetField(f.label, inputs[i]))],
    cancel: { label: s.cancel, run: () => void call("overlay_hide") },
    action: s.submit,
    // Enter in either field submits.
    submit: async () => {
      await call("prompt_answer", { id: d.id, value: { user: user.value, password: password.value } }).catch(() => {});
      void call("overlay_hide");
    },
  });
  body.append(form);
  fitOverlay("signin", form);
  user.focus();
}
