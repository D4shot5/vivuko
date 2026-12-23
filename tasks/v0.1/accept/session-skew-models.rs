#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use vivuko_testing::models::{
        Change, PageModel, PageOutcome, PageServer, PageStep, SessionModel, SessionOutcome,
        SessionStep, SessionStore, explore_pages, explore_sessions,
    };

    #[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
    struct KeepsOldIds {
        sessions: SessionModel,
        old: BTreeMap<u8, u8>,
    }

    impl SessionStore for KeepsOldIds {
        fn apply(&mut self, step: SessionStep) -> SessionOutcome {
            let outcome = self.sessions.apply(step);
            match (step, outcome) {
                (SessionStep::LogIn { with, user }, SessionOutcome::Issued(_)) => {
                    self.old.insert(with, user);
                    outcome
                }
                (SessionStep::Read { with }, SessionOutcome::Refused) => self
                    .old
                    .get(&with)
                    .map_or(outcome, |user| SessionOutcome::User(*user)),
                _ => outcome,
            }
        }
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
    struct NeverReloads(PageModel);

    impl PageServer for NeverReloads {
        fn apply(&mut self, step: PageStep) -> PageOutcome {
            match self.0.apply(step) {
                PageOutcome::Reload { .. } => PageOutcome::Served,
                outcome => outcome,
            }
        }
    }

    fn sessions(steps: &[SessionStep]) -> Vec<SessionOutcome> {
        let mut model = SessionModel::default();
        steps.iter().map(|step| model.apply(*step)).collect()
    }

    fn pages(steps: &[PageStep]) -> Vec<PageOutcome> {
        let mut model = PageModel::default();
        steps.iter().map(|step| model.apply(*step)).collect()
    }

    #[test]
    fn a_session_id_from_before_a_login_never_works_after_it() {
        let outcomes = sessions(&[
            SessionStep::Visit,
            SessionStep::Read { with: 0 },
            SessionStep::LogIn { with: 0, user: 1 },
            SessionStep::Read { with: 0 },
            SessionStep::LogIn { with: 0, user: 2 },
            SessionStep::Read { with: 1 },
            SessionStep::LogIn { with: 1, user: 2 },
            SessionStep::Read { with: 1 },
            SessionStep::Read { with: 2 },
        ]);
        assert_eq!(
            outcomes,
            [
                SessionOutcome::Issued(0),
                SessionOutcome::Anonymous,
                SessionOutcome::Issued(1),
                SessionOutcome::Refused,
                SessionOutcome::Refused,
                SessionOutcome::User(1),
                SessionOutcome::Issued(2),
                SessionOutcome::Refused,
                SessionOutcome::User(2),
            ]
        );
    }

    #[test]
    fn a_session_that_ended_or_was_never_given_out_is_refused() {
        let outcomes = sessions(&[
            SessionStep::Read { with: 0 },
            SessionStep::Visit,
            SessionStep::LogIn { with: 0, user: 1 },
            SessionStep::LogOut { with: 1 },
            SessionStep::Read { with: 1 },
            SessionStep::Visit,
            SessionStep::LogIn { with: 2, user: 1 },
            SessionStep::Expire { with: 3 },
            SessionStep::Read { with: 3 },
        ]);
        assert_eq!(
            outcomes,
            [
                SessionOutcome::Refused,
                SessionOutcome::Issued(0),
                SessionOutcome::Issued(1),
                SessionOutcome::Ended,
                SessionOutcome::Refused,
                SessionOutcome::Issued(2),
                SessionOutcome::Issued(3),
                SessionOutcome::Ended,
                SessionOutcome::Refused,
            ]
        );
    }

    #[test]
    fn trying_every_order_of_steps_finds_a_store_that_keeps_old_ids() {
        let planned = explore_sessions::<SessionModel>(6);
        assert_eq!(planned.broken, None);
        assert!(planned.states > 100, "only {} states", planned.states);

        let broken = explore_sessions::<KeepsOldIds>(6).broken.unwrap();
        assert_eq!(broken.len(), 3, "{broken:?}");
        assert_eq!(broken[0], SessionStep::Visit);
        assert!(matches!(broken[1], SessionStep::LogIn { with: 0, .. }));
        assert_eq!(broken[2], SessionStep::Read { with: 0 });
    }

    #[test]
    fn an_old_page_works_until_its_function_changes_and_then_reloads_with_its_form() {
        let outcomes = pages(&[
            PageStep::Open,
            PageStep::Submit,
            PageStep::Deploy(Change::Nothing),
            PageStep::Submit,
            PageStep::Deploy(Change::Function),
            PageStep::Submit,
            PageStep::Submit,
        ]);
        assert_eq!(
            outcomes,
            [
                PageOutcome::Done,
                PageOutcome::Served,
                PageOutcome::Done,
                PageOutcome::Served,
                PageOutcome::Done,
                PageOutcome::Reload {
                    status: 409,
                    form_kept: true
                },
                PageOutcome::Served,
            ]
        );
    }

    #[test]
    fn an_old_wire_version_works_until_its_window_ends_or_a_second_one_ships() {
        let reload = PageOutcome::Reload {
            status: 409,
            form_kept: true,
        };
        let window_ends = pages(&[
            PageStep::Open,
            PageStep::Deploy(Change::Wire),
            PageStep::Submit,
            PageStep::EndWindow,
            PageStep::Submit,
        ]);
        assert_eq!(window_ends[2], PageOutcome::Served);
        assert_eq!(window_ends[4], reload);

        let second_version = pages(&[
            PageStep::Open,
            PageStep::Deploy(Change::Wire),
            PageStep::Deploy(Change::Wire),
            PageStep::Submit,
        ]);
        assert_eq!(second_version[3], reload);
    }

    #[test]
    fn trying_every_order_of_steps_finds_a_server_that_runs_a_changed_function_for_an_old_page() {
        let planned = explore_pages::<PageModel>(6);
        assert_eq!(planned.broken, None);
        assert!(planned.states > 4, "only {} states", planned.states);

        let broken = explore_pages::<NeverReloads>(6).broken.unwrap();
        assert_eq!(
            broken,
            [
                PageStep::Open,
                PageStep::Deploy(Change::Function),
                PageStep::Submit
            ]
        );
    }
}
