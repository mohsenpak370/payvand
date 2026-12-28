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
    /// One product, where `ProductAdded` is a shop's first one.
    ProductCreated,
    /// A monthly allowance was seen open on chain for the linked wallet.
    AllowanceSet,
    /// The starter tokens were sent to the account's wallet.
    AirdropReceived,
    /// One guide of the Learn section was opened, whatever its language.
    LearnGuideRead,
    /// The terms or the privacy page was opened.
    LegalPageRead,
    /// A shop's customer page was given another look.
    ShopDesigned,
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
            Self::ProductCreated => "product_created",
            Self::AllowanceSet => "allowance_set",
            Self::AirdropReceived => "airdrop_received",
            Self::LearnGuideRead => "learn_guide_read",
            Self::LegalPageRead => "legal_page_read",
            Self::ShopDesigned => "shop_designed",
        }
    }

    /// The XP one event gives. A refund records the badge only: no points and
    /// no reversal of the payment's points. The kinds that only count toward a
    /// badge give none either; a page visit is the browser's word, so it must
    /// never be worth points.
    pub const fn points(self) -> i64 {
        match self {
            Self::WalletLinked => 20,
            Self::ShopCreated => 20,
            Self::ProductAdded => 10,
            Self::ReusableCreated => 10,
            Self::BuyerPayment => 10,
            Self::SellerSale => 15,
            Self::RefundIssued
            | Self::ProductCreated
            | Self::AllowanceSet
            | Self::AirdropReceived
            | Self::LearnGuideRead
            | Self::LegalPageRead
            | Self::ShopDesigned => 0,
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

/// The guides of the Learn section, by the slug every language shares. A visit
/// to anything else is refused, and "read them all" means this many. A test
/// compares the list with the web app's content folder.
pub const LEARN_GUIDES: [&str; 23] = [
    "alpenglow-internals",
    "checking-before-you-sign",
    "how-a-transaction-works",
    "how-the-ledger-works",
    "if-your-phone-is-lost",
    "monthly-allowance-explained",
    "paying-with-a-wallet",
    "proof-of-stake-and-validators",
    "protecting-your-seed-phrase",
    "spotting-crypto-scams",
    "stablecoins-explained",
    "switch-to-devnet",
    "test-money-on-devnet",
    "the-account-model",
    "two-wallets",
    "what-a-payment-costs",
    "what-is-a-blockchain",
    "what-is-a-crypto-wallet",
    "what-is-a-fee",
    "what-is-crypto",
    "what-is-solana",
    "what-payvand-adds-to-a-wallet",
    "when-is-a-payment-final",
];

/// The pages the "read the fine print" badge asks for.
pub const LEGAL_PAGES: [&str; 2] = ["terms", "privacy"];

/// The event a visit to `page` records, with its source key: `terms`,
/// `privacy` or `learn/<slug>`. `None` for a page no badge counts.
pub fn page_event(page: &str) -> Option<(EventKind, &'static str)> {
    if let Some(slug) = page.strip_prefix("learn/") {
        return LEARN_GUIDES
            .iter()
            .find(|known| **known == slug)
            .map(|known| (EventKind::LearnGuideRead, *known));
    }
    LEGAL_PAGES
        .iter()
        .find(|known| **known == page)
        .map(|known| (EventKind::LegalPageRead, *known))
}

/// One level and the XP it starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Level {
    pub number: i64,
    pub key: &'static str,
    pub min_xp: i64,
}

/// The seven levels, lowest first.
pub const LEVELS: [Level; 7] = [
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
        key: "veteran",
        min_xp: 500,
    },
    Level {
        number: 6,
        key: "champion",
        min_xp: 700,
    },
    Level {
        number: 7,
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

/// How a badge is earned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeRule {
    /// Repeat an event kind until its count reaches `target`.
    Events { kind: EventKind, target: i64 },
    /// Own an account created before this unix time.
    JoinedBefore(i64),
}

/// A badge and the rule that earns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgeDef {
    pub key: &'static str,
    pub rule: BadgeRule,
}

impl BadgeDef {
    /// The count that earns the badge. A "joined before" badge needs one account.
    pub fn target(&self) -> i64 {
        match self.rule {
            BadgeRule::Events { target, .. } => target,
            BadgeRule::JoinedBefore(_) => 1,
        }
    }
}

/// 2027-04-01 00:00:00 UTC. Accounts created before this time are early adopters.
pub const EARLY_ADOPTER_UNTIL: i64 = 1_806_537_600;

/// Every badge, in display order.
pub const BADGES: [BadgeDef; 22] = [
    BadgeDef {
        key: "wallet_ready",
        rule: BadgeRule::Events {
            kind: EventKind::WalletLinked,
            target: 1,
        },
    },
    BadgeDef {
        key: "open_for_business",
        rule: BadgeRule::Events {
            kind: EventKind::ShopCreated,
            target: 1,
        },
    },
    BadgeDef {
        key: "menu_ready",
        rule: BadgeRule::Events {
            kind: EventKind::ProductAdded,
            target: 1,
        },
    },
    BadgeDef {
        key: "full_shelf",
        rule: BadgeRule::Events {
            kind: EventKind::ProductCreated,
            target: 10,
        },
    },
    BadgeDef {
        key: "shop_designer",
        rule: BadgeRule::Events {
            kind: EventKind::ShopDesigned,
            target: 1,
        },
    },
    BadgeDef {
        key: "code_maker",
        rule: BadgeRule::Events {
            kind: EventKind::ReusableCreated,
            target: 1,
        },
    },
    BadgeDef {
        key: "first_payment",
        rule: BadgeRule::Events {
            kind: EventKind::BuyerPayment,
            target: 1,
        },
    },
    BadgeDef {
        key: "regular_payer",
        rule: BadgeRule::Events {
            kind: EventKind::BuyerPayment,
            target: 10,
        },
    },
    BadgeDef {
        key: "hundred_payer",
        rule: BadgeRule::Events {
            kind: EventKind::BuyerPayment,
            target: 100,
        },
    },
    BadgeDef {
        key: "thousand_payer",
        rule: BadgeRule::Events {
            kind: EventKind::BuyerPayment,
            target: 1000,
        },
    },
    BadgeDef {
        key: "first_sale",
        rule: BadgeRule::Events {
            kind: EventKind::SellerSale,
            target: 1,
        },
    },
    BadgeDef {
        key: "busy_counter",
        rule: BadgeRule::Events {
            kind: EventKind::SellerSale,
            target: 10,
        },
    },
    BadgeDef {
        key: "hundred_sales",
        rule: BadgeRule::Events {
            kind: EventKind::SellerSale,
            target: 100,
        },
    },
    BadgeDef {
        key: "thousand_sales",
        rule: BadgeRule::Events {
            kind: EventKind::SellerSale,
            target: 1000,
        },
    },
    BadgeDef {
        key: "refund_given",
        rule: BadgeRule::Events {
            kind: EventKind::RefundIssued,
            target: 1,
        },
    },
    BadgeDef {
        key: "allowance_set",
        rule: BadgeRule::Events {
            kind: EventKind::AllowanceSet,
            target: 1,
        },
    },
    BadgeDef {
        key: "airdrop_received",
        rule: BadgeRule::Events {
            kind: EventKind::AirdropReceived,
            target: 1,
        },
    },
    BadgeDef {
        key: "first_lesson",
        rule: BadgeRule::Events {
            kind: EventKind::LearnGuideRead,
            target: 1,
        },
    },
    BadgeDef {
        key: "keen_reader",
        rule: BadgeRule::Events {
            kind: EventKind::LearnGuideRead,
            target: 10,
        },
    },
    BadgeDef {
        key: "learn_graduate",
        rule: BadgeRule::Events {
            kind: EventKind::LearnGuideRead,
            target: LEARN_GUIDES.len() as i64,
        },
    },
    BadgeDef {
        key: "fine_print",
        rule: BadgeRule::Events {
            kind: EventKind::LegalPageRead,
            target: LEGAL_PAGES.len() as i64,
        },
    },
    BadgeDef {
        key: "early_adopter",
        rule: BadgeRule::JoinedBefore(EARLY_ADOPTER_UNTIL),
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
