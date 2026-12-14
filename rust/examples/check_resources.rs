//! Checks rust/assets/resources.json after tool/make_resources.mjs: every resource loads and a
//! few common scriptlets assemble into a page script.

use adblock::resources::{InMemoryResourceStorage, PermissionMask, ResourceStorage};
use ct_core::infra::adblock::resources::resources;

fn main() {
    let mut storage = InMemoryResourceStorage::default();
    let mut refused = 0;
    for r in resources() {
        if let Err(e) = storage.add_resource(r.clone()) {
            refused += 1;
            println!("refused {}: {e:?}", r.name);
        }
    }
    println!("{} loaded, {refused} refused", resources().len() - refused);

    let storage = ResourceStorage::from_backend(storage);
    for args in [
        "set-constant, adBlockDetected, false",
        "nobab",
        "json-prune, ads",
        "abort-on-property-read, adsbygoogle",
    ] {
        let script = storage.get_scriptlet_resources([(args, PermissionMask::default())]);
        println!("+js({args}) -> {} bytes", script.len());
    }
}
