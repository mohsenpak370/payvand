//! The English name each badge's NFT carries on chain. The app's own names are
//! translated; a token has one name, and a test keeps it equal to the English
//! text people see in the app.

const NAMES: &[(&str, &str)] = &[
    ("wallet_ready", "Wallet ready"),
    ("open_for_business", "Open for business"),
    ("menu_ready", "Menu ready"),
    ("shop_designer", "Shop designer"),
    ("code_maker", "Code maker"),
    ("first_payment", "First payment"),
    ("regular_payer", "Regular payer"),
    ("hundred_payer", "Hundred payments"),
    ("thousand_payer", "Thousand payments"),
    ("first_sale", "First sale"),
    ("busy_counter", "Busy counter"),
    ("refund_given", "Refund given"),
    ("full_shelf", "Full shelf"),
    ("hundred_sales", "Hundred sales"),
    ("thousand_sales", "Thousand sales"),
    ("allowance_set", "Allowance set"),
    ("airdrop_received", "Airdrop received"),
    ("first_lesson", "First lesson"),
    ("keen_reader", "Keen reader"),
    ("learn_graduate", "Learn graduate"),
    ("fine_print", "Fine print"),
    ("early_adopter", "Early adopter"),
];

pub(super) fn badge_name(key: &str) -> Option<&'static str> {
    NAMES
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, name)| *name)
}
