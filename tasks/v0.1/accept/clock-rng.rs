#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::thread;
    use std::time::Duration;

    use vivuko::rand::Rng;
    use vivuko::time::{Clock, Timestamp};
    use vivuko_testing::FakeClock;

    fn at(text: &str) -> Timestamp {
        Timestamp::parse(text).unwrap()
    }

    fn numbers(seed: u64) -> Vec<u64> {
        let mut rng = Rng::seeded(seed);
        (0..1000).map(|_| rng.next_u64()).collect()
    }

    #[test]
    fn time_stands_still_until_the_test_moves_it() {
        let fake = FakeClock::at(at("2028-02-28T23:59:30Z"));
        let clock: &dyn Clock = &fake;
        assert_eq!(clock.now(), at("2028-02-28T23:59:30Z"));
        assert_eq!(clock.now(), at("2028-02-28T23:59:30Z"));

        fake.advance(Duration::from_secs(30));
        assert_eq!(clock.now(), at("2028-02-29T00:00:00Z"));
    }

    #[test]
    fn every_part_of_the_app_sees_a_step_made_on_any_copy_of_the_clock() {
        let clock = FakeClock::at(at("2027-01-01T00:00:00Z"));
        thread::scope(|scope| {
            for _ in 0..8 {
                let copy = clock.clone();
                scope.spawn(move || {
                    for _ in 0..450 {
                        copy.advance(Duration::from_secs(1));
                    }
                });
            }
        });
        assert_eq!(clock.now(), at("2027-01-01T01:00:00Z"));
    }

    #[test]
    fn the_same_seed_repeats_the_same_numbers_and_another_seed_does_not() {
        let first = numbers(7);
        assert_eq!(first, numbers(7));

        let both: BTreeSet<u64> = first.iter().copied().chain(numbers(8)).collect();
        assert_eq!(both.len(), 2000);
        assert_eq!(first.iter().fold(0, |bits, number| bits | number), u64::MAX);
        assert_eq!(first.iter().fold(u64::MAX, |bits, number| bits & number), 0);
    }

    #[test]
    fn a_time_is_read_with_its_offset_and_kept_in_utc() {
        let utc = at("2027-03-28T01:30:00Z");
        assert_eq!(at("2027-03-28T03:30:00+02:00"), utc);
        assert_eq!(at("2027-03-27T20:30:00-05:00"), utc);
    }

    #[test]
    fn text_that_is_no_exact_moment_is_not_read_as_a_time() {
        let read: Vec<&str> = [
            "",
            "yesterday",
            "2027-02-29T00:00:00Z",
            "2027-01-01T25:00:00Z",
            "2027-01-01",
            "2027-01-01T00:00:00",
            "2027-01-01T00:00:00Z; drop table posts",
        ]
        .into_iter()
        .filter(|text| Timestamp::parse(text).is_ok())
        .collect();
        assert_eq!(read, Vec::<&str>::new());
    }

    #[test]
    fn a_time_too_far_away_is_none_and_never_a_wrong_date() {
        let start = at("2027-12-31T23:59:59Z");
        assert_eq!(
            start.plus(Duration::from_secs(1)),
            Some(at("2028-01-01T00:00:00Z"))
        );
        assert_eq!(start.plus(Duration::MAX), None);
    }
}
