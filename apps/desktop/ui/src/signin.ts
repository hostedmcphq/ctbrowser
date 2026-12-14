// The HTTP sign-in sheet (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 6; Android
// Sheets sign-in): a site asks for a user name and password. Drawn in the overlay under the
// omnibox; Sign in answers the waiting request (`prompt_answer`), and anything that closes the
// overlay answers it as dismissed (src-tauri/src/prompts.rs).
import { call } from "./ipc.js";
import { h } from "./dom.js";
import { t } from "./i18n.js";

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

/** The sheet's height in the overlay, with or without the http warning. */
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
  const form = h(
    "form",
    { class: "sheet" },
    h("h2", { class: "sheet-title" }, s.title),
    h("p", { class: "sheet-line" }, s.line),
    s.note ? h("p", { class: "sheet-line alert" }, s.note) : null,
    ...s.fields.map((f, i) => h("label", { class: "sheet-label" }, f.label, inputs[i])),
    h("div", { class: "sheet-actions" },
      h("button", { class: "sheet-button", type: "button", onclick: () => void call("overlay_hide") }, s.cancel),
      h("button", { class: "sheet-button primary", type: "submit" }, s.submit),
    ),
  );
  // Enter in either field submits.
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    await call("prompt_answer", { id: d.id, value: { user: user.value, password: password.value } }).catch(() => {});
    void call("overlay_hide");
  });
  body.append(form);
  user.focus();
}
