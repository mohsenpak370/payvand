//! Discount codes a shop owns, with usage limits and percent or fixed amounts.

use axum::extract::{Json, Path, State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::payments::{bad, ApiResult};
use crate::shops::require_own_shop;

use super::rules::{normalize_code, validate_percent};

/// Codes per shop — the same small bound as an account's own list.
const MAX_CODES_PER_SHOP: usize = 20;
/// The largest fixed discount or cap, in the shop currency's base units.
const MAX_DISCOUNT_AMOUNT: u64 = 1_000_000_000_000_000;
/// The largest usage limit a seller may set.
const MAX_USAGE_LIMIT: u32 = 1_000_000;

fn default_kind() -> String {
    "percent".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct ShopDiscountCode {
    pub id: String,
    pub code: String,
    pub kind: String,
    pub percent_off: u32,
    pub amount_off: u64,
    pub max_discount: Option<u64>,
    pub per_customer_limit: Option<u32>,
    pub max_uses: Option<u32>,
    pub used: u32,
}

/// A resolved shop code applied to a cart's price. Fixed amounts and caps stay
/// in the shop's pricing currency; the caller converts them per option.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ResolvedShopDiscount {
    pub code: String,
    pub percent_off: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub amount_off: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_discount: Option<u64>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

#[derive(Debug, Deserialize)]
pub struct UpdateShopDiscountRequest {
    #[serde(default)]
    pub amount_off: Option<u64>,
    #[serde(default)]
    pub max_discount: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateShopDiscountRequest {
    pub code: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub percent_off: Option<u32>,
    #[serde(default)]
    pub amount_off: Option<u64>,
    #[serde(default)]
    pub max_discount: Option<u64>,
    #[serde(default)]
    pub per_customer_limit: Option<u32>,
    #[serde(default)]
    pub max_uses: Option<u32>,
}

/// The signed-in owner's codes for one shop, newest first.
pub async fn list_shop_discounts(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
) -> ApiResult<Json<Vec<ShopDiscountCode>>> {
    let user = auth::require_user(&state.db, &headers).await?;
    require_own_shop(&state.db, &user.id, Some(&shop_id)).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT d.id, d.code, d.kind, d.percent_off, d.amount_off, d.max_discount, \
                    d.per_customer_limit, d.max_uses, \
                    (SELECT COUNT(*) FROM discount_redemptions r WHERE r.discount_id = d.id) \
             FROM discount_codes d \
             WHERE d.shop_id = ?1 AND d.user_id = ?2 \
             ORDER BY d.created_at DESC, d.rowid DESC",
            (shop_id, user.id),
        )
        .await
        .map_err(auth::internal)?;
    let mut codes = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        codes.push(read_code(&row)?);
    }
    Ok(Json(codes))
}

/// Creates a code for one of the signed-in owner's shops.
pub async fn create_shop_discount(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<CreateShopDiscountRequest>,
) -> ApiResult<Json<ShopDiscountCode>> {
    let user = auth::require_user(&state.db, &headers).await?;
    require_own_shop(&state.db, &user.id, Some(&shop_id)).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let code = normalize_code(&request.code)?;

    let kind = request.kind.trim().to_lowercase();
    if kind != "percent" && kind != "fixed" {
        return Err(bad("Choose a percentage discount or a fixed amount."));
    }
    let percent_off = if kind == "percent" {
        validate_percent(request.percent_off.unwrap_or(0))?
    } else {
        0
    };
    let amount_off = if kind == "fixed" {
        let amount = request.amount_off.unwrap_or(0);
        if amount == 0 || amount > MAX_DISCOUNT_AMOUNT {
            return Err(bad("A fixed discount must be greater than 0."));
        }
        amount
    } else {
        0
    };
    let max_discount = validate_optional_amount(request.max_discount, "maximum discount")?;
    let per_customer_limit =
        validate_optional_limit(request.per_customer_limit, "per-customer limit")?;
    let max_uses = validate_optional_limit(request.max_uses, "total usage limit")?;
    if let (Some(per_customer), Some(total)) = (per_customer_limit, max_uses) {
        if per_customer > total {
            return Err(bad(
                "The per-customer usage limit cannot be greater than the total usage limit.",
            ));
        }
    }

    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM discount_codes WHERE shop_id = ?1",
            [shop_id.clone()],
        )
        .await
        .map_err(auth::internal)?;
    let count: i64 = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };
    if count >= MAX_CODES_PER_SHOP as i64 {
        return Err(bad(format!(
            "This shop already has the maximum of {MAX_CODES_PER_SHOP} discount codes."
        )));
    }

    let id = auth::random_id();
    connection
        .execute(
            "INSERT INTO discount_codes \
                (id, user_id, shop_id, code, kind, percent_off, amount_off, max_discount, \
                 per_customer_limit, max_uses, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            libsql::params![
                id.clone(),
                user.id,
                shop_id,
                code.clone(),
                kind.clone(),
                i64::from(percent_off),
                amount_off as i64,
                max_discount.map(|value| value as i64),
                per_customer_limit.map(i64::from),
                max_uses.map(i64::from),
                auth::unix_now(),
            ],
        )
        .await
        .map_err(|error| {
            if auth::is_unique_violation(&error) {
                bad(format!("This shop already has a code called {code}."))
            } else {
                auth::internal(error)
            }
        })?;

    Ok(Json(ShopDiscountCode {
        id,
        code,
        kind,
        percent_off,
        amount_off,
        max_discount,
        per_customer_limit,
        max_uses,
        used: 0,
    }))
}

/// Updates a shop code's fixed amount or percentage cap, used when the shop's
/// pricing currency changes.
pub async fn update_shop_discount(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, discount_id)): Path<(String, String)>,
    Json(request): Json<UpdateShopDiscountRequest>,
) -> ApiResult<Json<ShopDiscountCode>> {
    let user = auth::require_user(&state.db, &headers).await?;
    require_own_shop(&state.db, &user.id, Some(&shop_id)).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    if request.amount_off.is_none() && request.max_discount.is_none() {
        return Err(bad("Choose a discount amount to change."));
    }
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT kind FROM discount_codes WHERE id = ?1 AND shop_id = ?2 AND user_id = ?3",
            (discount_id.clone(), shop_id.clone(), user.id.clone()),
        )
        .await
        .map_err(auth::internal)?;
    let kind: String = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => return Err(bad("That discount code no longer exists.")),
    };
    drop(rows);

    let amount_off = match request.amount_off {
        Some(amount) if kind == "fixed" => {
            validate_optional_amount(Some(amount), "fixed discount")?
        }
        Some(_) => return Err(bad("Only a fixed discount has an amount.")),
        None => None,
    };
    let max_discount = match request.max_discount {
        Some(cap) if kind == "percent" => validate_optional_amount(Some(cap), "maximum discount")?,
        Some(_) => return Err(bad("Only a percentage discount has a maximum discount.")),
        None => None,
    };
    connection
        .execute(
            "UPDATE discount_codes \
             SET amount_off = COALESCE(?1, amount_off), \
                 max_discount = COALESCE(?2, max_discount) \
             WHERE id = ?3 AND shop_id = ?4 AND user_id = ?5",
            libsql::params![
                amount_off.map(|value| value as i64),
                max_discount.map(|value| value as i64),
                discount_id.clone(),
                shop_id.clone(),
                user.id.clone()
            ],
        )
        .await
        .map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT d.id, d.code, d.kind, d.percent_off, d.amount_off, d.max_discount, \
                    d.per_customer_limit, d.max_uses, \
                    (SELECT COUNT(*) FROM discount_redemptions r WHERE r.discount_id = d.id) \
             FROM discount_codes d \
             WHERE d.id = ?1 AND d.shop_id = ?2 AND d.user_id = ?3",
            (discount_id, shop_id, user.id),
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Err(bad("That discount code no longer exists."));
    };
    Ok(Json(read_code(&row)?))
}

/// Deletes one of the signed-in owner's shop codes.
pub async fn delete_shop_discount(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, discount_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = auth::require_user(&state.db, &headers).await?;
    require_own_shop(&state.db, &user.id, Some(&shop_id)).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    connection
        .execute(
            "DELETE FROM discount_redemptions WHERE discount_id = ?1 AND shop_id = ?2",
            (discount_id.clone(), shop_id.clone()),
        )
        .await
        .map_err(auth::internal)?;
    let deleted = connection
        .execute(
            "DELETE FROM discount_codes WHERE id = ?1 AND shop_id = ?2 AND user_id = ?3",
            (discount_id, shop_id, user.id),
        )
        .await
        .map_err(auth::internal)?;
    if deleted == 0 {
        return Err(bad("That discount code no longer exists."));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Resolves a shop's own code, enforcing its total and per-wallet limits.
/// Returns `None` when this shop has no code with that name, so the caller can
/// fall back to the owner's account-wide codes.
pub async fn resolve_shop_discount(
    db: &libsql::Database,
    shop_id: &str,
    raw: &str,
    buyer: Option<&str>,
) -> ApiResult<Option<ResolvedShopDiscount>> {
    let code = normalize_code(raw)?;
    let connection = db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT id, percent_off, amount_off, max_discount, per_customer_limit, max_uses \
             FROM discount_codes WHERE shop_id = ?1 AND code = ?2",
            (shop_id, code.clone()),
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Ok(None);
    };
    let id: String = row.get(0).map_err(auth::internal)?;
    let percent_off = read_u32(&row, 1)?;
    let amount_off = read_u64(&row, 2)?;
    let max_discount = read_optional_u64(&row, 3)?;
    let per_customer_limit = read_optional_u32(&row, 4)?;
    let max_uses = read_optional_u32(&row, 5)?;
    drop(rows);

    if let Some(limit) = max_uses {
        let used = redemption_count(&connection, &id, None).await?;
        if used >= u64::from(limit) {
            return Err(bad("This discount code has reached its usage limit."));
        }
    }
    if let (Some(limit), Some(buyer)) = (
        per_customer_limit,
        buyer.map(str::trim).filter(|value| !value.is_empty()),
    ) {
        let used = redemption_count(&connection, &id, Some(buyer)).await?;
        if used >= u64::from(limit) {
            return Err(bad(
                "This wallet has reached the usage limit for this discount code.",
            ));
        }
    }

    Ok(Some(ResolvedShopDiscount {
        code,
        percent_off,
        amount_off,
        max_discount,
    }))
}

/// Records a settled shop invoice's discount use, once per invoice. Best effort:
/// a failed write never changes a settled payment's answer.
pub async fn record_settled_invoice(db: &libsql::Database, invoice: &str) {
    let recorded = async {
        let connection = db.connect()?;
        let mut rows = connection
            .query(
                "SELECT d.id, d.user_id, d.shop_id, d.code, sp.payer \
                 FROM settled_payments sp \
                 JOIN invoice_meta m ON m.reference = sp.reference AND m.seller = sp.seller \
                 JOIN discount_codes d ON d.code = m.discount_code \
                    AND (d.shop_id = m.shop_id \
                         OR (d.shop_id IS NULL AND d.user_id = m.seller_user)) \
                 WHERE sp.invoice = ?1 AND m.shop_id IS NOT NULL AND m.discount_code <> '' \
                 ORDER BY (d.shop_id IS NULL) ASC, sp.settled_at DESC LIMIT 1",
                [invoice.to_string()],
            )
            .await?;
        let Some(row) = rows.next().await? else {
            return Ok::<(), libsql::Error>(());
        };
        let discount_id: String = row.get(0)?;
        let user_id: String = row.get(1)?;
        let shop_id: Option<String> = row.get(2)?;
        let code: String = row.get(3)?;
        let buyer: String = row.get(4)?;
        drop(rows);
        connection
            .execute(
                "INSERT OR IGNORE INTO discount_redemptions \
                    (id, discount_id, user_id, shop_id, code, buyer, invoice, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                (
                    auth::random_id(),
                    discount_id,
                    user_id,
                    shop_id,
                    code,
                    buyer,
                    invoice.to_string(),
                    auth::unix_now(),
                ),
            )
            .await?;
        Ok(())
    }
    .await;
    if let Err(error) = recorded {
        tracing::info!(%error, "shop discount use was not recorded");
    }
}

async fn redemption_count(
    connection: &libsql::Connection,
    discount_id: &str,
    buyer: Option<&str>,
) -> ApiResult<u64> {
    let mut rows = match buyer {
        Some(buyer) => {
            connection
                .query(
                    "SELECT COUNT(*) FROM discount_redemptions \
                     WHERE discount_id = ?1 AND buyer = ?2",
                    (discount_id.to_string(), buyer.to_string()),
                )
                .await
        }
        None => {
            connection
                .query(
                    "SELECT COUNT(*) FROM discount_redemptions WHERE discount_id = ?1",
                    [discount_id.to_string()],
                )
                .await
        }
    }
    .map_err(auth::internal)?;
    let count: i64 = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };
    Ok(count.max(0) as u64)
}

pub(crate) fn validate_optional_amount(value: Option<u64>, label: &str) -> ApiResult<Option<u64>> {
    match value {
        None => Ok(None),
        Some(0) => Err(bad(format!("The {label} must be greater than 0."))),
        Some(amount) if amount > MAX_DISCOUNT_AMOUNT => {
            Err(bad(format!("The {label} is too large.")))
        }
        Some(amount) => Ok(Some(amount)),
    }
}

fn validate_optional_limit(value: Option<u32>, label: &str) -> ApiResult<Option<u32>> {
    match value {
        None => Ok(None),
        Some(0) => Err(bad(format!("The {label} must be at least 1."))),
        Some(limit) if limit > MAX_USAGE_LIMIT => Err(bad(format!("The {label} is too large."))),
        Some(limit) => Ok(Some(limit)),
    }
}

fn read_code(row: &libsql::Row) -> ApiResult<ShopDiscountCode> {
    Ok(ShopDiscountCode {
        id: row.get(0).map_err(auth::internal)?,
        code: row.get(1).map_err(auth::internal)?,
        kind: row.get(2).map_err(auth::internal)?,
        percent_off: read_u32(row, 3)?,
        amount_off: read_u64(row, 4)?,
        max_discount: read_optional_u64(row, 5)?,
        per_customer_limit: read_optional_u32(row, 6)?,
        max_uses: read_optional_u32(row, 7)?,
        used: u32::try_from(row.get::<i64>(8).map_err(auth::internal)?).unwrap_or(u32::MAX),
    })
}

fn read_u32(row: &libsql::Row, index: i32) -> ApiResult<u32> {
    let raw: i64 = row.get(index).map_err(auth::internal)?;
    u32::try_from(raw).map_err(|_| {
        crate::payments::ApiError::Internal("stored discount value out of range".into())
    })
}

fn read_u64(row: &libsql::Row, index: i32) -> ApiResult<u64> {
    let raw: i64 = row.get(index).map_err(auth::internal)?;
    u64::try_from(raw).map_err(|_| {
        crate::payments::ApiError::Internal("stored discount amount out of range".into())
    })
}

fn read_optional_u32(row: &libsql::Row, index: i32) -> ApiResult<Option<u32>> {
    let raw: Option<i64> = row.get(index).map_err(auth::internal)?;
    raw.map(|value| {
        u32::try_from(value).map_err(|_| {
            crate::payments::ApiError::Internal("stored discount limit out of range".into())
        })
    })
    .transpose()
}

fn read_optional_u64(row: &libsql::Row, index: i32) -> ApiResult<Option<u64>> {
    let raw: Option<i64> = row.get(index).map_err(auth::internal)?;
    raw.map(|value| {
        u64::try_from(value).map_err(|_| {
            crate::payments::ApiError::Internal("stored discount cap out of range".into())
        })
    })
    .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payments::ApiError;
    use axum::http::HeaderMap;

    async fn test_db() -> std::sync::Arc<libsql::Database> {
        let path = std::env::temp_dir().join(format!(
            "payvand-shop-discount-test-{}.db",
            auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        std::sync::Arc::new(db)
    }

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}").parse().expect("header"),
        );
        headers
    }

    async fn add_owner(db: &libsql::Database, id: &str, wallet: &str) -> String {
        let connection = db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO users (id, email, password_hash, wallet, created_at) \
                 VALUES (?1, ?2, 'unused-in-tests', ?3, 0)",
                (id, format!("{id}@example.com"), wallet),
            )
            .await
            .expect("user");
        connection
            .execute(
                "INSERT INTO shops (id, user_id, name, created_at) \
                 VALUES ('shop-1', ?1, 'Cafe', 0)",
                [id],
            )
            .await
            .expect("shop");
        drop(connection);
        crate::subscription::activate_for_tests(db, id).await;
        let connection = db.connect().expect("connection");
        auth::issue_session(&connection, id).await.expect("session")
    }

    #[tokio::test]
    async fn creates_lists_and_deletes_a_shop_code() {
        let db = test_db().await;
        let token = add_owner(&db, "owner-1", "OwnerWallet").await;
        let state = crate::AppState { db: db.clone() };
        let created = create_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path("shop-1".into()),
            Json(CreateShopDiscountRequest {
                code: " save10 ".into(),
                kind: "percent".into(),
                percent_off: Some(10),
                amount_off: None,
                max_discount: Some(100_000_000),
                per_customer_limit: Some(2),
                max_uses: Some(10),
            }),
        )
        .await
        .expect("created")
        .0;
        assert_eq!(created.code, "SAVE10");
        assert_eq!(created.percent_off, 10);
        assert_eq!(created.amount_off, 0);
        assert_eq!(created.max_discount, Some(100_000_000));
        assert_eq!(created.per_customer_limit, Some(2));
        assert_eq!(created.max_uses, Some(10));
        assert_eq!(created.used, 0);

        let listed =
            list_shop_discounts(State(state.clone()), bearer(&token), Path("shop-1".into()))
                .await
                .expect("listed")
                .0;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.id);

        let fixed = create_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path("shop-1".into()),
            Json(CreateShopDiscountRequest {
                code: "FIVE".into(),
                kind: "fixed".into(),
                percent_off: None,
                amount_off: Some(5_000_000),
                max_discount: None,
                per_customer_limit: None,
                max_uses: None,
            }),
        )
        .await
        .expect("fixed")
        .0;
        assert_eq!(fixed.kind, "fixed");
        assert_eq!(fixed.amount_off, 5_000_000);
        assert_eq!(fixed.percent_off, 0);

        // Invalid limits and amounts are refused.
        assert!(create_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path("shop-1".into()),
            Json(CreateShopDiscountRequest {
                code: "BADLIMIT".into(),
                kind: "percent".into(),
                percent_off: Some(10),
                amount_off: None,
                max_discount: None,
                per_customer_limit: Some(5),
                max_uses: Some(2),
            }),
        )
        .await
        .is_err());
        assert!(create_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path("shop-1".into()),
            Json(CreateShopDiscountRequest {
                code: "ZERO".into(),
                kind: "fixed".into(),
                percent_off: None,
                amount_off: Some(0),
                max_discount: None,
                per_customer_limit: None,
                max_uses: None,
            }),
        )
        .await
        .is_err());

        let _ = delete_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path(("shop-1".into(), fixed.id.clone())),
        )
        .await
        .expect("deleted");
        let remaining = list_shop_discounts(State(state), bearer(&token), Path("shop-1".into()))
            .await
            .expect("listed")
            .0;
        assert_eq!(remaining.len(), 1);
    }

    #[tokio::test]
    async fn enforces_total_and_per_customer_limits_from_settled_invoices() {
        let db = test_db().await;
        let _token = add_owner(&db, "owner-1", "OwnerWallet").await;
        db.connect()
            .expect("connection")
            .execute(
                "INSERT INTO discount_codes \
                    (id, user_id, shop_id, code, kind, percent_off, amount_off, \
                     max_discount, per_customer_limit, max_uses, created_at) \
                 VALUES ('d1', 'owner-1', 'shop-1', 'SAVE10', 'percent', 10, 0, \
                         50_000_000, 1, 2, 0)",
                (),
            )
            .await
            .expect("discount");

        let first = resolve_shop_discount(&db, "shop-1", "save10", Some("BuyerA"))
            .await
            .expect("resolved")
            .expect("some");
        assert_eq!(first.percent_off, 10);
        assert_eq!(first.max_discount, Some(50_000_000));

        let settle = |invoice: &'static str, buyer: &'static str| {
            let db = db.clone();
            async move {
                let connection = db.connect().expect("connection");
                let reference = format!("ref-{invoice}");
                // The full-price invoice row has its own address; the payer
                // settled the discounted address derived from the same seller
                // and reference.
                connection
                    .execute(
                        "INSERT INTO invoice_meta \
                            (id, seller, reference, shop_id, discount_code, name, description, created_at) \
                         VALUES (?1, 'OwnerWallet', ?2, 'shop-1', 'SAVE10', '', '', 0)",
                        (format!("full-{invoice}"), reference.clone()),
                    )
                    .await
                    .expect("invoice");
                connection
                    .execute(
                        "INSERT INTO settled_payments \
                            (invoice, endpoint, seller, reference, mint, amount, memo, payer, created_at, settled_at) \
                         VALUES (?1, 'https://api.devnet.solana.com', 'OwnerWallet', ?2, '', 1000, '', ?3, 0, 0)",
                        (invoice, reference, buyer),
                    )
                    .await
                    .expect("settlement");
                record_settled_invoice(&db, invoice).await;
            }
        };

        settle("invoice-1", "BuyerA").await;
        // The same wallet has spent its one use; another wallet can still use it.
        assert!(
            resolve_shop_discount(&db, "shop-1", "SAVE10", Some("BuyerA"))
                .await
                .is_err()
        );
        assert!(
            resolve_shop_discount(&db, "shop-1", "SAVE10", Some("BuyerB"))
                .await
                .is_ok()
        );

        // Recording the same settlement again is not a second use.
        record_settled_invoice(&db, "invoice-1").await;
        assert!(
            resolve_shop_discount(&db, "shop-1", "SAVE10", Some("BuyerB"))
                .await
                .is_ok()
        );

        settle("invoice-2", "BuyerB").await;
        // Total uses are reached, so even a new wallet is refused.
        let refused = resolve_shop_discount(&db, "shop-1", "SAVE10", Some("BuyerC")).await;
        assert!(
            matches!(&refused, Err(ApiError::BadRequest(message)) if message.contains("usage limit")),
            "total usage limit must stop a new buyer"
        );
    }

    #[tokio::test]
    async fn cart_quote_uses_the_shops_own_fixed_code() {
        let db = test_db().await;
        let token = add_owner(&db, "owner-1", "OwnerWallet").await;
        let connection = db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO products (id, user_id, shop_id, name, price_lamports, created_at) \
                 VALUES ('p1', 'owner-1', 'shop-1', 'Coffee', 20_000_000, 0)",
                (),
            )
            .await
            .expect("product");
        connection
            .execute(
                "INSERT INTO product_variants \
                    (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
                 VALUES ('v1', 'owner-1', 'shop-1', 'p1', 'Default', 20_000_000, 0)",
                (),
            )
            .await
            .expect("variant");
        let state = crate::AppState { db: db.clone() };
        let _ = create_shop_discount(
            State(state.clone()),
            bearer(&token),
            Path("shop-1".into()),
            Json(CreateShopDiscountRequest {
                code: "FIVE".into(),
                kind: "fixed".into(),
                percent_off: None,
                amount_off: Some(5_000_000),
                max_discount: None,
                per_customer_limit: Some(1),
                max_uses: None,
            }),
        )
        .await
        .expect("code");
        let quoted = crate::shops::shop_quote(
            State(state),
            Path("shop-1".into()),
            Json(crate::shops::ShopQuoteRequest {
                items: vec![crate::shops::ShopInvoiceItem {
                    variant_id: "v1".into(),
                    quantity: 1,
                }],
                discount_code: Some("five".into()),
                buyer: Some("BuyerA".into()),
            }),
        )
        .await
        .expect("quote")
        .0;
        let discount = quoted.discount.expect("discount");
        assert_eq!(discount.percent_off, 0);
        assert_eq!(discount.amount_off, 5_000_000);
        assert_eq!(quoted.options[0].total, 15_000_000);
    }
}
