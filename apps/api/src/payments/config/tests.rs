use super::*;

/// The endpoint travels inside a payment code, which is the shape a request
/// forgery attempt takes: a stranger's QR pointing the API at whatever it
/// can reach.
#[test]
fn refuses_an_endpoint_outside_the_allowlist() {
    for hostile in [
        "http://169.254.169.254/latest/meta-data",
        "http://127.0.0.1:5432",
        "https://api.devnet.solana.com@evil.example",
        "https://evil.example/",
        "ftp://api.devnet.solana.com",
        "file:///etc/passwd",
    ] {
        assert!(
            resolve_endpoint(Some(hostile), "devnet").is_err(),
            "{hostile} should not be fetched"
        );
    }
}

/// The checkout reads invoice state, not settlement history: `finalized`
/// trails the `confirmed` a wallet waits for by a dozen seconds, and a paid
/// invoice came back `pending` for exactly that long.
#[test]
fn invoice_reads_use_confirmed_commitment() {
    let rpc = payment_rpc("https://api.devnet.solana.com".into());
    assert_eq!(rpc.commitment(), CommitmentConfig::confirmed());
}

/// A stand-in for the environment, so precedence can be tested without writing
/// to the one every test thread shares.
fn lookup(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    }
}

/// A key set for one cluster is that cluster's alone: the whole point of the
/// per-cluster variables is that a mainnet key never reaches a devnet read.
#[test]
fn each_cluster_uses_its_own_variable_first() {
    let env = lookup(&[
        ("SOLANA_RPC_URL_MAINNET", "https://mainnet.example/v2/key"),
        ("SOLANA_RPC_URL_DEVNET", "https://devnet.example/v2/key"),
        ("SOLANA_RPC_URL", "https://legacy.example/v2/key"),
    ]);

    assert_eq!(
        rpc_url_with(&env, "mainnet").unwrap(),
        "https://mainnet.example/v2/key"
    );
    assert_eq!(
        rpc_url_with(&env, "mainnet-beta").unwrap(),
        "https://mainnet.example/v2/key"
    );
    assert_eq!(
        rpc_url_with(&env, "devnet").unwrap(),
        "https://devnet.example/v2/key"
    );
    // A cluster with no variable of its own still gets the legacy one.
    assert_eq!(
        rpc_url_with(&env, "testnet").unwrap(),
        "https://legacy.example/v2/key"
    );
}

#[test]
fn a_mainnet_key_is_never_handed_to_a_devnet_read() {
    let env = lookup(&[("SOLANA_RPC_URL_MAINNET", "https://mainnet.example/v2/key")]);
    assert_eq!(
        rpc_url_with(&env, "devnet").unwrap(),
        "https://api.devnet.solana.com"
    );

    let env = lookup(&[("SOLANA_RPC_URL_DEVNET", "https://devnet.example/v2/key")]);
    assert_eq!(
        rpc_url_with(&env, "mainnet").unwrap(),
        "https://api.mainnet-beta.solana.com"
    );
}

#[test]
fn an_unknown_cluster_needs_an_endpoint_of_its_own() {
    let empty = lookup(&[]);
    assert!(rpc_url_with(&empty, "surfpool").is_err());
    let named = lookup(&[("SOLANA_RPC_URL", "http://127.0.0.1:8899")]);
    assert_eq!(
        rpc_url_with(&named, "surfpool").unwrap(),
        "http://127.0.0.1:8899"
    );
}

/// The safety net is the cluster's own public endpoint unless the operator names
/// another one, and a fallback can only be an origin this API already trusts —
/// checked when it is resolved, not when a payment is already in flight.
#[test]
fn the_fallback_is_the_public_endpoint_or_an_allowed_override() {
    let empty = lookup(&[]);
    let allowed: Vec<String> = vec![
        "https://api.devnet.solana.com".into(),
        "https://api.mainnet-beta.solana.com".into(),
        "https://backup.example".into(),
    ];
    assert_eq!(
        fallback_url_with(&empty, &allowed, "devnet").unwrap(),
        "https://api.devnet.solana.com"
    );
    assert_eq!(
        fallback_url_with(&empty, &allowed, "mainnet").unwrap(),
        "https://api.mainnet-beta.solana.com"
    );

    let override_env = lookup(&[(
        "SOLANA_RPC_FALLBACK_URL_DEVNET",
        "https://backup.example/rpc",
    )]);
    assert_eq!(
        fallback_url_with(&override_env, &allowed, "devnet").unwrap(),
        "https://backup.example/rpc"
    );

    let hostile = lookup(&[("SOLANA_RPC_FALLBACK_URL_DEVNET", "https://evil.example/rpc")]);
    assert!(fallback_url_with(&hostile, &allowed, "devnet").is_err());
}

/// A provider URL carries its key in the path; a log line only needs to say
/// which provider it was.
#[test]
fn redaction_keeps_the_origin_and_drops_the_key() {
    assert_eq!(
        redact_endpoint("https://solana-mainnet.g.alchemy.com/v2/SECRET"),
        "https://solana-mainnet.g.alchemy.com"
    );
    assert_eq!(
        redact_endpoint("http://127.0.0.1:8899"),
        "http://127.0.0.1:8899"
    );
    assert_eq!(
        redact_endpoint("https://api.devnet.solana.com/"),
        "https://api.devnet.solana.com"
    );
    // The public endpoints have nothing to hide, so they are unchanged.
    assert_eq!(
        redact_endpoint("https://api.devnet.solana.com"),
        "https://api.devnet.solana.com"
    );
}

/// An error's own text is where a key usually escapes: a transport failure
/// quotes the URL it could not reach.
#[test]
fn an_errors_own_text_has_its_urls_reduced() {
    assert_eq!(
        crate::payments::provider::redact_urls(
            "error sending request for url (https://solana-devnet.g.alchemy.com/v2/SECRET): timed out"
        ),
        "error sending request for url (https://solana-devnet.g.alchemy.com): timed out"
    );
    assert_eq!(
        crate::payments::provider::redact_urls("HTTP 429 Too Many Requests"),
        "HTTP 429 Too Many Requests"
    );
}

#[test]
fn accepts_the_endpoints_the_operator_already_trusts() {
    assert_eq!(
        resolve_endpoint(Some("https://api.devnet.solana.com"), "devnet").unwrap(),
        "https://api.devnet.solana.com"
    );
    // A path and a port on the same origin are still that origin.
    assert!(resolve_endpoint(Some("http://127.0.0.1:8899/"), "localnet").is_ok());
    // With no endpoint in the code, the cluster decides.
    assert_eq!(
        resolve_endpoint(None, "devnet").unwrap(),
        "https://api.devnet.solana.com"
    );
}

#[test]
fn refuses_an_overlong_endpoint_or_cluster() {
    let base = "https://api.devnet.solana.com/";
    let fits = format!("{base}{}", "a".repeat(MAX_ENDPOINT_LEN - base.len()));
    assert!(resolve_endpoint(Some(&fits), "devnet").is_ok());
    assert!(resolve_endpoint(Some(&format!("{fits}a")), "devnet").is_err());
    // An explicit endpoint must not let any cluster name through.
    let cluster = "d".repeat(MAX_CLUSTER_LEN + 1);
    assert!(resolve_endpoint(Some(base), &cluster).is_err());
}
