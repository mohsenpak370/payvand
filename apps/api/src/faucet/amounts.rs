//! Where starter tokens are handed out, and how many.

/// 0.5 SOL, which covers hundreds of network fees and the small rents a wallet
/// pays for its own token accounts.
const DEFAULT_SOL_LAMPORTS: u64 = 500_000_000;
/// 10 tokens, six decimals: enough for several invoices in either stablecoin.
const DEFAULT_TOKEN_BASE_UNITS: u64 = 10 * 1_000_000;
/// 10 tokens for a kids wallet (plan 0035), in the one stablecoin the child
/// picked and with no SOL: the relayer pays the fees of kids payments.
pub(super) const KIDS_TOKEN_BASE_UNITS: u64 = 10 * 1_000_000;
/// Kids claims a day when `KIDS_FAUCET_DAILY_CLAIMS` is not set.
const DEFAULT_KIDS_DAILY_CLAIMS: u64 = 50;

/// Start tokens are a test-network feature, full stop. A local validator is the
/// other place they make sense; everything else is a real chain.
pub(crate) fn hands_out(cluster: &str) -> bool {
    matches!(cluster, "devnet" | "localnet")
}

fn amount_from_env(name: &str, fallback: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(fallback)
}

pub(crate) fn sol_lamports() -> u64 {
    amount_from_env("FAUCET_SOL_LAMPORTS", DEFAULT_SOL_LAMPORTS)
}

pub(crate) fn token_base_units() -> u64 {
    amount_from_env("FAUCET_TOKEN_BASE_UNITS", DEFAULT_TOKEN_BASE_UNITS)
}

/// How many kids wallets may claim in one UTC day, over the whole deployment.
/// No account stands behind one, so this cap is what bounds the treasury. Zero
/// closes kids claims, and so does a value that is not a number.
pub(super) fn kids_daily_claims() -> u64 {
    daily_claims(std::env::var("KIDS_FAUCET_DAILY_CLAIMS").ok().as_deref())
}

fn daily_claims(setting: Option<&str>) -> u64 {
    match setting.map(str::trim) {
        None | Some("") => DEFAULT_KIDS_DAILY_CLAIMS,
        Some(value) => value.parse().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests;
