//! Service metadata and the embedded API reference.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde_json::Value;

const FULL_OPENAPI: &str = include_str!("../../openapi.json");

/// What `info.version` means. Stated in the canonical document and again in the
/// served one, because the served `info.description` is written here rather
/// than copied — a client should not have to read the repository to know what
/// the version it pins refers to.
const VERSION_POLICY: &str = "The `version` is this document's own, not the crate's: it changes only when the contract does — a new route or field bumps the minor, removing or repurposing a field, tightening a request or changing a response's shape bumps the major — so a client can pin the shape it was built against.";
static PUBLIC_OPENAPI: OnceLock<String> = OnceLock::new();

pub(crate) async fn index() -> Json<Value> {
    Json(serde_json::json!({
        "service": "payvand-api",
        "routes": crate::router::public_routes(),
    }))
}

pub(crate) async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "ok": true }))
}

/// The failure last written to the log.
///
/// A readiness probe runs on a timer, not because somebody asked, so a database
/// that stays down would write one line per probe for as long as it stays down —
/// a log growing in a loop nobody can read. The first failure is news; the same
/// failure repeated is one outage, and the log says once when it ended.
static REPORTED_FAILURE: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn reported_failure() -> std::sync::MutexGuard<'static, Option<String>> {
    REPORTED_FAILURE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Records `error` as the failure being reported and answers whether it is new:
/// the same failure twice in a row is one outage, not two.
fn is_new_failure(reported: &mut Option<String>, error: &str) -> bool {
    if reported.as_deref() == Some(error) {
        return false;
    }
    *reported = Some(error.to_owned());
    true
}

/// `GET /api/ready` — can this instance serve a request?
///
/// One `SELECT 1` against the database, because a database that stops answering
/// has no other symptom a caller can see. The cluster is deliberately not
/// asked: a probe that read the chain would put a cluster round trip on every
/// load-balancer tick, so the age of the last `/api/config` read for the default
/// cluster is reported instead and the caller can judge it. `/health` stays what
/// it was — the process is up — so a liveness check never waits on anything.
pub(crate) async fn ready(State(state): State<crate::AppState>) -> (StatusCode, Json<Value>) {
    match database_answers(&state).await {
        Ok(()) => {
            if reported_failure().take().is_some() {
                tracing::info!("the database answers a readiness probe again");
            }
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "ready": true,
                    "database": "ok",
                    "last_config_read_seconds_ago": crate::config::config_age(
                        &crate::payments::default_cluster()
                    )
                    .map(|age| age.as_secs()),
                })),
            )
        }
        Err(error) => {
            // The detail goes to the operator's log, once per outage reason; the
            // answer names the dependency and says nothing about how to reach it.
            if is_new_failure(&mut reported_failure(), &error) {
                tracing::warn!(%error, "the database did not answer a readiness probe");
            }
            database_unavailable()
        }
    }
}

/// The readiness answer when the database is the thing that failed, shared by
/// the handler and by the router an API comes up on when it never reached its
/// database at all.
pub(crate) fn database_unavailable() -> (StatusCode, Json<Value>) {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({
            "ready": false,
            "failed_dependency": "database",
            "error": "The database is not answering."
        })),
    )
}

/// The readiness route of that same 503 router, which has no database handle to
/// check: reaching this answer already is the failure.
pub(crate) async fn ready_unavailable() -> (StatusCode, Json<Value>) {
    database_unavailable()
}

/// One statement, stepped rather than prepared: a lazy cursor would not prove
/// the database answered. The error is flattened to text because only the log
/// reads it.
async fn database_answers(state: &crate::AppState) -> Result<(), String> {
    let connection = state.db.connect().map_err(|error| error.to_string())?;
    let mut rows = connection
        .query("SELECT 1", ())
        .await
        .map_err(|error| error.to_string())?;
    match rows.next().await {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("the database answered nothing to SELECT 1".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// Collect schema names referenced from a part of the document. Called on the
/// public paths and shared components, never on `components.schemas` itself —
/// otherwise admin schemas would keep one another alive.
fn collect_schema_refs(value: &Value, refs: &mut HashSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                if let Some(name) = reference.strip_prefix("#/components/schemas/") {
                    refs.insert(name.to_string());
                }
            }
            for child in map.values() {
                collect_schema_refs(child, refs);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_schema_refs(child, refs);
            }
        }
        _ => {}
    }
}

/// The public view of the embedded specification. The canonical document in
/// the repository stays complete — including admin operations and their
/// 401/403 responses — but the API host advertises only the public contract.
/// Admin tools live in the web app's `/admin` page.
fn public_openapi() -> &'static str {
    PUBLIC_OPENAPI.get_or_init(|| {
        let mut spec: Value =
            serde_json::from_str(FULL_OPENAPI).expect("embedded OpenAPI must be valid JSON");

        if let Some(paths) = spec.get_mut("paths").and_then(Value::as_object_mut) {
            paths.retain(|path, _| !path.starts_with("/api/admin/"));
        }
        if let Some(tags) = spec.get_mut("tags").and_then(Value::as_array_mut) {
            tags.retain(|tag| tag.get("name").and_then(Value::as_str) != Some("admin"));
        }
        if let Some(info) = spec.get_mut("info") {
            info["description"] = Value::String(format!(
                "Accounts, Solana payment invoices, shops, discounts and wallet links for Payvand.\n\nEvery route below lives on the API origin. Routes marked with a session need `Authorization: Bearer <token>` from `/api/auth/signin` or `/api/auth/signup`. Admin operations are available in the web app's `/admin` page and are not part of this public reference.\n\n{VERSION_POLICY}"
            ));
        }

        // Schemas used only by admin operations would otherwise still appear
        // in Swagger's schema list. Keep exactly what the public contract uses.
        let mut referenced = HashSet::new();
        if let Some(paths) = spec.get("paths") {
            collect_schema_refs(paths, &mut referenced);
        }
        if let Some(components) = spec.get("components").and_then(Value::as_object) {
            for (name, component) in components {
                if name != "schemas" {
                    collect_schema_refs(component, &mut referenced);
                }
            }
        }
        if let Some(schemas) = spec
            .get_mut("components")
            .and_then(|components| components.get_mut("schemas"))
            .and_then(Value::as_object_mut)
        {
            schemas.retain(|name, _| referenced.contains(name));
        }

        serde_json::to_string(&spec).expect("filtered OpenAPI must serialize")
    })
}

/// `GET /api/openapi.json` — the description Swagger UI renders. Written by
/// hand and embedded at compile time: the document is the contract, and it
/// ships with the binary rather than being read from a disk a serverless
/// function does not have.
pub(crate) async fn openapi() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        public_openapi(),
    )
}

/// `GET /api/docs` — the interactive reference itself.
pub(crate) async fn docs() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        include_str!("../../swagger.html"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppState;
    use axum::body::to_bytes;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    async fn body(response: impl IntoResponse) -> String {
        let response = response.into_response();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        String::from_utf8(bytes.to_vec()).expect("utf8")
    }

    async fn state_at(path: &str) -> AppState {
        let db = libsql::Builder::new_local(path)
            .build()
            .await
            .expect("database handle");
        AppState { db: Arc::new(db) }
    }

    /// Readiness proves the database with one query, and reports the age of the
    /// last config read instead of asking the cluster again.
    #[tokio::test]
    async fn readiness_answers_ok_when_the_database_answers() {
        let (status, body) = ready(State(state_at(":memory:").await)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body.0["ready"], Value::Bool(true));
        assert_eq!(body.0["database"], Value::from("ok"));
        assert!(
            body.0.get("last_config_read_seconds_ago").is_some(),
            "the answer reports the config age, null when nothing was read"
        );
    }

    /// A probe runs on a timer, so the log gets one line per outage reason: the
    /// same failure twice in a row is the same outage, and a different failure
    /// is news again.
    #[test]
    fn a_repeated_failure_is_not_reported_twice() {
        let mut reported = None;
        assert!(is_new_failure(&mut reported, "connection refused"));
        assert!(
            !is_new_failure(&mut reported, "connection refused"),
            "one outage is one line"
        );
        assert!(
            is_new_failure(&mut reported, "database is locked"),
            "a new reason is news"
        );
        // Recovery clears it, so the same failure after it is news again.
        reported = None;
        assert!(is_new_failure(&mut reported, "connection refused"));
    }

    /// A database that will not answer is named, and how to reach it is not.
    #[tokio::test]
    async fn readiness_names_the_database_without_its_address() {
        let (status, body) = ready(State(state_at("/dev/null/ready.db").await)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body.0["failed_dependency"], Value::from("database"));
        let answer = body.0.to_string();
        assert!(
            !answer.contains("/dev/null"),
            "the answer leaked the connection string: {answer}"
        );
    }

    /// The index advertises the public contract: every public route is listed,
    /// and none of the internal admin routes leak into it.
    #[tokio::test]
    async fn index_lists_public_routes_only() {
        let response = index().await;
        let listed = response
            .0
            .get("routes")
            .and_then(Value::as_array)
            .expect("routes array")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        let public = crate::router::public_routes();
        assert_eq!(listed.len(), public.len());
        for route in public {
            assert!(listed.contains(&route), "index is missing {route}");
        }
        assert!(
            listed.iter().all(|route| !route.starts_with("/api/admin/")),
            "index advertised an admin route"
        );
    }

    /// The router and its hand-written path list must not drift.
    #[tokio::test]
    async fn router_matches_declared_routes() {
        let mut from_router = Vec::new();
        let source = include_str!("../router.rs");
        // Skip the doc comment and ROUTES constant: only parse real routes.
        let mut rest = &source[source.find("pub fn build_router").expect("router fn")..];
        while let Some(start) = rest.find(".route(") {
            rest = &rest[start + ".route(".len()..];
            let start = rest.find('"').expect("route quote");
            rest = &rest[start + 1..];
            let end = rest.find('"').expect("route path end");
            from_router.push(&rest[..end]);
            rest = &rest[end + 1..];
        }
        // The 503 router serves `/health`, `/api/health` and `/api/ready` as
        // well, so those paths appear twice; the comparison is about which
        // routes exist, not how many routers serve them.
        from_router.sort_unstable();
        from_router.dedup();
        let mut expected = crate::router::ROUTES.to_vec();
        expected.sort_unstable();
        assert_eq!(from_router, expected, "router paths drifted from ROUTES");
    }

    fn resolve_parameter(spec: &Value, parameter: &Value) -> Value {
        if let Some(reference) = parameter.get("$ref").and_then(Value::as_str) {
            let key = reference.rsplit('/').next().unwrap_or("");
            spec["components"]["parameters"]
                .get(key)
                .cloned()
                .unwrap_or_default()
        } else {
            parameter.clone()
        }
    }

    fn parameter_named(spec: &Value, operation: &Value, name: &str) -> Option<Value> {
        operation
            .get("parameters")?
            .as_array()?
            .iter()
            .map(|parameter| resolve_parameter(spec, parameter))
            .find(|parameter| parameter.get("name").and_then(Value::as_str) == Some(name))
    }

    #[tokio::test]
    async fn embedded_spec_and_docs_match_the_router() {
        let full: Value = serde_json::from_str(FULL_OPENAPI).expect("valid canonical OpenAPI JSON");
        let public: Value =
            serde_json::from_str(&body(openapi().await).await).expect("valid public OpenAPI JSON");

        for path in [
            "/",
            "/health",
            "/api/health",
            "/api/docs",
            "/api/openapi.json",
        ] {
            assert!(
                public["paths"].get(path).is_some(),
                "public OpenAPI is missing {path}"
            );
        }
        for path in [
            "/api/admin/payments",
            "/api/admin/chain",
            "/api/admin/airdrops",
            "/api/admin/waitlist",
            "/api/admin/waitlist/{email}",
        ] {
            assert!(
                full["paths"].get(path).is_some(),
                "canonical OpenAPI is missing {path}"
            );
        }
        assert!(
            public["servers"]
                .as_array()
                .expect("servers")
                .iter()
                .any(|server| server["url"] == "http://127.0.0.1:8787"),
            "the local server URL is missing"
        );
        assert!(
            public["servers"]
                .as_array()
                .expect("servers")
                .iter()
                .any(|server| server["url"] == "https://payvand-api.vercel.app"),
            "the production server URL is missing"
        );

        // The canonical document keeps the auth contract for admin operations,
        // even though the public view does not advertise them.
        for (path, operations) in full["paths"]
            .as_object()
            .expect("paths object")
            .iter()
            .filter(|(path, _)| path.starts_with("/api/admin/"))
        {
            for (method, operation) in
                operations
                    .as_object()
                    .expect("path item")
                    .iter()
                    .filter(|(method, _)| {
                        matches!(method.as_str(), "get" | "post" | "patch" | "delete")
                    })
            {
                let responses = &operation["responses"];
                assert!(
                    responses.get("401").is_some(),
                    "{method} {path} is missing a 401 response"
                );
                assert!(
                    responses.get("403").is_some(),
                    "{method} {path} is missing a 403 response"
                );
            }
        }

        for path in [
            "/api/admin/shops",
            "/api/admin/products",
            "/api/admin/discounts",
        ] {
            let limit = parameter_named(&full, &full["paths"][path]["get"], "limit")
                .unwrap_or_else(|| panic!("{path} is missing a limit parameter"));
            assert_eq!(limit["schema"]["default"], 25, "{path} default");
        }

        let html = body(docs().await).await;
        assert!(html.contains("url: '/api/openapi.json'"));
        assert!(html.contains("persistAuthorization: false"));
        assert_eq!(
            html.matches("integrity=\"sha384-").count(),
            2,
            "both CDN assets need an integrity hash"
        );
        assert_eq!(html.matches("crossorigin=\"anonymous\"").count(), 2);
    }

    /// The document and the router name the same paths, in both directions.
    ///
    /// `openapi.json` is written by hand and `ROUTES` is the router's own list,
    /// so the two can drift either way: a route that ships undocumented (the
    /// nine that were missing when this test was added) or a path left in the
    /// document for a route that no longer exists. The comparison is exact,
    /// parameter names included, so a renamed `{id}` cannot slip through it.
    #[test]
    fn openapi_documents_exactly_the_routes() {
        let full: Value = serde_json::from_str(FULL_OPENAPI).expect("embedded OpenAPI JSON");
        let documented: Vec<&str> = full["paths"]
            .as_object()
            .expect("paths object")
            .keys()
            .map(String::as_str)
            .collect();

        // Forward: nothing public ships without an entry, so a client reading
        // the served document can reach every route the API offers.
        let missing: Vec<&str> = crate::router::public_routes()
            .into_iter()
            .filter(|route| !documented.contains(route))
            .collect();
        assert!(
            missing.is_empty(),
            "routes missing from openapi.json: {missing:?}"
        );

        // Reverse: the document invents nothing. Admin paths are part of the
        // canonical document — stripped only when it is served — so they are
        // checked against the whole table, not the public half.
        let invented: Vec<&str> = documented
            .into_iter()
            .filter(|path| !crate::router::ROUTES.contains(path))
            .collect();
        assert!(
            invented.is_empty(),
            "openapi.json documents paths that are not routes: {invented:?}"
        );
    }

    /// Swagger must show only the public surface. The admin endpoints stay in
    /// the router and in the canonical spec; they are simply not advertised.
    #[tokio::test]
    async fn public_spec_hides_admin_routes_and_tag() {
        let public: Value =
            serde_json::from_str(&body(openapi().await).await).expect("valid public OpenAPI JSON");

        assert!(
            public["paths"]
                .as_object()
                .expect("paths object")
                .keys()
                .all(|path| !path.starts_with("/api/admin/")),
            "public OpenAPI advertised an admin route"
        );
        assert!(
            !public["tags"]
                .as_array()
                .expect("tags")
                .iter()
                .any(|tag| tag["name"] == "admin"),
            "public OpenAPI advertised the admin tag"
        );

        let schemas = public["components"]["schemas"]
            .as_object()
            .expect("schemas");
        assert!(
            !schemas.keys().any(|name| name.starts_with("Admin")),
            "public OpenAPI advertised an admin schema"
        );
        for name in ["PaymentsPage", "WaitlistEntry", "WaitlistPage"] {
            assert!(
                !schemas.contains_key(name),
                "public OpenAPI advertised admin-only schema {name}"
            );
        }

        let description = public["info"]["description"].as_str().expect("description");
        assert!(description.contains("/admin"));
        assert!(!description.contains("ADMIN_EMAILS"));
    }

    /// The version policy is written twice — in the canonical file and in the
    /// description the API serves — so this is what keeps the wording equal.
    #[test]
    fn both_documents_state_the_version_policy() {
        let full: Value = serde_json::from_str(FULL_OPENAPI).expect("canonical OpenAPI JSON");
        assert!(
            full["info"]["description"]
                .as_str()
                .expect("canonical description")
                .contains(VERSION_POLICY),
            "openapi.json lost the version policy"
        );

        let public: Value = serde_json::from_str(public_openapi()).expect("public OpenAPI JSON");
        assert!(
            public["info"]["description"]
                .as_str()
                .expect("public description")
                .contains(VERSION_POLICY),
            "the served description lost the version policy"
        );
    }
}
