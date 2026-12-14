//! adblock's domain resolver over `domain::psl` instead of its embedded `addr` and `psl`
//! (docs/09 §8.4). Requests need it to tell first-party from third-party.

use adblock::url_parser::ResolvesDomain;

use crate::domain::psl;

pub struct PslResolver;

impl ResolvesDomain for PslResolver {
    /// The registrable domain of `host` (or its suffix, when the host is one) as byte offsets;
    /// the whole host when it is not a valid domain name. What adblock's own resolver answered.
    fn get_host_domain(&self, host: &str) -> (usize, usize) {
        if host.is_empty() {
            return (0, 0);
        }
        match psl::parse(host) {
            None => (0, host.len()),
            Some(name) => (
                host.len() - name.root().unwrap_or_else(|| name.suffix()).len(),
                host.len(),
            ),
        }
    }
}

/// Hands [`PslResolver`] to adblock; later calls do nothing. Must run before the first request
/// is checked: without a resolver adblock panics.
pub fn install() {
    let _ = adblock::url_parser::set_domain_resolver(Box::new(PslResolver));
}
