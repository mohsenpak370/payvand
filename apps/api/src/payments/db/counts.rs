//! How many payments a feed holds, so a page can say "of" rather than guess.
//!
//! A history is one row per invoice, however many of our tables mention it: the
//! invoice the seller made and the settlement the buyer paid are the same
//! payment. [`history_count`] counts that union, and [`shop_history_count`]
//! counts the same rows narrowed to one shop.
//!
//! A payment only the program scan knows — a code another client made, or one
//! before this API kept rows — is on the page but not in this number. The feeds
//! take whichever is larger, so a count never comes out below what is shown.

use serde::Serialize;
use solana_pubkey::Pubkey;
use std::str::FromStr;

use super::invoices::{in_shop, LISTED};
use crate::payments::currency_for_mint;

/// What a history's settled payments add up to, in each coin's base units.
///
/// A received payment counts what the seller kept — the settlement logs it, and
/// where it was not kept the price less the fee, which is the fallback the card
/// makes row by row. The fee and rent it took are `fees`, so the card can say
/// why the figure is below the prices. A payment this wallet made counts what
/// it paid.
#[derive(Debug, Default, Serialize)]
pub struct HistoryTotals {
    pub received: CoinSums,
    pub fees: CoinSums,
    pub spent: CoinSums,
}

/// One figure per coin this app settles in.
#[derive(Debug, Default, Serialize)]
pub struct CoinSums {
    pub sol: u64,
    pub usdc: u64,
    pub eurc: u64,
}

impl CoinSums {
    fn add(&mut self, currency: &str, base_units: u64) {
        match currency {
            "usdc" => self.usdc = self.usdc.saturating_add(base_units),
            "eurc" => self.eurc = self.eurc.saturating_add(base_units),
            _ => self.sol = self.sol.saturating_add(base_units),
        }
    }

    fn subtract(&mut self, currency: &str, base_units: u64) {
        match currency {
            "usdc" => self.usdc = self.usdc.saturating_sub(base_units),
            "eurc" => self.eurc = self.eurc.saturating_sub(base_units),
            _ => self.sol = self.sol.saturating_sub(base_units),
        }
    }
}

/// The wallet's whole history added up: what it was paid, what that took, and
/// what it spent.
pub async fn history_totals(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    wallet: &str,
    payers: &[String],
) -> HistoryTotals {
    let mut totals = HistoryTotals::default();

    // What this wallet sold, from the same rows the history lists: a
    // settlement counts only when its invoice is one of our listed rows for
    // this wallet on this cluster. One row per mint, so three currencies cost
    // three rows rather than every settlement there is.
    let sql = format!(
        "SELECT sp.mint, SUM(sp.amount), \
           SUM(COALESCE(sp.seller_proceeds, MAX(sp.amount - COALESCE(sp.fee, 0), 0))), \
           SUM(sp.amount - COALESCE(sp.seller_proceeds, \
               MAX(sp.amount - COALESCE(sp.fee, 0), 0))) \
         FROM settled_payments sp \
         JOIN invoice_meta ON invoice_meta.id = sp.invoice \
         WHERE sp.endpoint = ?1 AND sp.seller = ?2 \
           AND invoice_meta.cluster = ?3 AND invoice_meta.amount > 0 {LISTED} \
         GROUP BY sp.mint"
    );
    let received = sum_rows(
        db,
        &sql,
        vec![
            endpoint.to_string().into(),
            wallet.to_string().into(),
            cluster.to_string().into(),
        ],
    )
    .await;
    for (mint, sums) in received {
        let currency = currency_of(&mint, cluster);
        // The statement sums the price, what was kept, then the gap between
        // them: the fee and, on SOL, the receipt's rent.
        totals
            .received
            .add(currency, sums.get(1).copied().unwrap_or(0));
        totals.fees.add(currency, sums.get(2).copied().unwrap_or(0));
    }

    // Refunds are money the seller paid back: they come off what its history
    // shows it received, per coin, so a refunded sale is not counted as income.
    let sql = format!(
        "SELECT r.mint, SUM(r.amount) FROM refunds r \
         WHERE r.endpoint = ?1 AND r.invoice IN ( \
             SELECT id FROM invoice_meta \
             WHERE seller = ?2 AND cluster = ?3 AND amount > 0 {LISTED} \
         ) GROUP BY r.mint"
    );
    let refunds = sum_rows(
        db,
        &sql,
        vec![
            endpoint.to_string().into(),
            wallet.to_string().into(),
            cluster.to_string().into(),
        ],
    )
    .await;
    for (mint, sums) in refunds {
        totals.received.subtract(
            currency_of(&mint, cluster),
            sums.first().copied().unwrap_or(0),
        );
    }

    // What it bought, which is the other rows the history lists: a settlement
    // whose payer is this wallet or one of its session keys, on someone else's
    // invoice. Nothing else is required of it, because the list requires
    // nothing else either.
    let placeholders = if payers.is_empty() {
        "NULL".to_string()
    } else {
        (0..payers.len())
            .map(|index| format!("?{}", index + 3))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sql = format!(
        "SELECT mint, SUM(amount) FROM settled_payments \
         WHERE endpoint = ?1 AND seller <> ?2 \
           AND payer IN ({placeholders}) GROUP BY mint"
    );
    if !payers.is_empty() {
        let mut values: Vec<libsql::Value> =
            vec![endpoint.to_string().into(), wallet.to_string().into()];
        values.extend(
            payers
                .iter()
                .map(|payer| libsql::Value::Text(payer.clone())),
        );
        for (mint, sums) in sum_rows(db, &sql, values).await {
            totals.spent.add(
                currency_of(&mint, cluster),
                sums.first().copied().unwrap_or(0),
            );
        }
    }

    totals
}

/// The same figures for one shop's page. A shop only ever receives, so what
/// was spent stays at zero.
pub async fn shop_history_totals(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    wallet: &str,
    user_id: &str,
    shop_id: &str,
) -> HistoryTotals {
    let mut totals = HistoryTotals::default();
    let sql = format!(
        "SELECT sp.mint, SUM(sp.amount), \
           SUM(COALESCE(sp.seller_proceeds, MAX(sp.amount - COALESCE(sp.fee, 0), 0))), \
           SUM(sp.amount - COALESCE(sp.seller_proceeds, \
               MAX(sp.amount - COALESCE(sp.fee, 0), 0))) \
         FROM settled_payments sp \
         JOIN invoice_meta ON invoice_meta.id = sp.invoice \
         WHERE sp.endpoint = ?1 AND sp.seller = ?2 \
           AND invoice_meta.cluster = ?3 AND invoice_meta.amount > 0 {} \
         GROUP BY sp.mint",
        in_shop(4)
    );
    let sums = sum_rows(
        db,
        &sql,
        vec![
            endpoint.to_string().into(),
            wallet.to_string().into(),
            cluster.to_string().into(),
            shop_id.to_string().into(),
            user_id.to_string().into(),
        ],
    )
    .await;
    for (mint, sums) in sums {
        let currency = currency_of(&mint, cluster);
        // The statement sums the price, what was kept, then the gap between
        // them: the fee and, on SOL, the receipt's rent.
        totals
            .received
            .add(currency, sums.get(1).copied().unwrap_or(0));
        totals.fees.add(currency, sums.get(2).copied().unwrap_or(0));
    }
    let sql = format!(
        "SELECT r.mint, SUM(r.amount) FROM refunds r \
         WHERE r.endpoint = ?1 AND r.invoice IN ( \
             SELECT invoice_meta.id FROM invoice_meta \
             WHERE invoice_meta.seller = ?2 AND invoice_meta.cluster = ?3 \
               AND invoice_meta.amount > 0 {} \
         ) GROUP BY r.mint",
        in_shop(4)
    );
    let refunds = sum_rows(
        db,
        &sql,
        vec![
            endpoint.to_string().into(),
            wallet.to_string().into(),
            cluster.to_string().into(),
            shop_id.to_string().into(),
            user_id.to_string().into(),
        ],
    )
    .await;
    for (mint, sums) in refunds {
        totals.received.subtract(
            currency_of(&mint, cluster),
            sums.first().copied().unwrap_or(0),
        );
    }
    totals
}

/// The coin a settlement's mint is priced in. A row with no mint is SOL, and a
/// mint this cluster does not know falls back to it too: both are the only
/// answer a row can give.
fn currency_of(mint: &str, cluster: &str) -> &'static str {
    Pubkey::from_str(mint)
        .ok()
        .and_then(|mint| currency_for_mint(&mint, cluster))
        .unwrap_or("sol")
}

/// One row per mint: the mint, then the numbers the statement summed. Only the
/// columns the statement has are read, and the callers take a missing one as
/// zero, so one reader serves both. Reading past the last column is not an
/// error everywhere: the local driver returns one, but the remote (Hrana) row
/// unwraps and panics, which drops the response with no CORS headers.
async fn sum_rows(
    db: &libsql::Database,
    sql: &str,
    values: Vec<libsql::Value>,
) -> Vec<(String, Vec<u64>)> {
    let read = async {
        let connection = db.connect()?;
        connection
            .query(sql, libsql::params_from_iter(values))
            .await
    }
    .await;
    let mut rows = match read {
        Ok(rows) => rows,
        Err(error) => {
            tracing::info!(%error, "history sums were not readable");
            return Vec::new();
        }
    };
    let mut sums = Vec::new();
    while let Ok(Some(row)) = rows.next().await {
        let mint = row.get::<String>(0).unwrap_or_default();
        let numbers = (1..row.column_count())
            .map(|index| row.get::<i64>(index).unwrap_or(0).max(0) as u64)
            .collect();
        sums.push((mint, numbers));
    }
    sums
}

/// The wallet's whole history: the invoices it made and the settlements it
/// paid, counted once per invoice.
pub async fn history_count(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    wallet: &str,
    payers: &[String],
) -> usize {
    // One placeholder per payer: the wallet first, then its session keys. An
    // empty list matches nothing, which is what a wallet with no keys has.
    let placeholders = if payers.is_empty() {
        "NULL".to_string()
    } else {
        (0..payers.len())
            .map(|index| format!("?{}", index + 4))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sql = format!(
        "SELECT COUNT(*) FROM ( \
           SELECT id FROM invoice_meta \
            WHERE seller = ?1 AND cluster = ?2 AND amount > 0 {LISTED} \
           UNION \
           SELECT invoice FROM settled_payments \
            WHERE endpoint = ?3 AND payer IN ({placeholders}) \
         )"
    );
    let mut values: Vec<libsql::Value> = vec![
        wallet.to_string().into(),
        cluster.to_string().into(),
        endpoint.to_string().into(),
    ];
    values.extend(
        payers
            .iter()
            .map(|payer| libsql::Value::Text(payer.clone())),
    );
    count(db, &sql, values).await
}

/// The payments one of the seller's shops took, which is the history narrowed
/// the same way its rows are.
pub async fn shop_history_count(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    user_id: &str,
    shop_id: &str,
) -> usize {
    let sql = format!(
        "SELECT COUNT(*) FROM invoice_meta \
         WHERE seller = ?1 AND cluster = ?2 AND amount > 0 {LISTED} {}",
        in_shop(3)
    );
    count(
        db,
        &sql,
        vec![
            wallet.to_string().into(),
            cluster.to_string().into(),
            shop_id.to_string().into(),
            user_id.to_string().into(),
        ],
    )
    .await
}

/// The single number a count statement answers. A read that fails is zero: the
/// page is still worth showing, and the feeds never read a count below it.
async fn count(db: &libsql::Database, sql: &str, values: Vec<libsql::Value>) -> usize {
    let read = async {
        let connection = db.connect()?;
        connection
            .query(sql, libsql::params_from_iter(values))
            .await
    }
    .await;
    let mut rows = match read {
        Ok(rows) => rows,
        Err(error) => {
            tracing::info!(%error, "history count was not readable");
            return 0;
        }
    };
    match rows.next().await {
        Ok(Some(row)) => row.get::<i64>(0).unwrap_or(0).max(0) as usize,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payments::db::invoices::remember_invoice;
    use crate::payments::db::settlements::store_settlement;
    use crate::payments::model::{SOL_CURRENCY, SOL_DECIMALS};
    use crate::payments::onchain::accounts::OnchainReceipt;
    use crate::payments::onchain::records::pending_record;
    use crate::payments::test_support::{random_pubkey, remote_test_db, temp_db};
    use crate::payments::PaymentOption;

    /// One settled payment between two wallets, at a known time.
    fn settled(
        invoice: Pubkey,
        at: i64,
        seller: Pubkey,
        payer: Pubkey,
        amount: u64,
        fee: Option<u64>,
        proceeds: Option<u64>,
    ) -> OnchainReceipt {
        OnchainReceipt {
            invoice,
            seller,
            reference: Pubkey::default(),
            mint: Pubkey::default(),
            amount,
            memo: String::new(),
            payer,
            created_at: at,
            settled_at: at,
            fee,
            seller_proceeds: proceeds,
            to_treasury: None,
            sponsor: None,
            signatures: None,
        }
    }

    /// An invoice row this API wrote, which is what a feed lists.
    async fn listed(db: &libsql::Database, invoice: Pubkey, seller: Pubkey, amount: u64) {
        let mut record = pending_record(invoice, "devnet".into(), "https://example".into());
        record.seller = seller.to_string();
        record.reference = Pubkey::default().to_string();
        record.options = vec![PaymentOption {
            currency: SOL_CURRENCY.to_string(),
            mint: String::new(),
            decimals: SOL_DECIMALS,
            amount,
            payment_pda: invoice.to_string(),
        }];
        remember_invoice(db, &record, None, None, None).await;
    }

    /// The figures are the whole history's: what the wallet kept, what the fees
    /// took and what it paid — and a row stored before the fee was kept still
    /// counts, by its price less the fee it knows. A sale the feed never lists
    /// stays out of them, so the figures and the count describe one set of rows.
    ///
    /// Every key and the endpoint are fresh, so the same body runs on the
    /// shared remote database without reading another run's rows.
    async fn totals_add_up_the_whole_history(db: &libsql::Database) {
        let wallet = random_pubkey();
        let buyer = random_pubkey();
        let other = random_pubkey();
        let endpoint = format!("https://totals-test-{}.invalid", random_pubkey());
        let (sold_logged, sold_old, bought, unlisted) = (
            random_pubkey(),
            random_pubkey(),
            random_pubkey(),
            random_pubkey(),
        );

        // Sold: one row with the fee and the proceeds logged, one older row
        // with neither. One it bought from someone else. And one sale with no
        // invoice row of ours, which no feed lists and no figure counts.
        listed(db, sold_logged, wallet, 1_000_000).await;
        listed(db, sold_old, wallet, 2_000_000).await;
        for receipt in [
            settled(
                sold_logged,
                1,
                wallet,
                buyer,
                1_000_000,
                Some(5_000),
                Some(990_000),
            ),
            settled(sold_old, 2, wallet, buyer, 2_000_000, None, None),
            settled(bought, 3, other, wallet, 3_000_000, None, None),
            settled(unlisted, 4, wallet, buyer, 4_000_000, None, None),
        ] {
            store_settlement(db, &endpoint, &receipt).await;
        }

        let payers = vec![wallet.to_string()];
        let totals = history_totals(db, &endpoint, "devnet", &wallet.to_string(), &payers).await;
        assert_eq!(
            totals.received.sol, 2_990_000,
            "the whole history's takings, including the row with no fee kept"
        );
        assert_eq!(
            totals.fees.sol, 10_000,
            "the gap between the price and what was kept: fee plus the receipt's rent"
        );
        assert_eq!(totals.spent.sol, 3_000_000, "what the wallet paid out");
        assert_eq!(
            history_count(db, &endpoint, "devnet", &wallet.to_string(), &payers).await,
            3,
            "the count reaches the same three payments the figures add up"
        );

        // A refund of a listed sale comes off what the history shows received;
        // the fee line stays what the settlement took.
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO refunds (id, invoice, endpoint, seller, buyer, currency, mint, \
                    amount, signature, note, user_id, shop_id, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'sol', '', 400000, ?6, '', '', '', 5)",
                libsql::params![
                    random_pubkey().to_string(),
                    sold_logged.to_string(),
                    endpoint.clone(),
                    wallet.to_string(),
                    buyer.to_string(),
                    random_pubkey().to_string(),
                ],
            )
            .await
            .expect("refund row");
        drop(connection);
        let refunded = history_totals(db, &endpoint, "devnet", &wallet.to_string(), &payers).await;
        assert_eq!(
            refunded.received.sol, 2_590_000,
            "a refund comes off what the history shows received"
        );
        assert_eq!(refunded.fees.sol, 10_000, "the fee is unchanged");
        assert_eq!(refunded.spent.sol, 3_000_000, "spending is unchanged");
    }

    /// A shop's page subtracts the refunds of its own payments from what it
    /// shows received.
    #[tokio::test]
    async fn shop_totals_subtract_refunds() {
        let (db, path) = temp_db().await;
        let shop = format!("shop-{}", random_pubkey());
        let user = format!("user-{}", random_pubkey());
        let wallet = random_pubkey();
        let buyer = random_pubkey();
        let invoice = random_pubkey();
        let endpoint = format!("https://shop-totals-{}.invalid", random_pubkey());

        let mut record = pending_record(invoice, "devnet".into(), endpoint.clone());
        record.seller = wallet.to_string();
        record.reference = Pubkey::default().to_string();
        record.options = vec![PaymentOption {
            currency: SOL_CURRENCY.to_string(),
            mint: String::new(),
            decimals: SOL_DECIMALS,
            amount: 1_000_000,
            payment_pda: invoice.to_string(),
        }];
        remember_invoice(&db, &record, Some(&user), None, Some(&shop)).await;
        store_settlement(
            &db,
            &endpoint,
            &settled(
                invoice,
                1,
                wallet,
                buyer,
                1_000_000,
                Some(5_000),
                Some(990_000),
            ),
        )
        .await;

        let before =
            shop_history_totals(&db, &endpoint, "devnet", &wallet.to_string(), &user, &shop).await;
        assert_eq!(before.received.sol, 990_000);

        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO refunds (id, invoice, endpoint, seller, buyer, currency, mint, \
                    amount, signature, note, user_id, shop_id, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'sol', '', 400000, ?6, '', ?7, ?8, 5)",
                libsql::params![
                    random_pubkey().to_string(),
                    invoice.to_string(),
                    endpoint.clone(),
                    wallet.to_string(),
                    buyer.to_string(),
                    random_pubkey().to_string(),
                    user.clone(),
                    shop.clone(),
                ],
            )
            .await
            .expect("refund row");
        drop(connection);

        let after =
            shop_history_totals(&db, &endpoint, "devnet", &wallet.to_string(), &user, &shop).await;
        assert_eq!(
            after.received.sol, 590_000,
            "the shop's received figure comes down by the refund"
        );
        assert_eq!(after.fees.sol, 10_000);

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn totals_add_up_the_whole_history_embedded() {
        let (db, path) = temp_db().await;
        totals_add_up_the_whole_history(&db).await;
        let _ = std::fs::remove_file(path);
    }

    /// The same history over the network driver production uses. The spent
    /// figure's statement has fewer columns than the received one's, and the
    /// remote row panics on a read past its last column where the embedded one
    /// errors: this is the test that holds the profile's history loading.
    #[tokio::test]
    async fn totals_add_up_the_whole_history_remote() {
        let Some(db) = remote_test_db().await else {
            return;
        };
        totals_add_up_the_whole_history(&db).await;
    }
}
