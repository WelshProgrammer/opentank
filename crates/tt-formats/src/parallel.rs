//! Running independent work across threads with the outcome of running it in order.

use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

/// Runs `work` on every item across the thread pool and gives the results in the order of the
/// items.
///
/// # Errors
///
/// The position and the error of the earliest item that fails, whichever thread got to a
/// failure first. Items after a failure may be skipped.
pub fn try_map<T, U, E>(
    items: &[T],
    work: impl Fn(usize, &T) -> Result<U, E> + Sync,
) -> Result<Vec<U>, (usize, E)>
where
    T: Sync,
    U: Send,
    E: Send,
{
    let earliest_failure = AtomicUsize::new(usize::MAX);
    let outcomes: Vec<Option<Result<U, (usize, E)>>> = items
        .par_iter()
        .enumerate()
        .map(|(index, item)| {
            if index > earliest_failure.load(Ordering::Relaxed) {
                return None;
            }
            let outcome = work(index, item).map_err(|error| (index, error));
            if outcome.is_err() {
                earliest_failure.fetch_min(index, Ordering::Relaxed);
            }
            Some(outcome)
        })
        .collect();
    outcomes.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<u32> = (0..1000).collect();
        let doubled = try_map(&items, |_, item| Ok::<_, ()>(item * 2)).unwrap();
        assert_eq!(doubled, items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert_eq!(try_map(&[], |_, item: &u8| Ok::<_, ()>(*item)), Ok(Vec::new()));
    }

    #[test]
    fn the_earliest_failure_is_the_one_reported() {
        let items: Vec<u32> = (0..1000).collect();
        for _ in 0..50 {
            let outcome = try_map(
                &items,
                |index, item| if item % 100 == 37 { Err(*item) } else { Ok(index) },
            );
            assert_eq!(outcome, Err((37, 37)));
        }
    }
}
