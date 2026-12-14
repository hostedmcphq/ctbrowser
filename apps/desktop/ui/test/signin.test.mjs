// signin.ts: the HTTP sign-in sheet says and asks what Android's sign-in sheet does.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { signinSpec } = await import("../dist/signin.js");

setStrings("en", {
  sign_in: "Sign in",
  x_asks_you_to_sign_in: "{1} asks you to sign in",
  sign_in_not_private: "Not private.",
  user_name: "User name",
  password: "Password",
  cancel: "Cancel",
});

test("signin_sheet_has_two_fields_and_the_http_note_only_on_http", () => {
  const s = signinSpec({ id: 1, host: "a.example", http: false });
  assert.equal(s.title, "Sign in");
  assert.equal(s.line, "a.example asks you to sign in");
  assert.equal(s.note, null);
  assert.deepEqual(s.fields.map((f) => [f.name, f.type, f.label]), [["user", "text", "User name"], ["password", "password", "Password"]]);
  assert.deepEqual([s.cancel, s.submit], ["Cancel", "Sign in"]);
  assert.equal(signinSpec({ id: 1, host: "a.example", http: true }).note, "Not private.");
});
