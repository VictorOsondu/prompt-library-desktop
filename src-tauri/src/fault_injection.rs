//! Test-only checkpoints: no environment switch or failure hook is compiled
//! into the shipped application. Thread-local scopes keep parallel tests isolated.
use std::cell::RefCell;
use std::collections::HashSet;
use std::io;

#[derive(Clone, Copy)]
pub enum Action {
    Error,
    Exit,
}
struct Faults {
    points: HashSet<String>,
    action: Action,
}
thread_local! { static ACTIVE: RefCell<Option<Faults>> = const { RefCell::new(None) }; }

pub fn scoped<T>(points: &[&str], action: Action, operation: impl FnOnce() -> T) -> T {
    struct Restore(Option<Faults>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.with(|active| *active.borrow_mut() = self.0.take());
        }
    }
    let previous = ACTIVE.with(|active| {
        active.replace(Some(Faults {
            points: points.iter().map(|point| point.to_string()).collect(),
            action,
        }))
    });
    let _restore = Restore(previous);
    operation()
}

pub fn checkpoint(point: &str) -> io::Result<()> {
    let action = ACTIVE.with(|active| {
        active
            .borrow()
            .as_ref()
            .filter(|faults| faults.points.contains(point))
            .map(|faults| faults.action)
    });
    match action {
        Some(Action::Error) => Err(io::Error::other(format!("Injected I/O failure at {point}"))),
        Some(Action::Exit) => std::process::exit(86),
        None => Ok(()),
    }
}
