//! In-memory operational facts and shortcut replacement. These are never saved
//! into a library backup and contain no raw OS errors in diagnostics exports.
use serde::Serialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutState {
    #[default]
    Unavailable,
    Active,
    Fallback,
    NeedsAttention,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RuntimeStatus {
    pub shortcut_state: ShortcutState,
    pub active_shortcut: Option<String>,
    pub attachment_cleanup_warning: bool,
}

impl RuntimeStatus {
    pub fn activated(&mut self, shortcut: &str) {
        self.active_shortcut = Some(shortcut.to_string());
        self.shortcut_state = ShortcutState::Active;
    }

    pub fn reconcile_preference(&mut self, preferred: &str) {
        if self.shortcut_state == ShortcutState::NeedsAttention {
            return;
        }
        self.shortcut_state = match self.active_shortcut.as_deref() {
            Some(active) if active == preferred => ShortcutState::Active,
            Some(_) => ShortcutState::Fallback,
            None => ShortcutState::Unavailable,
        };
    }
}

pub trait ShortcutRegistrar {
    fn register(&mut self, shortcut: &str) -> Result<(), String>;
    fn unregister(&mut self, shortcut: &str) -> Result<(), String>;
}

pub struct RegistrationError {
    pub message: String,
    pub needs_restart: bool,
}

pub fn replace_registration(
    registrar: &mut impl ShortcutRegistrar,
    previous: Option<&str>,
    requested: &str,
) -> Result<(), RegistrationError> {
    if previous == Some(requested) {
        return Ok(());
    }
    // A conflict must not disable a shortcut that is already working.
    registrar
        .register(requested)
        .map_err(|message| RegistrationError {
            message,
            needs_restart: false,
        })?;
    if let Some(previous) = previous {
        if let Err(message) = registrar.unregister(previous) {
            let needs_restart = registrar.unregister(requested).is_err();
            return Err(RegistrationError {
                message,
                needs_restart,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    struct Registry {
        active: HashSet<String>,
        conflict: bool,
        refuse_old_release: bool,
        refuse_rollback: bool,
    }
    impl Registry {
        fn with_previous() -> Self {
            Self {
                active: HashSet::from(["old".into()]),
                conflict: false,
                refuse_old_release: false,
                refuse_rollback: false,
            }
        }
    }
    impl ShortcutRegistrar for Registry {
        fn register(&mut self, shortcut: &str) -> Result<(), String> {
            assert!(
                self.active.contains("old"),
                "the old shortcut must remain active until replacement exists"
            );
            if self.conflict {
                return Err("conflict".into());
            }
            self.active.insert(shortcut.into());
            Ok(())
        }
        fn unregister(&mut self, shortcut: &str) -> Result<(), String> {
            if shortcut == "old" && self.refuse_old_release
                || shortcut == "new" && self.refuse_rollback
            {
                return Err("release failed".into());
            }
            self.active.remove(shortcut);
            Ok(())
        }
    }

    #[test]
    fn registration_conflict_preserves_the_working_shortcut() {
        let mut registry = Registry::with_previous();
        registry.conflict = true;
        assert!(replace_registration(&mut registry, Some("old"), "new").is_err());
        assert_eq!(registry.active, HashSet::from(["old".into()]));
    }
    #[test]
    fn successful_replacement_keeps_only_the_new_registration() {
        let mut registry = Registry::with_previous();
        assert!(replace_registration(&mut registry, Some("old"), "new").is_ok());
        assert_eq!(registry.active, HashSet::from(["new".into()]));
    }
    #[test]
    fn failed_old_release_rolls_back_new_registration_and_reports_uncertainty_if_needed() {
        for refuse_rollback in [false, true] {
            let mut registry = Registry::with_previous();
            registry.refuse_old_release = true;
            registry.refuse_rollback = refuse_rollback;
            let error = replace_registration(&mut registry, Some("old"), "new")
                .err()
                .unwrap();
            assert_eq!(error.needs_restart, refuse_rollback);
            assert!(registry.active.contains("old"));
            assert_eq!(registry.active.contains("new"), refuse_rollback);
        }
    }
    #[test]
    fn actual_shortcut_is_distinct_from_the_saved_preference() {
        let mut status = RuntimeStatus::default();
        status.reconcile_preference("preferred");
        assert_eq!(status.shortcut_state, ShortcutState::Unavailable);
        status.activated("fallback");
        status.reconcile_preference("preferred");
        assert_eq!(status.shortcut_state, ShortcutState::Fallback);
        status.reconcile_preference("fallback");
        assert_eq!(status.shortcut_state, ShortcutState::Active);
        status.shortcut_state = ShortcutState::NeedsAttention;
        status.reconcile_preference("fallback");
        assert_eq!(status.shortcut_state, ShortcutState::NeedsAttention);
    }
}
