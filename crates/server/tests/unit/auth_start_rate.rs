use super::*;

#[test]
fn five_starts_and_twenty_callbacks_per_browser_in_five_minutes_from_the_first() {
    let mut rate = StartRate::default();
    for _ in 0..5 {
        assert!(rate.permit([1; 32], false, 100));
    }
    assert!(!rate.permit([1; 32], false, 399));
    for _ in 0..20 {
        assert!(rate.permit([1; 32], true, 100));
    }
    assert!(!rate.permit([1; 32], true, 100));
    assert!(rate.permit([2; 32], false, 100));
    assert!(rate.permit([1; 32], false, 400));
}

#[test]
fn a_full_table_refuses_new_browsers_and_a_clock_going_back_drops_later_windows() {
    let mut rate = StartRate::default();
    for key in 0..CAPACITY {
        let mut browser = [0; 32];
        browser[..8].copy_from_slice(&(key as u64).to_le_bytes());
        assert!(rate.permit(browser, false, 100));
    }
    assert!(!rate.permit([0xff; 32], false, 100));
    assert!(rate.permit([0xff; 32], false, 99));
}

#[test]
fn old_windows_are_swept_once_a_second_however_many_requests_come_in_it() {
    let mut rate = StartRate::default();
    for now in 1..=3 {
        for key in 0..100u8 {
            assert!(rate.permit([key; 32], true, now));
        }
    }
    assert_eq!(rate.sweeps, 3);
}
