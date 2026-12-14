// sitepanel.ts: the connection line and the certificate rows of the site panel.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { connectionLine, certificateRows } = await import("../dist/sitepanel.js");

setStrings("en", {
  connection_is_secure: "Connection is secure",
  connection_is_not_secure: "Connection is not secure",
  this_site_does_not_use_encryption: "No encryption.",
  certificate_details_are_not_available_for: "Not available.",
  issued_to: "Issued to",
  issued_by: "Issued by",
  valid_until: "Valid until",
  certificate_not_valid: "Certificate not valid",
  you_chose_to_continue_although_the: "You chose to continue.",
});

test("connection_line_follows_the_scheme", () => {
  assert.deepEqual(connectionLine("https://a.example/"), { secure: true, title: "Connection is secure", detail: "" });
  assert.deepEqual(connectionLine("http://a.example/"), { secure: false, title: "Connection is not secure", detail: "No encryption." });
});

test("connection_line_after_continuing_past_a_certificate", () => {
  assert.deepEqual(connectionLine("https://a.example/", true), { secure: false, title: "Certificate not valid", detail: "You chose to continue." });
  assert.deepEqual(connectionLine("https://a.example/", false), { secure: true, title: "Connection is secure", detail: "" });
});

test("certificate_rows_or_the_not_available_line", () => {
  assert.deepEqual(certificateRows(null), [["", "Not available."]]);
  const rows = certificateRows({ issued_to: "a.example", issued_by: "Some CA", valid_until_ms: null });
  assert.deepEqual(rows, [["Issued to", "a.example"], ["Issued by", "Some CA"]]);
});
