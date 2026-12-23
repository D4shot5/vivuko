#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::{Strategy, prop, prop_assert, prop_oneof, proptest};
    use vivuko_testing::{IdempotencyStore, Model, Outcome, Step, explore};

    fn begin(body: u8) -> Step {
        Step::Begin { key: 1, body }
    }

    fn play(steps: &[Step]) -> Vec<Outcome> {
        let mut model = Model::new();
        steps.iter().map(|step| model.apply(*step)).collect()
    }

    #[derive(Clone)]
    struct RunsTwiceAtOnce(Model);

    impl IdempotencyStore for RunsTwiceAtOnce {
        fn apply(&mut self, step: Step) -> Outcome {
            match self.0.apply(step) {
                Outcome::Busy => Outcome::Run,
                other => other,
            }
        }
    }

    #[derive(Clone)]
    struct ForgetsAnswers(Model);

    impl IdempotencyStore for ForgetsAnswers {
        fn apply(&mut self, step: Step) -> Outcome {
            let outcome = self.0.apply(step);
            if let Step::Finish { key } = step {
                self.0.apply(Step::Expire { key });
            }
            outcome
        }
    }

    fn steps() -> impl Strategy<Value = Vec<Step>> {
        let key = 0..2_u8;
        let step = prop_oneof![
            (key.clone(), 0..2_u8).prop_map(|(key, body)| Step::Begin { key, body }),
            key.clone().prop_map(|key| Step::Finish { key }),
            key.clone().prop_map(|key| Step::Crash { key }),
            key.prop_map(|key| Step::Expire { key }),
        ];
        prop::collection::vec(step, 0..40)
    }

    #[test]
    fn a_finished_call_is_replayed_and_another_body_is_refused() {
        let other_key = Step::Begin { key: 2, body: 7 };
        assert_eq!(
            play(&[
                begin(7),
                Step::Finish { key: 1 },
                begin(7),
                begin(8),
                begin(7),
                other_key
            ]),
            [
                Outcome::Run,
                Outcome::Finished,
                Outcome::Replay,
                Outcome::Mismatch,
                Outcome::Replay,
                Outcome::Run,
            ]
        );
    }

    #[test]
    fn a_second_call_waits_its_turn_while_the_first_still_runs() {
        assert_eq!(
            play(&[
                begin(7),
                begin(7),
                Step::Expire { key: 1 },
                begin(7),
                Step::Finish { key: 1 },
                begin(7),
            ]),
            [
                Outcome::Run,
                Outcome::Busy,
                Outcome::Ignored,
                Outcome::Busy,
                Outcome::Finished,
                Outcome::Replay,
            ]
        );
    }

    #[test]
    fn an_interrupted_call_may_run_again_but_a_finished_one_may_not() {
        assert_eq!(
            play(&[
                begin(7),
                Step::Crash { key: 1 },
                Step::Finish { key: 1 },
                begin(8),
                Step::Finish { key: 1 },
                Step::Crash { key: 1 },
                begin(8),
                Step::Expire { key: 1 },
                begin(8),
            ]),
            [
                Outcome::Run,
                Outcome::Released,
                Outcome::Ignored,
                Outcome::Run,
                Outcome::Finished,
                Outcome::Ignored,
                Outcome::Replay,
                Outcome::Released,
                Outcome::Run,
            ]
        );
    }

    #[test]
    fn no_order_of_steps_makes_the_model_run_a_call_twice() {
        let explored = explore(Model::new(), 8);
        assert_eq!(explored.double_run(), None);
        assert!(explored.states() >= 16, "{}", explored.states());
    }

    #[test]
    fn a_store_that_runs_a_call_twice_is_caught_with_the_shortest_steps() {
        let at_once = explore(RunsTwiceAtOnce(Model::new()), 6);
        let found = at_once.double_run().unwrap();
        assert!(
            matches!(found, [Step::Begin { key: a, .. }, Step::Begin { key: b, .. }] if a == b),
            "{found:?}"
        );

        let later = explore(ForgetsAnswers(Model::new()), 6);
        let found = later.double_run().unwrap();
        assert!(
            matches!(
                found,
                [Step::Begin { key: a, .. }, Step::Finish { key: b }, Step::Begin { key: c, .. }]
                    if a == b && b == c
            ),
            "{found:?}"
        );
    }

    proptest! {
        #[test]
        fn random_steps_never_finish_a_call_twice_within_its_lifetime(steps in steps()) {
            let mut model = Model::new();
            let mut finished: BTreeMap<u8, u32> = BTreeMap::new();
            for step in steps {
                let outcome = model.apply(step);
                match (step, outcome) {
                    (Step::Finish { key }, Outcome::Finished) => {
                        *finished.entry(key).or_default() += 1;
                    }
                    (Step::Expire { key }, Outcome::Released) => {
                        finished.remove(&key);
                    }
                    (Step::Begin { key, .. }, Outcome::Replay) => {
                        prop_assert!(finished.contains_key(&key));
                    }
                    _ => {}
                }
                prop_assert!(finished.values().all(|count| *count == 1));
            }
        }
    }
}
