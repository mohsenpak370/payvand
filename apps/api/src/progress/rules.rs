//! XP values, daily limits, UTC-day windows, levels, badges and the
//! self-payment check — pure rules with no database access.

use serde::Serialize;

/// Seconds in one UTC day, the window the daily limits count.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// How many rewarded buyer payments one UTC day may count.
pub const DAILY_BUYER_PAYMENT_LIMIT: i64 = 3;
/// How many rewarded seller sales one UTC day may count.
pub const DAILY_SELLER_SALE_LIMIT: i64 = 5;

/// The kind of useful action a progress event records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    WalletLinked,
    ShopCreated,
    ProductAdded,
    ReusableCreated,
    BuyerPayment,
    SellerSale,
    RefundIssued,
}

impl EventKind {
    /// The value stored in `progress_events.kind`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WalletLinked => "wallet_linked",
            Self::ShopCreated => "shop_created",
            Self::ProductAdded => "product_added",
            Self::ReusableCreated => "reusable_created",
            Self::BuyerPayment => "buyer_payment",
            Self::SellerSale => "seller_sale",
            Self::RefundIssued => "refund_issued",
        }
    }

    /// The XP one event gives. A refund records the badge only: no points and
    /// no reversal of the payment's points.
    pub const fn points(self) -> i64 {
        match self {
            Self::WalletLinked => 20,
            Self::ShopCreated => 20,
            Self::ProductAdded => 10,
            Self::ReusableCreated => 10,
            Self::BuyerPayment => 10,
            Self::SellerSale => 15,
            Self::RefundIssued => 0,
        }
    }

    /// The rewarded events allowed per UTC day, when this kind is limited.
    pub const fn daily_limit(self) -> Option<i64> {
        match self {
            Self::BuyerPayment => Some(DAILY_BUYER_PAYMENT_LIMIT),
            Self::SellerSale => Some(DAILY_SELLER_SALE_LIMIT),
            _ => None,
        }
    }
}

/// One level and the XP it starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Level {
    pub number: i64,
    pub key: &'static str,
    pub min_xp: i64,
}

/// The six levels, lowest first.
pub const LEVELS: [Level; 6] = [
    Level {
        number: 1,
        key: "newcomer",
        min_xp: 0,
    },
    Level {
        number: 2,
        key: "starter",
        min_xp: 50,
    },
    Level {
        number: 3,
        key: "regular",
        min_xp: 150,
    },
    Level {
        number: 4,
        key: "pro",
        min_xp: 350,
    },
    Level {
        number: 5,
        key: "champion",
        min_xp: 700,
    },
    Level {
        number: 6,
        key: "legend",
        min_xp: 1200,
    },
];

/// The level a total XP reaches: the highest level whose minimum it meets.
/// Exactly on a threshold is that level, not the one below.
pub fn level_for_xp(xp: i64) -> Level {
    LEVELS
        .iter()
        .rev()
        .find(|level| xp >= level.min_xp)
        .copied()
        .unwrap_or(LEVELS[0])
}

/// The level after `level`, or `None` at the top level.
pub fn next_level(level: Level) -> Option<Level> {
    LEVELS
        .iter()
        .find(|next| next.number == level.number + 1)
        .copied()
}

/// The UTC day around `timestamp`, as `[start, end)` in unix seconds.
pub fn utc_day_bounds(timestamp: i64) -> (i64, i64) {
    let start = timestamp.div_euclid(SECONDS_PER_DAY) * SECONDS_PER_DAY;
    (start, start + SECONDS_PER_DAY)
}

/// A badge and the event count that earns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgeDef {
    pub key: &'static str,
    pub kind: EventKind,
    pub target: i64,
}

/// The version 1 badges, in display order.
pub const BADGES: [BadgeDef; 9] = [
    BadgeDef {
        key: "wallet_ready",
        kind: EventKind::WalletLinked,
        target: 1,
    },
    BadgeDef {
        key: "open_for_business",
        kind: EventKind::ShopCreated,
        target: 1,
    },
    BadgeDef {
        key: "menu_ready",
        kind: EventKind::ProductAdded,
        target: 1,
    },
    BadgeDef {
        key: "code_maker",
        kind: EventKind::ReusableCreated,
        target: 1,
    },
    BadgeDef {
        key: "first_payment",
        kind: EventKind::BuyerPayment,
        target: 1,
    },
    BadgeDef {
        key: "regular_payer",
        kind: EventKind::BuyerPayment,
        target: 10,
    },
    BadgeDef {
        key: "first_sale",
        kind: EventKind::SellerSale,
        target: 1,
    },
    BadgeDef {
        key: "busy_counter",
        kind: EventKind::SellerSale,
        target: 10,
    },
    BadgeDef {
        key: "refund_given",
        kind: EventKind::RefundIssued,
        target: 1,
    },
];

/// Whether a payment's two sides are the same account or the same wallet.
/// Such a payment earns nothing for either side.
pub fn is_self_payment(
    buyer_account: Option<&str>,
    buyer_wallet: Option<&str>,
    seller_account: Option<&str>,
    seller_wallet: Option<&str>,
) -> bool {
    fn same(left: Option<&str>, right: Option<&str>) -> bool {
        match (left, right) {
            (Some(left), Some(right)) => {
                let left = left.trim();
                let right = right.trim();
                !left.is_empty() && left == right
            }
            _ => false,
        }
    }
    same(buyer_account, seller_account) || same(buyer_wallet, seller_wallet)
}
