// C ABI of the CTBrowser Rust core for iOS and macOS (ADR-25).
// Source: rust/src/platform/apple.rs. Design: docs/decisions/2026-12-04-minggu22-ios-spike.md §4.1.
//
// Strings in are NUL-terminated UTF-8 or NULL (absent). Strings out belong to the core and must be
// given back with ct_string_free; NULL out means "none". No function unwinds into the caller.
// JSON answers are {"ok": value} or {"err": {"kind", "message"}}.

#ifndef CT_CORE_H
#define CT_CORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Opens the core once per process: CoreConfig JSON in, {"ok": InitResult} or {"err"} out.
char *ct_init(const char *config_json);

/// The JSON door to every other core function (method such as "settings.getSettings").
char *ct_call(const char *method, const char *args_json);

/// A main-frame navigation through the filters: NULL to go ahead, "" when a rule blocks the page,
/// or the address without its tracking parameters.
char *ct_check_navigation(const char *url);

/// True for a pop-up ad opened by `opener` in tab `tab_id`, to close.
bool ct_check_popup(const char *url, const char *opener, int32_t tab_id);

/// Document-start script for the host of `url`; NULL when there is nothing to inject.
char *ct_host_script(const char *url);

/// CosmeticPayload JSON ({css, script, generichide}) for `url`; NULL when it holds nothing.
char *ct_cosmetic_json(const char *url);

/// A new main-frame navigation of the tab: its counters start again.
void ct_reset_tab(int32_t tab_id);

/// A downloaded filter list: {"ok": ApplyOutcome} or {"err"}.
char *ct_apply_list(const char *id, int32_t status, const uint8_t *body, size_t len,
                    const char *etag, const char *last_modified);

/// One `!#include` sub-file of a list: {"ok": ApplyOutcome} or {"err"}.
char *ct_apply_include(const char *id, const char *url, const uint8_t *body, size_t len);

/// Gives back a string the core returned. NULL is ignored.
void ct_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif
