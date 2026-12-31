// problem.ts: the status page says and offers what Android's ProblemPage does, per kind.
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.HTMLElement = class {};
globalThis.customElements = { define() {} };
const { setStrings } = await import("../dist/i18n.js");
const { problemSpec, home } = await import("../dist/problem.js");

// Each string is its key, with its first place shown: "can_t_find_x(a.example)".
setStrings("en", new Proxy({}, { get: (_, key) => `${String(key)}({1})` }));

const p = (kind, url = "https://www.a.example/x", code = null) => ({ kind, url, code, reason: null });
const on = { secureDnsOff: false };
const off = { secureDnsOff: true };
const words = (s) => [s.title, s.body, s.primary.action, s.secondary?.action ?? null];

test("each_kind_has_android_words_and_actions", () => {
  assert.deepEqual(words(problemSpec(p("offline"), on)), ["you_re_offline({1})", "connect_to_wi_fi_or_mobile_data({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("notFound"), on)), ["can_t_find_x(a.example)", "check_the_address_for_a_typo({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("timedOut"), on)), ["x_took_too_long_to_respond(a.example)", "the_site_may_be_busy({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("refused"), on)), ["x_refused_to_connect(a.example)", "the_site_may_be_down_or_blocked({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("redirects"), on)), ["x_redirected_you_too_many_times(a.example)", "clearing_the_site_s_cookies_can_fix_this({1})", "clear_cookies_retry", "back"]);
  assert.deepEqual(words(problemSpec(p("secureDns"), on)), ["this_page_did_not_load({1})", "secure_dns_couldn_t_look_up_this_site({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("other"), on)), ["this_page_did_not_load({1})", "check_your_connection_and_try_again({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("httpNotFound"), on)), ["page_not_found({1})", "x_has_no_page_at_this_address(a.example)", "home", "back"]);
  assert.deepEqual(words(problemSpec(p("httpServer"), on)), ["x_is_having_a_problem(a.example)", "the_site_s_server_reported_an_error({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("httpOther"), on)), ["this_page_did_not_load({1})", "x_sent_an_error(a.example)", "retry", null]);
  assert.deepEqual(words(problemSpec(p("crashed"), on)), ["this_page_stopped_working({1})", "it_may_have_used_too_much_memory({1})", "retry", null]);
  assert.deepEqual(words(problemSpec(p("blocked"), on)), ["this_page_is_blocked_by_your_filters({1})", "a_filter_list_you_use_blocks_x(a.example)", "back", "open_anyway"]);
  const s = problemSpec(p("httpNotFound", "https://www.a.example/x", "HTTP 404"), on);
  assert.equal(s.primary.label, "go_to_x(a.example)");
  assert.equal(s.code, "HTTP 404");
  assert.equal(problemSpec(p("notFound"), on).icon, "travel-explore");
});

test("secure_dns_is_offered_only_when_off_and_the_kind_allows_it", () => {
  for (const kind of ["notFound", "timedOut", "refused", "other"]) {
    assert.equal(problemSpec(p(kind), off).secondary?.action, "secure_dns", kind);
    assert.equal(problemSpec(p(kind), on).secondary, undefined, kind);
  }
  for (const kind of ["offline", "secureDns", "httpServer", "crashed"]) {
    assert.equal(problemSpec(p(kind), off).secondary, undefined, kind);
  }
  assert.equal(problemSpec(p("notFound"), off).secondary.label, "turn_on_secure_dns({1})");
});

test("without_a_network_a_page_that_could_not_be_reached_says_offline", () => {
  const gone = { secureDnsOff: true, offline: true };
  for (const kind of ["notFound", "timedOut", "refused", "secureDns", "other"]) {
    assert.deepEqual(words(problemSpec(p(kind), gone)), ["you_re_offline({1})", "connect_to_wi_fi_or_mobile_data({1})", "retry", null], kind);
  }
  assert.equal(problemSpec(p("httpNotFound"), gone).title, "page_not_found({1})");
  assert.equal(problemSpec(p("crashed"), gone).title, "this_page_stopped_working({1})");
});

test("home_only_off_the_home_page", () => {
  assert.equal(home("https://a.example/x?y"), "https://a.example/");
  assert.equal(home("http://127.0.0.1:8080/missing"), "http://127.0.0.1:8080/");
  assert.equal(home("https://a.example/"), null);
  assert.equal(home("about:blank"), null);
  // At the home page itself, a 404 offers Try again instead of Go to.
  assert.equal(problemSpec(p("httpNotFound", "https://a.example/"), on).primary.action, "retry");
});

test("certificate_warns_and_offers_back_or_continue", () => {
  const cert = { kind: "certificate", url: "https://www.a.example/x", code: "NSURLErrorDomain -1202", reason: "is not trusted" };
  const s = problemSpec(cert, off);
  assert.equal(s.tone, "alert");
  assert.equal(s.icon, "gpp-bad");
  assert.equal(s.title, "your_connection_is_not_private({1})");
  assert.equal(s.body, "the_certificate_of_x_x_someone(a.example)");
  assert.deepEqual([s.primary.action, s.secondary?.action], ["back", "proceed"]);
  assert.equal(s.primary.label, "go_back({1})");
  assert.equal(s.secondary.label, "continue_to_x_anyway(a.example)");
  // Continue is drawn in the alert colour (Android `p.alert`); Go back is not.
  assert.equal(s.secondary.alert, true);
  assert.equal(s.primary.alert, undefined);
});

test("a_site_without_https_warns_and_offers_back_or_continue", () => {
  const s = problemSpec(p("noHttps", "http://www.a.example/x"), on);
  assert.equal(s.icon, "gpp-maybe");
  assert.equal(s.tone, "alert");
  assert.equal(s.title, "this_site_doesn_t_support_a_secure_connection({1})");
  assert.equal(s.body, "x_doesn_t_use_https(a.example)");
  assert.deepEqual(s.primary, { label: "go_back({1})", action: "back" });
  assert.deepEqual(s.secondary, { label: "continue_to_site({1})", action: "proceed", alert: true });
});
