// SPDX-License-Identifier: AGPL-3.0-only

// The route table of docs/guides/api.md and the routers of src/api/server.rs
// name the same method and path pairs. The source is read as text because an
// axum router cannot list its routes.

use std::collections::BTreeSet;

const SERVER: &str = include_str!("../../server.rs");
const GUIDE: &str = include_str!("../../../../docs/guides/api.md");
const ROUTERS: [&str; 2] = ["router_for_state", "fleet_telemetry_router"];

type Pair = (String, String);

fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("fn {name}("))
        .unwrap_or_else(|| panic!("router function {name} not found"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").expect("end of the router function");
    &rest[..end]
}

/// Every `.route("<path>", <method>(` of the two production routers.
fn served_routes() -> BTreeSet<Pair> {
    let mut routes = BTreeSet::new();
    for name in ROUTERS {
        let mut rest = function_body(SERVER, name);
        while let Some(at) = rest.find(".route(") {
            rest = rest[at + ".route(".len()..].trim_start();
            let Some(after_quote) = rest.strip_prefix('"') else { continue };
            let (path, tail) = after_quote.split_once('"').expect("closing quote of a route path");
            let tail = tail.trim_start().strip_prefix(',').expect("method after the path").trim_start();
            let method = tail.split('(').next().expect("method name").trim();
            routes.insert((method.to_ascii_uppercase(), path.to_owned()));
        }
    }
    routes
}

/// Every table row of the guide whose first cell is an HTTP method.
fn documented_routes() -> BTreeSet<Pair> {
    GUIDE
        .lines()
        .filter_map(|line| {
            let mut cells = line.trim().strip_prefix('|')?.split('|').map(|cell| cell.trim().trim_matches('`'));
            let method = cells.next()?;
            let path = cells.next()?;
            matches!(method, "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "HEAD")
                .then(|| (method.to_owned(), path.to_owned()))
        })
        .collect()
}

#[test]
fn route_docs_match_the_served_routes() {
    let served = served_routes();
    let documented = documented_routes();
    assert!(served.len() >= 20, "the router scan found only {served:?}");
    assert!(
        served.contains(&("GET".to_owned(), "/v1/vehicles/{vehicle_id}/charges".to_owned())),
        "the scan must see the charge routes"
    );
    let undocumented: Vec<_> = served.difference(&documented).collect();
    let unserved: Vec<_> = documented.difference(&served).collect();
    assert!(
        undocumented.is_empty() && unserved.is_empty(),
        "docs/guides/api.md and src/api/server.rs disagree; served but not documented: {undocumented:?}; documented but not served: {unserved:?}"
    );
}

#[test]
fn route_docs_scan_rejects_a_missing_or_extra_row() {
    let mut documented = documented_routes();
    let removed = ("GET".to_owned(), "/v1/vehicles/{vehicle_id}/charges".to_owned());
    assert!(documented.remove(&removed), "the charges row is documented");
    assert_ne!(served_routes(), documented, "a missing row is detected");
    documented.insert(removed);
    documented.insert(("GET".to_owned(), "/v1/not-a-route".to_owned()));
    assert_ne!(served_routes(), documented, "an extra row is detected");
}
