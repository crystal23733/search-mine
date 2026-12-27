use super::*;
use uuid::Uuid;

#[test]
fn five_a_second_per_session_and_per_account_then_the_next_second_starts_afresh() {
    let mut rate = report_rate(4);
    let account = Uuid::from_u128(1);
    for _ in 0..5 {
        assert_eq!(rate.session([1; 32], 10), Ok(()));
        assert_eq!(rate.account(account, 10), Ok(()));
    }
    assert_eq!(rate.session([1; 32], 10), Err(Slowed::Limited));
    assert_eq!(rate.account(account, 10), Err(Slowed::Limited));
    // Someone else is not slowed by it.
    assert_eq!(rate.session([2; 32], 10), Ok(()));
    assert_eq!(rate.session([1; 32], 11), Ok(()));
    assert_eq!(rate.account(account, 11), Ok(()));
}

#[test]
fn a_full_table_or_a_clock_going_back_refuses_instead_of_letting_through() {
    let mut rate = report_rate(2);
    assert_eq!(rate.session([1; 32], 10), Ok(()));
    assert_eq!(rate.session([2; 32], 10), Ok(()));
    assert_eq!(rate.session([3; 32], 10), Err(Slowed::Unavailable));
    // Last second's entries make room.
    assert_eq!(rate.session([3; 32], 11), Ok(()));
    assert_eq!(rate.session([4; 32], 9), Err(Slowed::Unavailable));
    assert_eq!(
        rate.account(Uuid::from_u128(1), 9),
        Err(Slowed::Unavailable)
    );
}
