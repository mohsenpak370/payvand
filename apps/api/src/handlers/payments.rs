//! Payment endpoints that compose the payments and discounts modules.

use std::collections::HashSet;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

use crate::payments::{ApiError, CreatePaymentRequest, PaymentQuery};
use crate::AppState;

/// The invoice request plus the products its cart contained, which are kept
/// beside the invoice so a rating of the order reaches those products too.
#[derive(Deserialize)]
pub(crate) struct CreatePaymentBody {
    #[serde(flatten)]
    request: CreatePaymentRequest,
    #[serde(default)]
    product_ids: Vec<String>,
}

/// Validates a payment request the seller's wallet just wrote on chain and
/// returns the canonical record together with the QR payload to render.
/// Only reachable by a signed-in account.
pub(crate) async fn create_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreatePaymentBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let CreatePaymentBody {
        request,
        product_ids: requested_products,
    } = body;
    let user = crate::auth::require_user(&state.db, &headers).await?;
    let discount_code = request.discount_code.clone();
    // A shop named in the body is checked before anything is recorded: the id
    // comes from the client, and a payment must never be filed under somebody
    // else's shop.
    let shop_id =
        crate::shops::require_own_shop(&state.db, &user.id, request.shop_id.as_deref()).await?;
    if shop_id.is_some() {
        crate::subscription::require_shop_access(&state, &user.id).await?;
    }
    // Only products of that shop are kept, and only once each: the client's
    // list is a hint and must never rate another shop's product.
    let product_ids = match shop_id.as_deref() {
        Some(shop_id) => {
            let connection = state.db.connect().map_err(crate::auth::internal)?;
            let mut rows = connection
                .query(
                    "SELECT id FROM products WHERE shop_id = ?1",
                    [shop_id.to_string()],
                )
                .await
                .map_err(crate::auth::internal)?;
            let mut owned = HashSet::new();
            while let Some(row) = rows.next().await.map_err(crate::auth::internal)? {
                owned.insert(row.get::<String>(0).map_err(crate::auth::internal)?);
            }
            let mut kept: Vec<String> = Vec::new();
            for id in requested_products {
                if owned.contains(&id) && !kept.contains(&id) {
                    kept.push(id);
                }
            }
            kept
        }
        None => Vec::new(),
    };
    let mut payment = crate::payments::create_payment(request)?;
    let config = crate::config::config_for_cluster(&payment.cluster).await?;
    crate::payments::ensure_options_above_floor(&config, &payment.options)?;
    // A code attached to the invoice is resolved before anything is recorded:
    // one that takes the price below the minimum would leave a code nobody can
    // pay. Its percentage goes in the payload, so the buyer types nothing.
    if let Some(code) = &discount_code {
        let discount = crate::discounts::resolve_for_seller(&state.db, &user.id, code).await?;
        for option in &payment.options {
            crate::payments::ensure_discount_above_floor(
                &config,
                &option.currency,
                option.amount,
                crate::discounts::discounted_lamports(option.amount, discount.percent_off),
            )?;
        }
        payment.discount = Some(discount);
    }
    // The invoice is recorded here, with its name, its facts, the account that
    // made it and the shop it was made on: the feeds list these rows and ask the
    // cluster only whether each one settled.
    crate::payments::remember_invoice_with_code(
        &state.db,
        &payment,
        Some(&user.id),
        None,
        shop_id.as_deref(),
        discount_code.as_deref(),
        &product_ids,
    )
    .await;

    // The buyer's scan-to-pay screen asks the API for this seller's codes.
    payment.seller_user = Some(user.id.clone());
    let qr_payload = crate::payments::issue_code(&state.db, &payment, shop_id.as_deref()).await?;
    Ok(Json(
        serde_json::json!({ "payment": payment, "qrPayload": qr_payload }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct CodeQuery {
    #[serde(default)]
    key: String,
}

/// The invoice a short payment link names. Public like the status read, but
/// only for a caller holding the link: the key is in it.
pub(crate) async fn payment_code(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<CodeQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let payload = crate::payments::read_code(&state.db, &id, &query.key).await?;
    Ok(Json(serde_json::json!({ "qrPayload": payload })))
}

/// Live status of a payment, read straight from the cluster.
pub(crate) async fn get_payment(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<PaymentQuery>,
) -> Result<Json<crate::payments::PaymentRecord>, ApiError> {
    Ok(Json(
        crate::payments::fetch_payment(&id, query, &state.db).await?,
    ))
}

/// Batch status read — the seller's screen watches the invoice address and
/// every discounted variant in a single round trip.
pub(crate) async fn watch_payments(
    State(state): State<AppState>,
    Json(request): Json<crate::payments::WatchRequest>,
) -> Result<Json<Vec<crate::payments::PaymentRecord>>, ApiError> {
    Ok(Json(crate::payments::fetch_many(request, &state.db).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SignupRequest;
    use crate::payments::CreateOption;
    use axum::http::header;

    async fn test_state() -> (AppState, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "payvand-payment-handler-test-{}.db",
            crate::auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        crate::config::seed_test_config();
        (
            AppState {
                db: std::sync::Arc::new(db),
            },
            path,
        )
    }

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            format!("Bearer {token}").parse().expect("header value"),
        );
        headers
    }

    fn request(options: Vec<CreateOption>, amount_lamports: u64) -> CreatePaymentRequest {
        CreatePaymentRequest {
            payment_pda: String::new(),
            seller: "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin".to_string(),
            reference: "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J".to_string(),
            amount_lamports,
            options,
            memo: "coffee".to_string(),
            name: None,
            description: None,
            items: Vec::new(),
            discount_code: None,
            allow_discounts: false,
            shop_id: None,
            cluster: "devnet".to_string(),
            endpoint: None,
        }
    }

    async fn invoice_rows(state: &AppState) -> i64 {
        let connection = state.db.connect().expect("connect");
        let mut rows = connection
            .query("SELECT COUNT(*) FROM invoice_meta", ())
            .await
            .expect("count");
        rows.next()
            .await
            .expect("row")
            .expect("count row")
            .get(0)
            .expect("count")
    }

    #[tokio::test]
    async fn payment_creation_refuses_a_price_below_the_fee_floor() {
        let (state, path) = test_state().await;
        let token = crate::auth::signup(
            State(state.clone()),
            Json(SignupRequest {
                email: "seller@example.com".into(),
                password: "correct horse battery staple".into(),
            }),
        )
        .await
        .expect("signup")
        .0
        .token;
        let headers = bearer(&token);

        // An old client sends one SOL amount: below 813,401 lamports it is refused.
        let refused = create_payment(
            State(state.clone()),
            headers.clone(),
            Json(CreatePaymentBody {
                request: request(Vec::new(), 813_400),
                product_ids: Vec::new(),
            }),
        )
        .await;
        assert!(
            matches!(refused, Err(ApiError::PriceTooSmall { ref currency, .. }) if currency == "sol"),
            "{refused:?}"
        );
        assert_eq!(invoice_rows(&state).await, 0, "nothing was recorded");

        // A token option below 63,485 USDC base units is refused too.
        let refused = create_payment(
            State(state.clone()),
            headers.clone(),
            Json(CreatePaymentBody {
                request: request(
                    vec![CreateOption {
                        currency: "usdc".into(),
                        amount: 63_484,
                    }],
                    0,
                ),
                product_ids: Vec::new(),
            }),
        )
        .await;
        assert!(
            matches!(refused, Err(ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"),
            "{refused:?}"
        );
        assert_eq!(invoice_rows(&state).await, 0, "nothing was recorded");

        let created = create_payment(
            State(state.clone()),
            headers,
            Json(CreatePaymentBody {
                request: request(Vec::new(), 813_401),
                product_ids: Vec::new(),
            }),
        )
        .await
        .expect("the minimum SOL price is accepted");
        assert!(created.0.get("qrPayload").is_some());
        assert_eq!(
            invoice_rows(&state).await,
            1,
            "the valid invoice was recorded"
        );

        // A price above the minimum, with a code that takes it below.
        let connection = state.db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO discount_codes (id, user_id, code, percent_off, created_at) \
                 SELECT 'half', id, 'HALF', 50, 1 FROM users",
                (),
            )
            .await
            .expect("code");
        for (amount, accepted) in [(1_626_801, false), (1_626_802, true)] {
            let before = invoice_rows(&state).await;
            let mut request = request(Vec::new(), amount);
            request.discount_code = Some("HALF".into());
            let answer = create_payment(
                State(state.clone()),
                bearer(&token),
                Json(CreatePaymentBody {
                    request,
                    product_ids: Vec::new(),
                }),
            )
            .await;
            if accepted {
                assert!(answer.is_ok(), "{answer:?}");
            } else {
                assert!(
                    matches!(
                        answer,
                        Err(ApiError::PriceTooSmall {
                            discounted: true,
                            minimum: 813_401,
                            ..
                        })
                    ),
                    "{answer:?}"
                );
            }
            assert_eq!(invoice_rows(&state).await, before + i64::from(accepted));
        }

        let _ = std::fs::remove_file(path);
    }
}
