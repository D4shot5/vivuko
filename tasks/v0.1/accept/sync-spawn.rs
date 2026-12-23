#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::sync::mpsc::error::TrySendError;
    use tokio::sync::oneshot;
    use tokio::task::yield_now;
    use tokio::time::Instant;
    use vivuko::sync::{Drained, Mutex, Tasks, channel, spawn};

    const BUDGET: Duration = Duration::from_secs(25);

    fn counts(drained: &Drained) -> (usize, usize, usize) {
        (drained.finished(), drained.cancelled(), drained.panicked())
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_waits_for_a_task_that_is_still_running() {
        let tasks = Tasks::new();
        let (open, gate) = oneshot::channel::<()>();
        let sent = Arc::new(AtomicUsize::new(0));
        let mails = Arc::clone(&sent);
        tasks
            .run(async {
                spawn(async move {
                    gate.await.unwrap();
                    mails.fetch_add(1, Ordering::SeqCst);
                });
            })
            .await;

        let (drained, ()) = tokio::join!(tasks.drain(BUDGET), async {
            yield_now().await;
            assert_eq!(sent.load(Ordering::SeqCst), 0);
            open.send(()).unwrap();
        });

        assert_eq!(sent.load(Ordering::SeqCst), 1);
        assert_eq!(counts(&drained), (1, 0, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn a_task_that_never_ends_is_cancelled_when_the_time_for_shutdown_is_over() {
        let tasks = Tasks::new();
        let connection = Arc::new(());
        let held = Arc::clone(&connection);
        tasks
            .run(async {
                spawn(async move {
                    pending::<()>().await;
                    drop(held);
                });
            })
            .await;

        let start = Instant::now();
        let drained = tasks.drain(BUDGET).await;

        assert_eq!(start.elapsed().as_secs(), BUDGET.as_secs());
        assert_eq!(counts(&drained), (0, 1, 0));
        assert_eq!(Arc::strong_count(&connection), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_task_started_by_another_task_is_finished_too() {
        let tasks = Tasks::new();
        let done = Arc::new(AtomicUsize::new(0));
        let (outer, inner) = (Arc::clone(&done), Arc::clone(&done));
        tasks
            .run(async {
                spawn(async move {
                    yield_now().await;
                    spawn(async move {
                        yield_now().await;
                        inner.fetch_add(1, Ordering::SeqCst);
                    });
                    outer.fetch_add(1, Ordering::SeqCst);
                });
            })
            .await;

        let drained = tasks.drain(BUDGET).await;

        assert_eq!(done.load(Ordering::SeqCst), 2);
        assert_eq!(counts(&drained), (2, 0, 0));
    }

    #[tokio::test(start_paused = true)]
    async fn a_task_that_panics_does_not_stop_the_others() {
        let tasks = Tasks::new();
        let done = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&done);
        tasks
            .run(async {
                spawn(async { panic!("this one is broken") });
                spawn(async move {
                    yield_now().await;
                    seen.fetch_add(1, Ordering::SeqCst);
                });
            })
            .await;

        let drained = tasks.drain(BUDGET).await;

        assert_eq!(done.load(Ordering::SeqCst), 1);
        assert_eq!(counts(&drained), (1, 0, 1));
    }

    #[tokio::test]
    async fn a_full_queue_refuses_the_next_item_instead_of_growing() {
        let (sender, mut receiver) = channel(2);
        assert_eq!(sender.try_send(1), Ok(()));
        assert_eq!(sender.try_send(2), Ok(()));
        assert_eq!(sender.try_send(3), Err(TrySendError::Full(3)));

        assert_eq!(receiver.recv().await, Some(1));
        assert_eq!(sender.try_send(4), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_lock_held_while_its_task_waits_loses_no_change() {
        let tasks = Tasks::new();
        let likes = Arc::new(Mutex::new(0));
        tasks
            .run(async {
                for _ in 0..10 {
                    let likes = Arc::clone(&likes);
                    spawn(async move {
                        let mut likes = likes.lock().await;
                        let before = *likes;
                        yield_now().await;
                        *likes = before + 1;
                    });
                }
            })
            .await;

        let drained = tasks.drain(BUDGET).await;

        assert_eq!(counts(&drained), (10, 0, 0));
        assert_eq!(*likes.lock().await, 10);
    }
}
