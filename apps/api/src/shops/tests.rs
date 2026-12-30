//! The routes end to end, against a migrated temporary database.

use super::*;
use crate::auth::{random_id, SignupRequest};
use axum::extract::{
    Json as JsonExtractor, Path, Query as QueryExtractor, State as StateExtractor,
};
use axum::http::HeaderMap;

/// The page a request with no query names: the newest rows, from the start.
fn no_page() -> crate::wallet::FeedQuery {
    crate::wallet::FeedQuery {
        scan: None,
        limit: None,
        offset: None,
    }
}

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header value"),
    );
    headers
}

async fn test_state() -> (crate::AppState, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("payvand-shop-test-{}.db", random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    crate::config::seed_test_config();
    (
        crate::AppState {
            db: std::sync::Arc::new(db),
        },
        path,
    )
}

async fn signup(state: &crate::AppState, email: &str) -> String {
    signup_with_id(state, email).await.0
}

/// The token and the account id: a shop mutation needs a subscription, and
/// that is keyed by the account.
async fn signup_with_id(state: &crate::AppState, email: &str) -> (String, String) {
    let token = crate::auth::signup(
        StateExtractor(state.clone()),
        JsonExtractor(SignupRequest {
            email: email.to_string(),
            password: "correct horse battery staple".into(),
        }),
    )
    .await
    .expect("signup")
    .0
    .token;
    let connection = state.db.connect().expect("connection");
    let mut rows = connection
        .query("SELECT id FROM users WHERE email = ?1", [email.to_string()])
        .await
        .expect("user read");
    let id: String = rows
        .next()
        .await
        .expect("row")
        .expect("user")
        .get(0)
        .expect("id");
    (token, id)
}

fn product(name: &str, price_lamports: u64) -> SaveProductRequest {
    SaveProductRequest {
        name: name.to_string(),
        details: String::new(),
        category: String::new(),
        price_lamports: Some(price_lamports),
        sold_out: None,
        image_url: None,
        options_enabled: None,
    }
}

#[tokio::test]
async fn keeps_several_shops_per_account_apart() {
    let (state, path) = test_state().await;
    let (mine_token, mine_id) = signup_with_id(&state, "seller@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &mine_id).await;
    let mine = bearer(&mine_token);
    let theirs = bearer(&signup(&state, "other@example.com").await);

    let anonymous = list(StateExtractor(state.clone()), HeaderMap::new()).await;
    assert!(matches!(
        anonymous,
        Err(crate::payments::ApiError::Unauthorized)
    ));

    // No shops yet: an empty list, not an error.
    let empty = list(StateExtractor(state.clone()), mine.clone())
        .await
        .expect("read")
        .0;
    assert!(empty.is_empty());

    // Without a paid period the other account cannot open one, while the
    // subscribed seller can.
    let unsubscribed = create(
        StateExtractor(state.clone()),
        theirs.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await;

    assert!(matches!(
        unsubscribed,
        Err(crate::payments::ApiError::Forbidden(_))
    ));

    let cafe = create(
        StateExtractor(state.clone()),
        mine.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: "Flat whites".into(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("created")
    .0;
    assert_eq!(cafe.name, "Corner Shop");
    assert_eq!(cafe.currency, "sol");

    let bakery = create(
        StateExtractor(state.clone()),
        mine.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Bakery".into(),
            description: String::new(),
            currency: Some("eurc".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("second shop")
    .0;

    // Each shop keeps its own catalogue.
    let coffee = create_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(cafe.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    assert_eq!(coffee.shop_id, cafe.id);

    let croissant = create_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(bakery.id.clone()),
        JsonExtractor(SaveProductRequest {
            category: "Pastry".into(),
            ..product("Croissant", 8_000_000)
        }),
    )
    .await
    .expect("bakery product")
    .0;
    assert_eq!(croissant.category, "Pastry");

    // The category is a heading, not a label: editing a product moves it.
    let moved = update_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path((bakery.id.clone(), croissant.id.clone())),
        JsonExtractor(SaveProductRequest {
            category: "Bread".into(),
            ..product("Croissant", 8_000_000)
        }),
    )
    .await
    .expect("re-categorised")
    .0;
    assert_eq!(moved.category, "Bread");

    let shops = list(StateExtractor(state.clone()), mine.clone())
        .await
        .expect("read")
        .0;
    assert_eq!(shops.len(), 2);
    let cafe_row = shops.iter().find(|shop| shop.id == cafe.id).expect("cafe");
    assert_eq!(cafe_row.products.len(), 1);
    assert_eq!(cafe_row.products[0].name, "Flat white");

    // Renaming one shop leaves the other alone.
    let _ = update(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(cafe.id.clone()),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop & Café".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("renamed");
    let cafe_row = get(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(cafe.id.clone()),
    )
    .await
    .expect("open")
    .0;
    assert_eq!(cafe_row.name, "Corner Shop & Café");
    assert_eq!(cafe_row.products.len(), 1);
    // The rename kept the currency, and the bakery kept the euro it was
    // opened with.
    assert_eq!(cafe_row.currency, "sol");
    let bakery_row = shops
        .iter()
        .find(|shop| shop.id == bakery.id)
        .expect("bakery");
    assert_eq!(bakery_row.currency, "eurc");

    // Another account sees no shops and cannot touch this one.
    let their_shops = list(StateExtractor(state.clone()), theirs.clone())
        .await
        .expect("read")
        .0;
    assert!(their_shops.is_empty());
    assert!(get(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path(cafe.id.clone())
    )
    .await
    .is_err());
    assert!(create_product(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path(cafe.id.clone()),
        JsonExtractor(product("Free coffee", 1)),
    )
    .await
    .is_err());

    // A product of one shop cannot be edited through another.
    assert!(update_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path((bakery.id.clone(), coffee.id.clone())),
        JsonExtractor(product("Flat white", 15_000_000)),
    )
    .await
    .is_err());

    let edited = update_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path((cafe.id.clone(), coffee.id.clone())),
        JsonExtractor(product("Flat white (large)", 15_000_000)),
    )
    .await
    .expect("edited")
    .0;
    assert_eq!(edited.price_lamports, 15_000_000);
    assert_eq!(edited.created_at_unix, coffee.created_at_unix);

    let _ = delete_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path((cafe.id.clone(), coffee.id.clone())),
    )
    .await
    .expect("deleted");
    let after = get(StateExtractor(state.clone()), mine, Path(cafe.id))
        .await
        .expect("read")
        .0;
    assert!(after.products.is_empty());

    let _ = std::fs::remove_file(path);
}

/// A shop id from a request outside this module — an invoice made on a shop's
/// page, or that shop's payments — is only ever the caller's own shop.
#[tokio::test]
async fn only_the_owner_can_file_payments_under_a_shop_or_read_them() {
    let (state, path) = test_state().await;
    let (mine_token, mine_id) = signup_with_id(&state, "seller@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &mine_id).await;
    let (theirs_token, theirs_id) = signup_with_id(&state, "other@example.com").await;

    let cafe = create(
        StateExtractor(state.clone()),
        bearer(&mine_token),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("created")
    .0;

    assert_eq!(
        require_own_shop(&state.db, &mine_id, Some(&cafe.id))
            .await
            .expect("own shop"),
        Some(cafe.id.clone())
    );
    assert_eq!(
        require_own_shop(&state.db, &mine_id, Some("  "))
            .await
            .expect("no shop"),
        None,
        "a blank id is no shop, not an error"
    );
    assert!(matches!(
        require_own_shop(&state.db, &theirs_id, Some(&cafe.id)).await,
        Err(crate::payments::ApiError::BadRequest(_))
    ));

    // Another account asking for this shop's payments is refused before
    // anything is read, wallet or not.
    let foreign = crate::wallet::shop_transactions(
        StateExtractor(state.clone()),
        bearer(&theirs_token),
        Path(cafe.id.clone()),
        QueryExtractor(no_page()),
    )
    .await;
    assert!(matches!(
        foreign,
        Err(crate::payments::ApiError::BadRequest(_))
    ));
    let anonymous = crate::wallet::shop_transactions(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        Path(cafe.id.clone()),
        QueryExtractor(no_page()),
    )
    .await;
    assert!(matches!(
        anonymous,
        Err(crate::payments::ApiError::Unauthorized)
    ));

    let _ = std::fs::remove_file(path);
}

/// A product is sold in variants. The first is the default and carries the
/// product's price; one added without a price follows it, wherever the default
/// goes; and the default can be moved to a variant that has a price of its own.
#[tokio::test]
async fn variants_follow_the_default_and_the_default_can_move() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "variants@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    let product = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    assert_eq!(product.price_lamports, 12_000_000);
    assert_eq!(
        product.variants.len(),
        1,
        "a product starts with one variant"
    );
    assert!(product.variants[0].is_default, "the first is the default");
    assert_eq!(
        Some(product.variants[0].id.clone()),
        product.default_variant_id
    );

    let add = |name: String, price: Option<u64>| {
        let state = state.clone();
        let seller = seller.clone();
        let shop_id = shop.id.clone();
        let product_id = product.id.clone();
        async move {
            create_variant(
                StateExtractor(state),
                seller,
                Path((shop_id, product_id)),
                JsonExtractor(SaveVariantRequest {
                    name,
                    price_lamports: price,
                }),
            )
            .await
            .expect("variant")
            .0
        }
    };

    let with_large = add("Large".into(), Some(18_000_000)).await;
    let large = with_large
        .variants
        .iter()
        .find(|v| v.name == "Large")
        .expect("large");
    assert_eq!(large.resolved_price_lamports, 18_000_000);
    assert!(!large.is_default);

    // No price of its own: it charges whatever the default does.
    let with_oat = add("Oat".into(), None).await;
    let oat = with_oat
        .variants
        .iter()
        .find(|v| v.name == "Oat")
        .expect("oat");
    assert_eq!(oat.price_lamports, None, "the field is left empty");
    assert_eq!(
        oat.resolved_price_lamports, 12_000_000,
        "it follows the default"
    );

    // Raising the default carries the inheriting variant, and leaves the one
    // with its own price alone.
    let raised = update_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone())),
        JsonExtractor(SaveProductRequest {
            name: "Flat white".into(),
            details: String::new(),
            category: String::new(),
            price_lamports: Some(15_000_000),
            sold_out: None,
            image_url: None,
            options_enabled: None,
        }),
    )
    .await
    .expect("repriced")
    .0;
    assert_eq!(raised.price_lamports, 15_000_000);
    let oat = raised
        .variants
        .iter()
        .find(|v| v.name == "Oat")
        .expect("oat");
    assert_eq!(oat.resolved_price_lamports, 15_000_000);
    let large = raised
        .variants
        .iter()
        .find(|v| v.name == "Large")
        .expect("large");
    assert_eq!(large.resolved_price_lamports, 18_000_000);

    // A variant with no price cannot become the default: it has nothing of its
    // own to start from.
    let refused = set_default_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone(), oat.id.clone())),
    )
    .await;
    assert!(refused.is_err());

    // The priced one can, and the product is priced at it from then on.
    let moved = set_default_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone(), large.id.clone())),
    )
    .await
    .expect("default moved")
    .0;
    assert_eq!(moved.price_lamports, 18_000_000);
    assert_eq!(moved.default_variant_id, Some(large.id.clone()));
    let oat = moved
        .variants
        .iter()
        .find(|v| v.name == "Oat")
        .expect("oat");
    assert_eq!(
        oat.resolved_price_lamports, 18_000_000,
        "it follows the new default"
    );

    // The menu lists each variant at what it charges, and the product at the
    // default's price.
    let opened = list(StateExtractor(state.clone()), seller.clone())
        .await
        .expect("read")
        .0;
    let listed = &opened[0].products[0];
    assert_eq!(listed.price_lamports, 18_000_000);
    assert_eq!(listed.variants.len(), 3);

    // The single product route answers the same shape.
    let opened = get_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone())),
    )
    .await
    .expect("product")
    .0;
    assert_eq!(opened.variants.len(), 3);

    // Deleting the default promotes the earliest remaining variant.
    let after = delete_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone(), large.id.clone())),
    )
    .await
    .expect("deleted")
    .0;
    assert_eq!(after.variants.len(), 2);
    assert_eq!(
        after.default_variant_id,
        Some(product.variants[0].id.clone())
    );
    // The first variant's own price is the one the product was raised to.
    assert_eq!(after.price_lamports, 15_000_000);

    // ...and a product never loses its last variant.
    let first = after.default_variant_id.clone().expect("default");
    let _ = delete_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone(), oat.id.clone())),
    )
    .await
    .expect("deleted");
    let last = delete_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), product.id.clone(), first)),
    )
    .await;
    assert!(last.is_err(), "a product needs at least one variant");

    let _ = std::fs::remove_file(path);
}

/// Options can be turned on and off. Turning them off keeps the default
/// variant and its price and removes the others; adding an option turns them
/// on again.
#[tokio::test]
async fn turning_options_off_keeps_only_the_default_variant() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "options@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    let item = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    assert!(!item.options_enabled, "a new product is one plain item");

    // Options can be turned on before there is a second option.
    let turned_on = update_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), item.id.clone())),
        JsonExtractor(SaveProductRequest {
            options_enabled: Some(true),
            ..product("Flat white", 12_000_000)
        }),
    )
    .await
    .expect("options on")
    .0;
    assert!(turned_on.options_enabled);
    assert_eq!(turned_on.variants.len(), 1);

    // A product can be created with options already on.
    let created_on = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveProductRequest {
            options_enabled: Some(true),
            ..product("Latte", 9_000_000)
        }),
    )
    .await
    .expect("product with options")
    .0;
    assert!(created_on.options_enabled);
    assert_eq!(created_on.variants.len(), 1);

    // Adding an option turns options on.
    let with_option = create_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), item.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Large".into(),
            price_lamports: Some(18_000_000),
        }),
    )
    .await
    .expect("option")
    .0;
    assert!(with_option.options_enabled);
    assert_eq!(with_option.variants.len(), 2);

    // Turning options off keeps the default variant and its price.
    let plain = update_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), item.id.clone())),
        JsonExtractor(SaveProductRequest {
            options_enabled: Some(false),
            ..product("Flat white", 12_000_000)
        }),
    )
    .await
    .expect("options off")
    .0;
    assert!(!plain.options_enabled);
    assert_eq!(plain.variants.len(), 1);
    assert!(plain.variants[0].is_default);
    assert_eq!(plain.price_lamports, 12_000_000);

    let _ = std::fs::remove_file(path);
}

/// Another account cannot read or write this shop's variants.
#[tokio::test]
async fn another_account_cannot_touch_a_products_variants() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "mine@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let mine = bearer(&token);
    let theirs = bearer(&signup(&state, "theirs@example.com").await);

    let shop = create(
        StateExtractor(state.clone()),
        mine.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let product = create_product(
        StateExtractor(state.clone()),
        mine,
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    let variant = product.variants[0].id.clone();

    assert!(get_product(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path((shop.id.clone(), product.id.clone())),
    )
    .await
    .is_err());
    assert!(create_variant(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path((shop.id.clone(), product.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Free".into(),
            price_lamports: None,
        }),
    )
    .await
    .is_err());
    assert!(update_variant(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path((shop.id.clone(), product.id.clone(), variant.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Free".into(),
            price_lamports: Some(1),
        }),
    )
    .await
    .is_err());
    assert!(delete_variant(
        StateExtractor(state.clone()),
        theirs.clone(),
        Path((shop.id.clone(), product.id.clone(), variant.clone())),
    )
    .await
    .is_err());
    assert!(set_default_variant(
        StateExtractor(state.clone()),
        theirs,
        Path((shop.id, product.id, variant)),
    )
    .await
    .is_err());

    let _ = std::fs::remove_file(path);
}

/// A buyer with the shop's code reads the menu and prices an order from it.
/// Nothing in their request decides a price: a variant that is not on this
/// shop's menu, or an unknown id, is refused rather than guessed.
#[tokio::test]
async fn a_buyer_prices_an_invoice_from_the_public_menu() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "public@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    // The buyer is paid through the owner's linked wallet. The connection is
    // closed before the next write: one held open blocks the others.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (
                    "So11111111111111111111111111111111111111112".to_string(),
                    id.clone(),
                ),
            )
            .await
            .expect("wallet");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: "Coffee and pastry".into(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let flat_white = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    let after_large = create_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), flat_white.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Large".into(),
            price_lamports: Some(18_000_000),
        }),
    )
    .await
    .expect("variant")
    .0;
    let large = after_large
        .variants
        .iter()
        .find(|variant| variant.name == "Large")
        .expect("large")
        .id
        .clone();
    let oat = after_large
        .variants
        .iter()
        .find(|variant| variant.name == "Default")
        .expect("default")
        .id
        .clone();

    // Anyone with the code reads the menu; no header is sent.
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert_eq!(opened.name, "Corner Shop");
    assert_eq!(opened.description, "Coffee and pastry");
    assert_eq!(opened.products.len(), 1);
    assert_eq!(opened.products[0].variants.len(), 2);

    let invoice_for = |items: Vec<ShopInvoiceItem>| {
        let state = state.clone();
        let shop_id = shop.id.clone();
        async move {
            shop_invoice(
                StateExtractor(state),
                Path(shop_id),
                JsonExtractor(ShopInvoiceRequest {
                    items,
                    cluster: "devnet".into(),
                    endpoint: None,
                    discount_code: None,
                    buyer: None,
                }),
            )
            .await
        }
    };

    let paid = invoice_for(vec![
        ShopInvoiceItem {
            variant_id: large.clone(),
            quantity: 2,
        },
        ShopInvoiceItem {
            variant_id: oat.clone(),
            quantity: 1,
        },
    ])
    .await
    .expect("invoice")
    .0;
    let payment = &paid["payment"];
    // 2 × 18 + 1 × 12, priced from the shop's rows rather than the request.
    assert_eq!(payment["amount_lamports"], 48_000_000);
    assert_eq!(
        payment["seller"],
        "So11111111111111111111111111111111111111112"
    );
    let items = payment["items"].as_array().expect("items");
    assert_eq!(items[0]["name"], "Flat white · Large");
    assert_eq!(items[0]["amount_lamports"], 18_000_000);
    assert_eq!(items[1]["name"], "Flat white · Default");
    assert_eq!(items[1]["amount_lamports"], 12_000_000);
    assert!(paid["qrPayload"].is_string());

    // The invoice is filed under the shop, so it shows on the shop's page.
    {
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT COUNT(*) FROM invoice_meta WHERE shop_id = ?1",
                [shop.id.clone()],
            )
            .await
            .expect("count");
        let count: i64 = rows
            .next()
            .await
            .expect("row")
            .expect("count")
            .get(0)
            .expect("n");
        assert_eq!(count, 1);
    }

    // The longest texts a shop can save, in letters of two and four bytes,
    // must never stop its customers from paying.
    for letter in ["گ", "🍰"] {
        let description = letter.repeat(MAX_SHOP_DESCRIPTION_LEN);
        let _ = update(
            StateExtractor(state.clone()),
            seller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(SaveShopRequest {
                name: letter.repeat(MAX_SHOP_NAME_LEN),
                description: description.clone(),
                currency: None,
                image_url: None,
                accepted_currencies: None,
            }),
        )
        .await
        .expect("a full-length shop saves");
        let paid = invoice_for(vec![ShopInvoiceItem {
            variant_id: oat.clone(),
            quantity: 1,
        }])
        .await
        .expect("a full-length shop still takes payments")
        .0;
        assert_eq!(paid["payment"]["description"], description);
        let memo = paid["payment"]["memo"].as_str().expect("memo");
        assert!(memo.len() <= crate::payments::MAX_MEMO_LEN);
    }

    // A variant id from somewhere else is refused, as is an empty order.
    assert!(invoice_for(vec![ShopInvoiceItem {
        variant_id: "not-a-variant".into(),
        quantity: 1,
    }])
    .await
    .is_err());
    assert!(invoice_for(Vec::new()).await.is_err());
    assert!(invoice_for(vec![ShopInvoiceItem {
        variant_id: large,
        quantity: 0,
    }])
    .await
    .is_err());

    // A shop whose owner never linked a wallet cannot take a payment.
    let (other_token, other_id) = signup_with_id(&state, "nowallet@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &other_id).await;
    let other = create(
        StateExtractor(state.clone()),
        bearer(&other_token),
        JsonExtractor(SaveShopRequest {
            name: "No Wallet".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let their_product = create_product(
        StateExtractor(state.clone()),
        bearer(&other_token),
        Path(other.id.clone()),
        JsonExtractor(product("Tea", 5_000_000)),
    )
    .await
    .expect("product")
    .0;
    let refused = shop_invoice(
        StateExtractor(state.clone()),
        Path(other.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: their_product.variants[0].id.clone(),
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await;
    assert!(refused.is_err());

    let _ = std::fs::remove_file(path);
}

/// A sold-out product is still on the menu with the flag, refused by the
/// invoice, and a later text-only edit does not quietly put it back on sale.
#[tokio::test]
async fn a_sold_out_product_stays_on_the_menu_but_cannot_be_paid_for() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "soldout@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (
                    "So11111111111111111111111111111111111111112".to_string(),
                    id.clone(),
                ),
            )
            .await
            .expect("wallet");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Bakery".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let bread = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Bread", 3_000_000)),
    )
    .await
    .expect("product")
    .0;
    let variant_id = bread.variants[0].id.clone();

    let edit = |sold_out: Option<bool>, name: &'static str| {
        let state = state.clone();
        let seller = seller.clone();
        let shop_id = shop.id.clone();
        let product_id = bread.id.clone();
        async move {
            update_product(
                StateExtractor(state),
                seller,
                Path((shop_id, product_id)),
                JsonExtractor(SaveProductRequest {
                    name: name.to_string(),
                    details: String::new(),
                    category: String::new(),
                    price_lamports: None,
                    sold_out,
                    image_url: None,
                    options_enabled: None,
                }),
            )
            .await
        }
    };

    let marked = edit(Some(true), "Bread").await.expect("mark sold out").0;
    assert!(marked.sold_out);
    assert_eq!(marked.price_lamports, 3_000_000);

    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert!(opened.products[0].sold_out);
    assert_eq!(opened.products[0].price_lamports, 3_000_000);

    // A client that does not know about the flag must not lift it.
    let renamed = edit(None, "Sourdough").await.expect("rename").0;
    assert!(renamed.sold_out);
    assert_eq!(renamed.name, "Sourdough");

    let refused = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: variant_id.clone(),
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await;
    match refused {
        Err(crate::payments::ApiError::BadRequest(message)) => {
            assert_eq!(message, "One of the items just sold out.")
        }
        other => panic!("expected the sold-out refusal, got {other:?}"),
    }

    // Same line, back on sale: the shop can take the order again.
    let _ = edit(Some(false), "Sourdough").await.expect("unmark");
    let _ = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id,
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("invoice");

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn renaming_and_deleting_a_category_updates_every_product() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "categories@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Bakery".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let with_category = |name: &'static str, category: &'static str| SaveProductRequest {
        category: category.into(),
        ..product(name, 2_000_000)
    };
    for (name, category) in [
        ("Croissant", "Pastry"),
        ("Baguette", "Pastry"),
        ("Tea", "Drinks"),
    ] {
        let _ = create_product(
            StateExtractor(state.clone()),
            seller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(with_category(name, category)),
        )
        .await
        .expect("product");
    }

    // Renaming moves every product under the heading and the heading itself.
    let renamed = rename_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Pastry".into())),
        JsonExtractor(CategoryRequest {
            name: "Bread".into(),
        }),
    )
    .await
    .expect("rename")
    .0;
    assert!(renamed.categories.contains(&"Bread".to_string()));
    assert!(!renamed.categories.contains(&"Pastry".to_string()));
    let opened = get(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("open")
    .0;
    let category_of = |name: &str| {
        opened
            .products
            .iter()
            .find(|p| p.name == name)
            .expect("product")
            .category
            .clone()
    };
    assert_eq!(category_of("Croissant"), "Bread");
    assert_eq!(category_of("Baguette"), "Bread");
    assert_eq!(category_of("Tea"), "Drinks");

    // Renaming onto an existing heading merges the two groups.
    let merged = rename_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Drinks".into())),
        JsonExtractor(CategoryRequest {
            name: "Bread".into(),
        }),
    )
    .await
    .expect("merge")
    .0;
    assert_eq!(merged.categories, vec!["Bread".to_string()]);
    let opened = get(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("open")
    .0;
    assert!(opened.products.iter().all(|p| p.category == "Bread"));

    // A blank new name is refused.
    let blank = rename_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Bread".into())),
        JsonExtractor(CategoryRequest { name: "   ".into() }),
    )
    .await;
    assert!(matches!(
        blank,
        Err(crate::payments::ApiError::BadRequest(_))
    ));

    // Deleting clears the heading from every product and from the list.
    let deleted = delete_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Bread".into())),
    )
    .await
    .expect("delete")
    .0;
    assert!(deleted.categories.is_empty());
    let opened = get(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("open")
    .0;
    assert!(opened.products.iter().all(|p| p.category.is_empty()));

    // Another account cannot touch this shop's headings.
    let (other_token, other_id) = signup_with_id(&state, "other-categories@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &other_id).await;
    let other = bearer(&other_token);
    let refused = rename_category(
        StateExtractor(state.clone()),
        other.clone(),
        Path((shop.id.clone(), "Bread".into())),
        JsonExtractor(CategoryRequest {
            name: "Cakes".into(),
        }),
    )
    .await;
    assert!(refused.is_err());
    let refused = delete_category(
        StateExtractor(state.clone()),
        other,
        Path((shop.id, "Bread".into())),
    )
    .await;
    assert!(refused.is_err());

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_failed_category_change_leaves_products_and_headings_untouched() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "blocked-categories@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Bakery".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let _ = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveProductRequest {
            category: "Pastry".into(),
            ..product("Croissant", 2_000_000)
        }),
    )
    .await
    .expect("product");

    // The database refuses to delete a heading, so the heading write is the
    // step that fails after the product write has already run.
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "CREATE TRIGGER refuse_category_delete BEFORE DELETE ON shop_categories \
             BEGIN SELECT RAISE(ABORT, 'blocked'); END",
            (),
        )
        .await
        .expect("trigger");
    drop(connection);

    let refused = delete_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Pastry".into())),
    )
    .await;
    assert!(refused.is_err());

    let refused = rename_category(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), "Pastry".into())),
        JsonExtractor(CategoryRequest {
            name: "Bread".into(),
        }),
    )
    .await;
    assert!(refused.is_err());

    let headings = categories(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("headings")
    .0;
    assert_eq!(headings.categories, vec!["Pastry".to_string()]);
    let opened = get(StateExtractor(state.clone()), seller, Path(shop.id.clone()))
        .await
        .expect("open")
        .0;
    assert_eq!(opened.products.len(), 1);
    assert_eq!(opened.products[0].category, "Pastry");

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn keeps_the_customer_pages_look_and_changes_it_independently() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "appearance@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let mine = bearer(&token);
    let theirs = bearer(&signup(&state, "other-appearance@example.com").await);

    let shop = create(
        StateExtractor(state.clone()),
        mine.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: "Flat whites".into(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("created")
    .0;
    assert_eq!(shop.theme, "classic");
    assert_eq!(shop.accent, "#3f65e8");
    assert_eq!(shop.font, "sans");
    assert_eq!(shop.layout, "list");
    assert_eq!(shop.pattern, "none");

    let designer = || async {
        crate::progress::read(&state.db, &id)
            .await
            .expect("progress")
            .badges
            .into_iter()
            .any(|badge| badge.key == "shop_designer" && badge.earned)
    };
    // Saving the look the shop already has is not a new design.
    let _ = update_appearance(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopAppearanceRequest {
            theme: Some("classic".into()),
            accent: None,
            font: None,
            layout: None,
            pattern: None,
            color_mode: None,
        }),
    )
    .await
    .expect("same look saved");
    assert!(!designer().await);

    // Omitting a field keeps it; naming one changes it.
    let saved = update_appearance(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopAppearanceRequest {
            theme: Some("soft".into()),
            accent: Some("#AB12CD".into()),
            font: Some("serif".into()),
            layout: Some("grid".into()),
            pattern: Some("Fashion".into()),
            color_mode: None,
        }),
    )
    .await
    .expect("appearance saved")
    .0;
    assert_eq!(saved.theme, "soft");
    assert_eq!(saved.accent, "#ab12cd");
    assert_eq!(saved.font, "serif");
    assert_eq!(saved.layout, "grid");
    assert_eq!(saved.pattern, "fashion");
    assert_eq!(saved.name, "Corner Shop");
    assert!(designer().await);

    let accent_only = update_appearance(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopAppearanceRequest {
            theme: None,
            accent: Some("#047857".into()),
            font: None,
            layout: None,
            pattern: None,
            color_mode: None,
        }),
    )
    .await
    .expect("accent changed")
    .0;
    assert_eq!(accent_only.theme, "soft");
    assert_eq!(accent_only.accent, "#047857");
    assert_eq!(accent_only.font, "serif");
    assert_eq!(accent_only.layout, "grid");
    assert_eq!(accent_only.pattern, "fashion");

    // The buyer's public menu carries the same look.
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert_eq!(opened.theme, "soft");
    assert_eq!(opened.accent, "#047857");
    assert_eq!(opened.font, "serif");
    assert_eq!(opened.layout, "grid");
    assert_eq!(opened.pattern, "fashion");

    // A value outside a closed set, or a colour that is not a hex code, is
    // refused and nothing is written.
    for bad_request in [
        SaveShopAppearanceRequest {
            theme: Some("dark".into()),
            accent: None,
            font: None,
            layout: None,
            pattern: None,
            color_mode: None,
        },
        SaveShopAppearanceRequest {
            theme: None,
            accent: Some("red".into()),
            font: None,
            layout: None,
            pattern: None,
            color_mode: None,
        },
        SaveShopAppearanceRequest {
            theme: None,
            accent: None,
            font: Some("comic".into()),
            layout: None,
            pattern: None,
            color_mode: None,
        },
        SaveShopAppearanceRequest {
            theme: None,
            accent: None,
            font: None,
            layout: Some("masonry".into()),
            pattern: None,
            color_mode: None,
        },
        SaveShopAppearanceRequest {
            theme: None,
            accent: None,
            font: None,
            layout: None,
            pattern: Some("plaid".into()),
            color_mode: None,
        },
    ] {
        assert!(update_appearance(
            StateExtractor(state.clone()),
            mine.clone(),
            Path(shop.id.clone()),
            JsonExtractor(bad_request),
        )
        .await
        .is_err());
    }
    let after = get(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("open")
    .0;
    assert_eq!(after.accent, "#047857");

    // Another account cannot change this shop's look.
    assert!(update_appearance(
        StateExtractor(state.clone()),
        theirs,
        Path(shop.id.clone()),
        JsonExtractor(SaveShopAppearanceRequest {
            theme: Some("bold".into()),
            accent: None,
            font: None,
            layout: None,
            pattern: None,
            color_mode: None,
        }),
    )
    .await
    .is_err());

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn keeps_an_image_link_and_never_fetches_it() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "pictures@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let mine = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        mine.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: Some("https://img.example/counter.jpg".into()),
            accepted_currencies: None,
        }),
    )
    .await
    .expect("created")
    .0;
    assert_eq!(shop.image_url, "https://img.example/counter.jpg");

    // A rename says nothing about the picture, so it is kept; an empty link is
    // the way to take it away.
    let renamed = update(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop & Café".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("renamed")
    .0;
    assert_eq!(renamed.image_url, "https://img.example/counter.jpg");

    // The buyer's menu carries the same picture, drawn from that host by the
    // buyer's browser: this API only ever read the link.
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert_eq!(opened.image_url, "https://img.example/counter.jpg");

    let latte = create_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveProductRequest {
            image_url: Some("https://img.example/latte.jpg".into()),
            ..product("Flat white", 12_000_000)
        }),
    )
    .await
    .expect("product")
    .0;
    assert_eq!(latte.image_url, "https://img.example/latte.jpg");

    // The product page edits the text alone, and the picture stays.
    let edited = update_product(
        StateExtractor(state.clone()),
        mine.clone(),
        Path((shop.id.clone(), latte.id.clone())),
        JsonExtractor(SaveProductRequest {
            details: "Large, oat milk".into(),
            ..product("Flat white", 12_000_000)
        }),
    )
    .await
    .expect("edited")
    .0;
    assert_eq!(edited.image_url, "https://img.example/latte.jpg");

    // `http` is mixed content on an https page, and a `data:` link is markup
    // of its own: neither is a picture, and both are refused before writing.
    for refused in [
        "http://img.example/latte.jpg",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
    ] {
        let answer = update(
            StateExtractor(state.clone()),
            mine.clone(),
            Path(shop.id.clone()),
            JsonExtractor(SaveShopRequest {
                name: "Corner Shop & Café".into(),
                description: String::new(),
                currency: None,
                image_url: Some(refused.into()),
                accepted_currencies: None,
            }),
        )
        .await;
        assert!(
            matches!(answer, Err(crate::payments::ApiError::BadRequest(_))),
            "{refused} should be refused"
        );
    }

    // The shop still shows the picture it had.
    let after = get(
        StateExtractor(state.clone()),
        mine.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("open")
    .0;
    assert_eq!(after.image_url, "https://img.example/counter.jpg");

    let _ = std::fs::remove_file(path);
}

/// A menu price and an invoice total below the fee floor are refused, in the
/// shop's pricing currency and in every option. A shop that only takes its
/// pricing currency needs no exchange rate, so this stays offline.
#[tokio::test]
async fn shop_prices_and_invoices_below_the_fee_floor_are_refused() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "floor@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (
                    "So11111111111111111111111111111111111111112".to_string(),
                    id.clone(),
                ),
            )
            .await
            .expect("wallet");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("usdc".into()),
            accepted_currencies: Some(vec!["usdc".into()]),
            image_url: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    let refused = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Tiny", 63_484)),
    )
    .await;
    assert!(
        matches!(refused, Err(crate::payments::ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"),
        "{refused:?}"
    );
    let coffee = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Coffee", 63_485)),
    )
    .await
    .expect("the minimum USDC product price is accepted")
    .0;
    let variant_id = coffee.variants[0].id.clone();

    let refused = update_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), coffee.id.clone())),
        JsonExtractor(product("Coffee", 63_484)),
    )
    .await;
    assert!(matches!(
        refused,
        Err(crate::payments::ApiError::PriceTooSmall { .. })
    ));
    let opened = get_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), coffee.id.clone())),
    )
    .await
    .expect("product")
    .0;
    assert_eq!(
        opened.price_lamports, 63_485,
        "the stored price did not move"
    );

    let refused = create_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), coffee.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Small".into(),
            price_lamports: Some(10_000),
        }),
    )
    .await;
    assert!(matches!(
        refused,
        Err(crate::payments::ApiError::PriceTooSmall { .. })
    ));
    let with_large = create_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), coffee.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Large".into(),
            price_lamports: Some(64_000),
        }),
    )
    .await
    .expect("a priced variant above the floor")
    .0;
    let large = with_large
        .variants
        .iter()
        .find(|variant| variant.name == "Large")
        .expect("large")
        .clone();
    let refused = update_variant(
        StateExtractor(state.clone()),
        seller.clone(),
        Path((shop.id.clone(), coffee.id.clone(), large.id.clone())),
        JsonExtractor(SaveVariantRequest {
            name: "Large".into(),
            price_lamports: Some(63_484),
        }),
    )
    .await;
    assert!(matches!(
        refused,
        Err(crate::payments::ApiError::PriceTooSmall { .. })
    ));

    // A percentage code that brings the cart total below the floor is refused
    // when the invoice is made; the quote itself still prices the cart.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO discount_codes (id, user_id, code, percent_off, created_at) \
                 VALUES ('floor-code', ?1, 'HALF', 50, 1)",
                [id.clone()],
            )
            .await
            .expect("code");
    }
    let refused = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: variant_id.clone(),
                quantity: 1,
            }],
            discount_code: Some("HALF".into()),
            buyer: None,
            cluster: "devnet".into(),
            endpoint: None,
        }),
    )
    .await;
    assert!(
        matches!(refused, Err(crate::payments::ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"),
        "{refused:?}"
    );
    let refused = shop_quote(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopQuoteRequest {
            items: vec![ShopInvoiceItem {
                variant_id: variant_id.clone(),
                quantity: 1,
            }],
            discount_code: Some("HALF".into()),
            buyer: None,
        }),
    )
    .await;
    assert!(
        matches!(
            refused,
            Err(crate::payments::ApiError::PriceTooSmall {
                discounted: true,
                ..
            })
        ),
        "the code is refused in the cart, before the pay button"
    );
    let accepted = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id,
                quantity: 2,
            }],
            discount_code: None,
            buyer: None,
            cluster: "devnet".into(),
            endpoint: None,
        }),
    )
    .await
    .expect("a cart total above the floor makes an invoice");
    assert!(accepted.0.get("payment").is_some());

    // SOL has its own floor: invoice rent + receipt rent + the fee.
    let sol_shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner SOL Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            accepted_currencies: Some(vec!["sol".into()]),
            image_url: None,
        }),
    )
    .await
    .expect("sol shop")
    .0;
    let refused = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(sol_shop.id.clone()),
        JsonExtractor(product("Tiny SOL", 813_400)),
    )
    .await;
    assert!(
        matches!(refused, Err(crate::payments::ApiError::PriceTooSmall { ref currency, .. }) if currency == "sol"),
        "{refused:?}"
    );
    let _ = create_product(
        StateExtractor(state),
        seller,
        Path(sol_shop.id),
        JsonExtractor(product("Minimum SOL", 813_401)),
    )
    .await
    .expect("the minimum SOL product price is accepted");

    std::fs::remove_file(path).ok();
}

/// A shop chooses which currencies it accepts apart from the one its prices
/// are in, quotes a cart with a discount code, and bakes the code into the
/// invoice. A shop that only takes its pricing currency needs no exchange rate,
/// so this stays offline.
#[tokio::test]
async fn a_shop_accepts_chosen_currencies_and_quotes_a_cart_with_a_code() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "currencies@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (
                    "So11111111111111111111111111111111111111112".to_string(),
                    id.clone(),
                ),
            )
            .await
            .expect("wallet");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("usdc".into()),
            accepted_currencies: Some(vec!["usdc".into(), "eurc".into()]),
            image_url: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    assert_eq!(shop.accepted_currencies, vec!["usdc", "eurc"]);

    // The accepted list is saved with the shop and can be changed on its own.
    let updated = update(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            accepted_currencies: Some(vec!["usdc".into()]),
            image_url: None,
        }),
    )
    .await
    .expect("updated")
    .0;
    assert_eq!(updated.accepted_currencies, vec!["usdc"]);
    assert_eq!(updated.currency, "usdc");

    // A list without the pricing currency, an unknown currency or an empty
    // list is refused and nothing is written.
    for refused in [
        vec!["eurc".to_string()],
        vec!["gbp".to_string()],
        Vec::new(),
    ] {
        assert!(update(
            StateExtractor(state.clone()),
            seller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(SaveShopRequest {
                name: "Corner Shop".into(),
                description: String::new(),
                currency: None,
                accepted_currencies: Some(refused),
                image_url: None,
            }),
        )
        .await
        .is_err());
    }

    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert_eq!(opened.accepted_currencies, vec!["usdc"]);

    let coffee = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 10_000_000)),
    )
    .await
    .expect("product")
    .0;
    let variant_id = coffee.variants[0].id.clone();

    // A seller code the cart may attach.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO discount_codes (id, user_id, code, percent_off, created_at) \
                 VALUES ('code-1', ?1, 'SAVE10', 10, 1)",
                [id.clone()],
            )
            .await
            .expect("code");
    }

    let items = vec![ShopInvoiceItem {
        variant_id: variant_id.clone(),
        quantity: 2,
    }];
    let quoted = shop_quote(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopQuoteRequest {
            items: items.clone(),
            discount_code: Some("save10".into()),
            buyer: None,
        }),
    )
    .await
    .expect("quote")
    .0;
    assert_eq!(quoted.currency, "usdc");
    assert_eq!(quoted.accepted_currencies, vec!["usdc"]);
    let discount = quoted.discount.expect("discount");
    assert_eq!(discount.code, "SAVE10");
    assert_eq!(discount.percent_off, 10);
    assert_eq!(quoted.options.len(), 1);
    assert_eq!(quoted.options[0].currency, "usdc");
    assert_eq!(quoted.options[0].subtotal, 20_000_000);
    assert_eq!(quoted.options[0].total, 18_000_000);

    // An unknown code is refused, and a quote without one carries no discount.
    assert!(shop_quote(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopQuoteRequest {
            items: items.clone(),
            discount_code: Some("NOPE".into()),
            buyer: None,
        }),
    )
    .await
    .is_err());
    let plain = shop_quote(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopQuoteRequest {
            items: items.clone(),
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("plain quote")
    .0;
    assert!(plain.discount.is_none());
    assert_eq!(plain.options[0].total, 20_000_000);

    // The invoice charges the already-discounted options, carries no discount
    // field in its payment or payload, and still records the code for use
    // counting when the payment settles.
    let invoiced = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items,
            discount_code: Some("SAVE10".into()),
            buyer: None,
            cluster: "devnet".into(),
            endpoint: None,
        }),
    )
    .await
    .expect("invoice")
    .0;
    let payment = &invoiced["payment"];
    assert_eq!(payment["options"][0]["currency"], "usdc");
    assert_eq!(payment["options"][0]["amount"], 18_000_000);
    assert!(payment["discount"].is_null());
    let payload: serde_json::Value =
        serde_json::from_str(invoiced["qrPayload"].as_str().expect("payload")).expect("json");
    assert!(payload.get("discount").is_none());
    {
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT discount_code FROM invoice_meta WHERE reference = ?1 AND shop_id = ?2",
                (
                    payment["reference"].as_str().expect("reference"),
                    shop.id.clone(),
                ),
            )
            .await
            .expect("meta read");
        let row = rows.next().await.expect("row").expect("meta row");
        let stored: String = row.get(0).expect("discount code");
        assert_eq!(stored, "SAVE10");
    }

    // Its prices are USDC amounts, so a bare change of currency is refused.
    let to_sol = || SaveShopRequest {
        name: "Corner Shop".into(),
        description: String::new(),
        currency: Some("sol".into()),
        accepted_currencies: None,
        image_url: None,
    };
    let relabelled = update(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(to_sol()),
    )
    .await;
    assert!(matches!(
        relabelled,
        Err(crate::payments::ApiError::Conflict(_))
    ));

    // In a shop with no amounts, changing the pricing currency without naming a list keeps the accepted
    // ones and adds the new pricing currency.
    let empty = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Empty Shop".into(),
            description: String::new(),
            currency: Some("usdc".into()),
            accepted_currencies: None,
            image_url: None,
        }),
    )
    .await
    .expect("empty shop")
    .0;
    let moved = update(
        StateExtractor(state.clone()),
        seller,
        Path(empty.id.clone()),
        JsonExtractor(to_sol()),
    )
    .await
    .expect("currency moved")
    .0;
    assert_eq!(moved.currency, "sol");
    assert_eq!(moved.accepted_currencies, vec!["sol", "usdc"]);

    let _ = std::fs::remove_file(path);
}

/// Opening a shop awards `shop_created` (+20) and adding its first product
/// awards `product_added` (+10) once per shop.
#[tokio::test]
async fn a_shop_and_its_first_product_earn_progress_once() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "progress-shop@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    for name in ["Flat white", "Croissant"] {
        let _ = create_product(
            StateExtractor(state.clone()),
            seller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(product(name, 12_000_000)),
        )
        .await
        .expect("product");
    }

    let progress = crate::progress::read(&state.db, &id)
        .await
        .expect("progress");
    assert_eq!(progress.xp, 30);
    for key in ["open_for_business", "menu_ready"] {
        let badge = progress
            .badges
            .iter()
            .find(|badge| badge.key == key)
            .expect("badge");
        assert!(badge.earned, "{key}");
    }
    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events \
             WHERE user_id = ?1 AND kind = 'product_added'",
            [id.clone()],
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 1, "a second product adds no second event");

    let _ = std::fs::remove_file(path);
}

/// A progress write that fails is logged and swallowed: the shop and product
/// rows are still written.
#[tokio::test]
async fn a_progress_failure_does_not_fail_a_shop_or_product_write() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "progress-shop-fail@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    {
        let connection = state.db.connect().expect("connect");
        connection
            .execute(
                "CREATE TRIGGER refuse_progress BEFORE INSERT ON progress_events \
                 BEGIN SELECT RAISE(ABORT, 'blocked'); END",
                (),
            )
            .await
            .expect("trigger");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop creation must survive a failed progress write")
    .0;
    let created = create_product(
        StateExtractor(state.clone()),
        seller,
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await;
    assert!(
        created.is_ok(),
        "product creation must survive a failed progress write"
    );

    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM products WHERE shop_id = ?1 AND user_id = ?2",
            (shop.id, id),
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 1);

    let _ = std::fs::remove_file(path);
}

/// Expiry keeps existing shop pages and shared payment links working. Shop
/// changes and new payments stay open through the seven-day grace window, then
/// stop until the subscription is renewed.
#[tokio::test]
async fn expiry_keeps_pages_and_shared_links_but_blocks_new_actions_after_grace() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "grace@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    let wallet = "So11111111111111111111111111111111111111112";

    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (wallet.to_string(), id.clone()),
            )
            .await
            .expect("wallet");
    }

    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let first_product = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("product")
    .0;
    let variant_id = first_product.variants[0].id.clone();

    // A reusable code shared while active is the link buyers already have.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO reusable_links \
                    (id, seller, seller_user, shop_id, cluster, endpoint, currency, amount, \
                     memo, name, description, created_at) \
                 VALUES ('shared-link', ?1, ?2, ?3, 'devnet', '', 'sol', 5000000, '', 'Coffee', '', 0)",
                (wallet.to_string(), id.clone(), shop.id.clone()),
            )
            .await
            .expect("shared link");
    }

    // Expired one second ago: inside the grace window.
    crate::subscription::set_expiry_for_tests(&state.db, &id, crate::auth::unix_now() - 1).await;
    assert_eq!(
        crate::subscription::shop_access(&state, &id)
            .await
            .expect("access"),
        crate::subscription::ShopAccess::Grace
    );

    let grace_product = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Grace special", 9_000_000)),
    )
    .await
    .expect("grace allows shop changes")
    .0;

    // A public quote still prices the cart during grace.
    let _ = shop_quote(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopQuoteRequest {
            items: vec![ShopInvoiceItem {
                variant_id: variant_id.clone(),
                quantity: 1,
            }],
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("quote");

    let grace_invoice = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: grace_product.variants[0].id.clone(),
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("grace allows new shop payments")
    .0;
    assert!(grace_invoice.get("payment").is_some());

    // Grace over: existing reads keep working, new actions and payments stop.
    crate::subscription::set_expiry_for_tests(
        &state.db,
        &id,
        crate::auth::unix_now() - crate::subscription::GRACE_SECS - 1,
    )
    .await;
    assert_eq!(
        crate::subscription::shop_access(&state, &id)
            .await
            .expect("access"),
        crate::subscription::ShopAccess::Expired
    );

    // The public menu and the seller's existing shop page remain readable.
    let public_menu = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("public menu")
        .0;
    assert!(public_menu
        .products
        .iter()
        .any(|item| item.name == "Grace special"));
    let seller_page = get(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("existing shop page")
    .0;
    assert_eq!(seller_page.id, shop.id);

    // New shop changes are refused.
    let refused_shop = update(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(SaveShopRequest {
            name: "Renamed too late".into(),
            description: String::new(),
            currency: None,
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await;
    assert!(matches!(
        refused_shop,
        Err(crate::payments::ApiError::Forbidden(_))
    ));
    let refused_product = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Too late", 1_000_000)),
    )
    .await;
    assert!(matches!(
        refused_product,
        Err(crate::payments::ApiError::Forbidden(_))
    ));

    // New payments from the public menu are refused.
    let refused_invoice = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id,
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await;
    assert!(matches!(
        refused_invoice,
        Err(crate::payments::ApiError::Forbidden(_))
    ));

    // A shared payment link made earlier still mints a fresh invoice.
    let minted = crate::reusable::mint_invoice(&state.db, "shared-link")
        .await
        .expect("shared link keeps working");
    assert_eq!(minted.0.seller, wallet);

    let _ = std::fs::remove_file(path);
}

/// A buyer rates a shop once per settled payment; a second call changes the
/// rating, an unpaid invoice is refused, and the menu shows the average.
#[tokio::test]
async fn a_settled_payment_rates_its_shop_once() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "rating@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    let wallet = "So11111111111111111111111111111111111111112".to_string();
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (wallet.clone(), id.clone()),
            )
            .await
            .expect("wallet");
    }
    let open = |name: &'static str| {
        let state = state.clone();
        let seller = seller.clone();
        async move {
            create(
                StateExtractor(state),
                seller,
                JsonExtractor(SaveShopRequest {
                    name: name.into(),
                    description: String::new(),
                    currency: Some("sol".into()),
                    image_url: None,
                    accepted_currencies: None,
                }),
            )
            .await
            .expect("shop")
            .0
        }
    };
    let shop = open("Corner Shop").await;
    let other = open("Other Shop").await;

    // A cluster that knows nothing of this invoice: the test writes the
    // settlement row itself instead.
    let (endpoint, _hits) = crate::payments::test_support::stub_rpc(|call| {
        let id = call.get("id").cloned().unwrap_or_default();
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {"context": {"slot": 1}, "value": [null]},
        })
    })
    .await;

    let invoice = "So11111111111111111111111111111111111111112";
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO invoice_meta (id, seller, shop_id, cluster, endpoint, name, description, created_at) \
                 VALUES (?1, ?2, ?3, 'devnet', ?4, 'Corner Shop', '', 1)",
                (
                    invoice.to_string(),
                    wallet.clone(),
                    shop.id.clone(),
                    endpoint.clone(),
                ),
            )
            .await
            .expect("invoice row");
    }

    let rate_it = |rating: u8, shop_id: String| {
        let state = state.clone();
        async move {
            rate(
                StateExtractor(state),
                HeaderMap::new(),
                Path(shop_id),
                JsonExtractor(RateShopRequest {
                    invoice: invoice.to_string(),
                    rating,
                }),
            )
            .await
        }
    };

    // An unpaid invoice cannot be rated.
    assert!(matches!(
        rate_it(5, shop.id.clone()).await,
        Err(crate::payments::ApiError::Conflict(_))
    ));

    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                     created_at, settled_at) \
                 VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 5000000, '', \
                         'buyer-wallet', 1, 2)",
                (invoice.to_string(), wallet.clone()),
            )
            .await
            .expect("settlement");
    }

    // Out-of-range ratings are refused, and another shop cannot claim this
    // invoice.
    for bad in [0u8, 6u8] {
        assert!(matches!(
            rate_it(bad, shop.id.clone()).await,
            Err(crate::payments::ApiError::BadRequest(_))
        ));
    }
    assert!(matches!(
        rate_it(5, other.id.clone()).await,
        Err(crate::payments::ApiError::NotFound(_))
    ));

    let first = rate_it(5, shop.id.clone()).await.expect("rated").0;
    assert_eq!(first.rating, 5);
    assert_eq!(first.average, 5.0);
    assert_eq!(first.count, 1);

    // The same invoice rates the shop once: a second call changes it.
    let changed = rate_it(3, shop.id.clone()).await.expect("changed").0;
    assert_eq!(changed.rating, 3);
    assert_eq!(changed.average, 3.0);
    assert_eq!(changed.count, 1);

    // The public menu shows the average and count.
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    assert_eq!(opened.rating_average, 3.0);
    assert_eq!(opened.rating_count, 1);

    // A code applied at the checkout is paid at an address with no invoice row:
    // the seller and reference it settled with lead back to the shop, and to no
    // other one.
    let discounted = "SysvarC1ock11111111111111111111111111111111";
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE invoice_meta SET reference = 'ref' WHERE id = ?1",
                [invoice.to_string()],
            )
            .await
            .expect("reference");
        connection
            .execute(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                     created_at, settled_at) \
                 VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 4000000, '', \
                         'buyer-wallet', 1, 2)",
                (discounted.to_string(), wallet.clone()),
            )
            .await
            .expect("discounted settlement");
    }
    let rate_discounted = |shop_id: String| {
        rate(
            StateExtractor(state.clone()),
            HeaderMap::new(),
            Path(shop_id),
            JsonExtractor(RateShopRequest {
                invoice: discounted.to_string(),
                rating: 5,
            }),
        )
    };
    assert!(matches!(
        rate_discounted(other.id.clone()).await,
        Err(crate::payments::ApiError::NotFound(_))
    ));
    let rated = rate_discounted(shop.id.clone()).await.expect("rated").0;
    assert_eq!(rated.count, 2);

    let _ = std::fs::remove_file(path);
}

/// The settlement row is best effort, so a buyer who rates right after paying
/// may find it missing. The route falls back to the cluster, the same way the
/// receipt route does, and the chain's answer is enough to rate.
#[tokio::test]
async fn a_settled_payment_without_its_row_is_read_from_the_cluster() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "rating-chain@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    let wallet = "So11111111111111111111111111111111111111112".to_string();
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (wallet.clone(), id.clone()),
            )
            .await
            .expect("wallet");
    }
    let shop = create(
        StateExtractor(state.clone()),
        seller,
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    let invoice = "So11111111111111111111111111111111111111112";
    let pubkey = crate::payments::parse_pubkey(invoice, "invoice").expect("address");
    use base64::Engine as _;
    let marker = base64::engine::general_purpose::STANDARD.encode(
        crate::payments::test_support::receipt_data(pubkey, 1_767_225_600),
    );
    let (endpoint, _hits) = crate::payments::test_support::stub_rpc(move |call| {
        let id = call.get("id").cloned().unwrap_or_default();
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {"context": {"slot": 1}, "value": [{
                "data": [marker, "base64"],
                "owner": "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
                "lamports": 1,
                "executable": false,
                "rentEpoch": 0
            }]},
        })
    })
    .await;
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO invoice_meta (id, seller, shop_id, cluster, endpoint, name, description, created_at) \
                 VALUES (?1, ?2, ?3, 'devnet', ?4, 'Corner Shop', '', 1)",
                (
                    invoice.to_string(),
                    wallet.clone(),
                    shop.id.clone(),
                    endpoint.clone(),
                ),
            )
            .await
            .expect("invoice row");
    }

    // No settled_payments row: the chain answer settles it.
    let rated = rate(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        Path(shop.id.clone()),
        JsonExtractor(RateShopRequest {
            invoice: invoice.to_string(),
            rating: 4,
        }),
    )
    .await
    .expect("rated from the cluster")
    .0;
    assert_eq!(rated.rating, 4);
    assert_eq!(rated.count, 1);

    let _ = std::fs::remove_file(path);
}

/// A rating of an order also goes to every product the order contained, and
/// the menu shows each product's own average and vote count. Changing the
/// rating changes both; a product the order did not contain stays unrated.
#[tokio::test]
async fn a_rating_of_an_order_reaches_the_products_it_contained() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "product-rating@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let seller = bearer(&token);
    let wallet = "So11111111111111111111111111111111111111112".to_string();
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (wallet.clone(), id.clone()),
            )
            .await
            .expect("wallet");
    }
    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let coffee = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Flat white", 12_000_000)),
    )
    .await
    .expect("coffee")
    .0;
    let croissant = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Croissant", 8_000_000)),
    )
    .await
    .expect("croissant")
    .0;

    // An order of one Flat white records that product beside the invoice.
    let created = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: coffee.variants[0].id.clone(),
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("invoice")
    .0;
    let invoice = created["payment"]["id"]
        .as_str()
        .expect("invoice id")
        .to_string();
    let stored: String = {
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT product_ids FROM invoice_meta WHERE id = ?1",
                [invoice.clone()],
            )
            .await
            .expect("read");
        rows.next()
            .await
            .expect("row")
            .expect("invoice row")
            .get(0)
            .expect("product ids")
    };
    assert_eq!(
        stored, coffee.id,
        "the order names the product it contained"
    );

    // Settle it so it can be rated.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                     created_at, settled_at) \
                 VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 12000000, '', \
                         'buyer-wallet', 1, 2)",
                (invoice.clone(), wallet.clone()),
            )
            .await
            .expect("settlement");
    }

    let rate_it = |rating: u8, invoice: String| {
        let state = state.clone();
        let shop_id = shop.id.clone();
        async move {
            rate(
                StateExtractor(state),
                HeaderMap::new(),
                Path(shop_id),
                JsonExtractor(RateShopRequest { invoice, rating }),
            )
            .await
        }
    };
    let rated = rate_it(4, invoice.clone()).await.expect("rated").0;
    assert_eq!(rated.average, 4.0);
    assert_eq!(rated.count, 1);

    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    let row = |name: &str| {
        opened
            .products
            .iter()
            .find(|product| product.name == name)
            .expect("product")
    };
    assert_eq!(row("Flat white").rating_average, 4.0);
    assert_eq!(row("Flat white").rating_count, 1);
    assert_eq!(row("Croissant").rating_average, 0.0);
    assert_eq!(row("Croissant").rating_count, 0);

    // The same invoice rated again changes the product's rating, not its count.
    let _ = rate_it(2, invoice).await.expect("changed");
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    let flat_white = opened
        .products
        .iter()
        .find(|product| product.name == "Flat white")
        .expect("coffee");
    assert_eq!(flat_white.rating_average, 2.0);
    assert_eq!(flat_white.rating_count, 1);

    // A second order, of the croissant, rates that product alone.
    let second = shop_invoice(
        StateExtractor(state.clone()),
        Path(shop.id.clone()),
        JsonExtractor(ShopInvoiceRequest {
            items: vec![ShopInvoiceItem {
                variant_id: croissant.variants[0].id.clone(),
                quantity: 1,
            }],
            cluster: "devnet".into(),
            endpoint: None,
            discount_code: None,
            buyer: None,
        }),
    )
    .await
    .expect("second invoice")
    .0;
    let second_invoice = second["payment"]["id"]
        .as_str()
        .expect("second id")
        .to_string();
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                     created_at, settled_at) \
                 VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 8000000, '', \
                         'buyer-wallet', 1, 2)",
                (second_invoice.clone(), wallet),
            )
            .await
            .expect("second settlement");
    }
    let _ = rate_it(5, second_invoice).await.expect("second rated");
    let opened = menu(StateExtractor(state.clone()), Path(shop.id.clone()))
        .await
        .expect("menu")
        .0;
    let flat_white = opened
        .products
        .iter()
        .find(|product| product.name == "Flat white")
        .expect("coffee");
    let croissant = opened
        .products
        .iter()
        .find(|product| product.name == "Croissant")
        .expect("croissant");
    assert_eq!(flat_white.rating_average, 2.0);
    assert_eq!(flat_white.rating_count, 1);
    assert_eq!(croissant.rating_average, 5.0);
    assert_eq!(croissant.rating_count, 1);

    let _ = std::fs::remove_file(path);
}

/// The shop's own account cannot rate it, and neither can a payment the shop's
/// own wallet made. An anonymous caller is still open: with no session token the
/// request looks the same whether the seller or the buyer sends it.
#[tokio::test]
async fn the_shop_owner_cannot_rate_their_own_shop() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "owner-rating@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let wallet = "So11111111111111111111111111111111111111112".to_string();
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE users SET wallet = ?1 WHERE id = ?2",
                (wallet.clone(), id.clone()),
            )
            .await
            .expect("wallet");
    }
    let shop = create(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    // A buyer's settled invoice, and a settled invoice the owner paid from the
    // shop's own wallet.
    let buyer_invoice = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";
    let self_invoice = "SysvarRent111111111111111111111111111111111";
    {
        let connection = state.db.connect().expect("connection");
        for (invoice, payer) in [
            (buyer_invoice, "buyer-wallet"),
            (self_invoice, wallet.as_str()),
        ] {
            connection
                .execute(
                    "INSERT INTO invoice_meta (id, seller, shop_id, cluster, endpoint, name, description, created_at) \
                     VALUES (?1, ?2, ?3, 'devnet', '', 'Corner Shop', '', 1)",
                    (
                        invoice.to_string(),
                        wallet.clone(),
                        shop.id.clone(),
                    ),
                )
                .await
                .expect("invoice row");
            connection
                .execute(
                    "INSERT INTO settled_payments \
                        (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                         created_at, settled_at) \
                     VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 5000000, '', \
                             ?3, 1, 2)",
                    (invoice.to_string(), wallet.clone(), payer.to_string()),
                )
                .await
                .expect("settlement");
        }
    }

    let rate_it = |invoice: &'static str, headers: HeaderMap| {
        let state = state.clone();
        let shop_id = shop.id.clone();
        async move {
            rate(
                StateExtractor(state),
                headers,
                Path(shop_id),
                JsonExtractor(RateShopRequest {
                    invoice: invoice.to_string(),
                    rating: 5,
                }),
            )
            .await
        }
    };

    // The owning account cannot rate, even with a buyer's invoice.
    assert!(matches!(
        rate_it(buyer_invoice, bearer(&token)).await,
        Err(crate::payments::ApiError::Forbidden(_))
    ));
    // Nor can a payment made from the shop's own wallet, signed in or not.
    assert!(matches!(
        rate_it(self_invoice, HeaderMap::new()).await,
        Err(crate::payments::ApiError::Forbidden(_))
    ));
    assert!(matches!(
        rate_it(self_invoice, bearer(&token)).await,
        Err(crate::payments::ApiError::Forbidden(_))
    ));

    // An anonymous call with a buyer's invoice still passes: with no token,
    // nothing in the request shows that the seller sent it, not the buyer.
    let rated = rate_it(buyer_invoice, HeaderMap::new())
        .await
        .expect("anonymous caller still passes")
        .0;
    assert_eq!(rated.rating, 5);
    assert_eq!(rated.count, 1);

    let _ = std::fs::remove_file(path);
}

/// A visitor reports a shop with no account: the report is saved with the
/// reason and words, the caller is kept only as a digest, and a signed-in
/// reporter is named by their account. A bad reason, a short message, a long
/// message and an unknown shop are all refused.
#[tokio::test]
async fn a_visitor_reports_a_shop_and_the_caller_is_hashed() {
    let (state, path) = test_state().await;
    let (token, id) = signup_with_id(&state, "report-owner@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &id).await;
    let shop = create(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            image_url: None,
            accepted_currencies: None,
        }),
    )
    .await
    .expect("shop")
    .0;

    let mut caller = HeaderMap::new();
    caller.insert(
        "x-forwarded-for",
        "203.0.113.9".parse().expect("header value"),
    );
    let sent = report(
        StateExtractor(state.clone()),
        caller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(ReportShopRequest {
            reason: "FRAUD".into(),
            message: "Took my SOL and never sent the order.".into(),
        }),
    )
    .await
    .expect("report")
    .1
     .0;
    assert!(!sent.id.is_empty());

    // Signed in: the reporter's account rides along.
    let signed = report(
        StateExtractor(state.clone()),
        bearer(&token),
        Path(shop.id.clone()),
        JsonExtractor(ReportShopRequest {
            reason: "other".into(),
            message: "Something else went wrong here.".into(),
        }),
    )
    .await
    .expect("signed report")
    .1
     .0;

    let signed_user: Option<String> = {
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT reason, message, user_id, caller_hash FROM shop_reports WHERE id = ?1",
                [sent.id.clone()],
            )
            .await
            .expect("read");
        let row = rows.next().await.expect("row").expect("report row");
        assert_eq!(row.get::<String>(0).expect("reason"), "fraud");
        assert_eq!(
            row.get::<String>(1).expect("message"),
            "Took my SOL and never sent the order."
        );
        assert_eq!(
            row.get::<Option<String>>(2).expect("user"),
            None,
            "an anonymous report names no account"
        );
        let hash: String = row.get(3).expect("hash");
        assert_eq!(hash.len(), 64, "the caller is a sha256 digest");
        assert!(
            !hash.contains("203.0.113.9"),
            "the raw address must not be stored: {hash}"
        );
        drop(rows);
        drop(connection);
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT user_id FROM shop_reports WHERE id = ?1",
                [signed.id.clone()],
            )
            .await
            .expect("read");
        let row = rows.next().await.expect("row").expect("report row");
        row.get::<Option<String>>(0).expect("user")
    };
    assert_eq!(signed_user.as_deref(), Some(id.as_str()));

    // A reason outside the closed set is refused.
    let refused = report(
        StateExtractor(state.clone()),
        caller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(ReportShopRequest {
            reason: "rude".into(),
            message: "The seller was very rude to me.".into(),
        }),
    )
    .await;
    assert!(matches!(
        refused,
        Err(crate::payments::ApiError::BadRequest(_))
    ));

    // A message too short to say anything, or too long to read, is refused.
    let long = "x".repeat(501);
    for text in ["too short", long.as_str()] {
        let refused = report(
            StateExtractor(state.clone()),
            caller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(ReportShopRequest {
                reason: "abuse".into(),
                message: text.to_string(),
            }),
        )
        .await;
        assert!(
            matches!(refused, Err(crate::payments::ApiError::BadRequest(_))),
            "{} characters should be refused",
            text.chars().count()
        );
    }

    // A hidden shop answers 404 -- no visitor can report it.
    {
        let connection = state.db.connect().expect("connection");
        connection
            .execute(
                "UPDATE shops SET hidden = 1 WHERE id = ?1",
                [shop.id.clone()],
            )
            .await
            .expect("hide");
    }
    let hidden = report(
        StateExtractor(state.clone()),
        caller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(ReportShopRequest {
            reason: "fraud".into(),
            message: "This shop never sent my order.".into(),
        }),
    )
    .await;
    assert!(matches!(
        hidden,
        Err(crate::payments::ApiError::NotFound(_))
    ));

    // An unknown shop answers 404.
    let unknown = report(
        StateExtractor(state.clone()),
        caller,
        Path("no-such-shop".into()),
        JsonExtractor(ReportShopRequest {
            reason: "fraud".into(),
            message: "This shop never sent my order.".into(),
        }),
    )
    .await;
    assert!(matches!(
        unknown,
        Err(crate::payments::ApiError::NotFound(_))
    ));

    let _ = std::fs::remove_file(path);
}

/// Prices and discount amounts move with the currency or not at all, and the
/// new currency's minimum judges them: 0.5 USDC is 500,000 base units, which
/// is under the SOL minimum of 813,401 lamports and is still a fine price.
#[tokio::test]
async fn a_currency_change_moves_every_amount_at_once() {
    let (state, path) = test_state().await;
    let (token, user_id) = signup_with_id(&state, "currency@example.com").await;
    crate::subscription::activate_for_tests(&state.db, &user_id).await;
    let seller = bearer(&token);
    let shop = create(
        StateExtractor(state.clone()),
        seller.clone(),
        JsonExtractor(SaveShopRequest {
            name: "Corner Shop".into(),
            description: String::new(),
            currency: Some("sol".into()),
            accepted_currencies: Some(vec!["sol".into()]),
            image_url: None,
        }),
    )
    .await
    .expect("shop")
    .0;
    let coffee = create_product(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
        JsonExtractor(product("Coffee", 5_000_000)),
    )
    .await
    .expect("product")
    .0;
    let mut variants = vec![coffee.variants[0].id.clone()];
    for (name, price) in [("Large", Some(8_000_000)), ("Oat", None)] {
        let saved = create_variant(
            StateExtractor(state.clone()),
            seller.clone(),
            Path((shop.id.clone(), coffee.id.clone())),
            JsonExtractor(SaveVariantRequest {
                name: name.into(),
                price_lamports: price,
            }),
        )
        .await
        .expect("variant")
        .0;
        if price.is_some() {
            variants.push(saved.variants.last().expect("variant").id.clone());
        }
    }
    {
        let connection = state.db.connect().expect("connection");
        for (id, kind, percent, amount, cap) in [
            ("fixed", "fixed", 0, 1_000_000, None),
            ("capped", "percent", 10, 0, Some(2_000_000)),
            ("plain", "percent", 10, 0, None),
        ] {
            connection
                .execute(
                    "INSERT INTO discount_codes \
                        (id, user_id, shop_id, code, kind, percent_off, amount_off, max_discount, created_at) \
                     VALUES (?1, ?2, ?3, ?1, ?4, ?5, ?6, ?7, 1)",
                    (id, user_id.clone(), shop.id.clone(), kind, percent, amount, cap),
                )
                .await
                .expect("code");
        }
    }

    let change = |prices: Vec<(String, u64)>, discounts: Vec<(&str, u64)>| {
        change_currency(
            StateExtractor(state.clone()),
            seller.clone(),
            Path(shop.id.clone()),
            JsonExtractor(ChangeCurrencyRequest {
                from: "sol".into(),
                currency: "usdc".into(),
                accepted_currencies: vec!["usdc".into(), "sol".into()],
                prices: prices
                    .into_iter()
                    .map(|(variant_id, price_lamports)| VariantPrice {
                        variant_id,
                        price_lamports,
                    })
                    .collect(),
                discounts: discounts
                    .into_iter()
                    .map(|(id, amount)| DiscountAmount {
                        id: id.into(),
                        amount,
                    })
                    .collect(),
            }),
        )
    };
    let priced = |coffee: u64| {
        vec![
            (variants[0].clone(), coffee),
            (variants[1].clone(), 800_000),
        ]
    };
    let codes = || vec![("fixed", 100_000), ("capped", 200_000)];

    // Below the USDC minimum: refused, naming USDC.
    assert!(matches!(
        change(priced(63_484), codes()).await,
        Err(crate::payments::ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"
    ));
    // A price or a discount left out would keep an amount in the old currency.
    for incomplete in [
        change(priced(500_000)[..1].to_vec(), codes()).await,
        change(priced(500_000), vec![("fixed", 100_000)]).await,
    ] {
        assert!(matches!(
            incomplete,
            Err(crate::payments::ApiError::Conflict(_))
        ));
    }
    let kept = get(
        StateExtractor(state.clone()),
        seller.clone(),
        Path(shop.id.clone()),
    )
    .await
    .expect("shop")
    .0;
    assert_eq!(kept.currency, "sol");
    assert_eq!(kept.products[0].price_lamports, 5_000_000);

    let moved = change(priced(500_000), codes()).await.expect("moved").0;
    assert_eq!(moved.currency, "usdc");
    assert_eq!(moved.accepted_currencies, ["usdc", "sol"]);
    assert_eq!(moved.products[0].price_lamports, 500_000);
    let charged: Vec<_> = moved.products[0]
        .variants
        .iter()
        .map(|variant| (variant.price_lamports, variant.resolved_price_lamports))
        .collect();
    assert_eq!(
        charged,
        [
            (Some(500_000), 500_000),
            (Some(800_000), 800_000),
            (None, 500_000)
        ]
    );
    {
        let connection = state.db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT amount_off, max_discount FROM discount_codes ORDER BY id",
                (),
            )
            .await
            .expect("codes");
        let mut amounts: Vec<(i64, Option<i64>)> = Vec::new();
        while let Some(row) = rows.next().await.expect("row") {
            amounts.push((row.get(0).expect("amount"), row.get(1).expect("cap")));
        }
        assert_eq!(amounts, [(0, Some(200_000)), (100_000, None), (0, None)]);
    }

    // The same request again must not convert twice.
    assert!(matches!(
        change(priced(500_000), codes()).await,
        Err(crate::payments::ApiError::Conflict(_))
    ));
    std::fs::remove_file(path).ok();
}
