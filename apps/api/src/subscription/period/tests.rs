use super::*;

#[test]
fn access_stays_open_during_the_seven_day_grace_window() {
    let expiry = 1_000_000;

    assert_eq!(access_at(0, expiry), ShopAccess::NotSubscribed);
    assert_eq!(access_at(expiry + 1, expiry), ShopAccess::Active);
    assert_eq!(access_at(expiry, expiry), ShopAccess::Grace);
    assert_eq!(
        access_at(expiry - 1, expiry),
        ShopAccess::Grace,
        "the last second of grace still allows shop actions"
    );
    assert_eq!(
        access_at(expiry - GRACE_SECS, expiry),
        ShopAccess::Expired,
        "the grace window closes after exactly seven days"
    );

    assert!(ShopAccess::Active.allows_shops());
    assert!(ShopAccess::Grace.allows_shops());
    assert!(!ShopAccess::Expired.allows_shops());
    assert!(!ShopAccess::NotSubscribed.allows_shops());

    assert!(!ShopAccess::Active.is_expired());
    assert!(ShopAccess::Grace.is_expired());
    assert!(ShopAccess::Expired.is_expired());
}

#[test]
fn grace_end_is_derived_only_from_a_real_paid_period() {
    assert_eq!(grace_until(0), 0);
    assert_eq!(grace_until(2_000_000), 2_000_000 + GRACE_SECS);
}
