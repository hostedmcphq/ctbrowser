//! ADR-04: the engine is read from WebView threads and swapped from a build thread.
//! Fails to compile if `adblock`'s `single-thread` feature comes back.

static_assertions::assert_impl_all!(adblock::Engine: Send, Sync);
