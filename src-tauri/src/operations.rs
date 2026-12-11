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
    /// Quick copy has its own slot so quick save diagnostics stay unchanged.
    pub quickcopy_state: ShortcutState,
    pub quickcopy_shortcut: Option<String>,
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

    pub fn quickcopy_activated(&mut self, shortcut: &str) {
        self.quickcopy_shortcut = Some(shortcut.to_string());
        self.quickcopy_state = ShortcutState::Active;
    }

    /// An empty preference means the user turned quick copy off; the caller
    /// has already unregistered it, so this only records the fact.
    pub fn reconcile_quickcopy(&mut self, preferred: &str) {
        if self.quickcopy_state == ShortcutState::NeedsAttention {
            return;
        }
        let preferred = preferred.trim();
        if preferred.is_empty() {
            self.quickcopy_shortcut = None;
            self.quickcopy_state = ShortcutState::Unavailable;
            return;
        }
        self.quickcopy_state = match self.quickcopy_shortcut.as_deref() {
            Some(active) if active == preferred => ShortcutState::Active,
            Some(_) => ShortcutState::Fallback,
            None => ShortcutState::Unavailable,
        };
    }
}

/// True when two non-empty shortcut strings name the same key combination.
/// The caller still compares parsed shortcuts; this guards stored strings.
pub fn shortcuts_clash(a: &str, b: &str) -> bool {
    fn parts(s: &str) -> Vec<String> {
        let mut keys: Vec<String> = s
            .split('+')
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|p| !p.is_empty())
            .collect();
        keys.sort();
        keys
    }
    let (a, b) = (parts(a), parts(b));
    !a.is_empty() && a == b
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

/// True when two shortcut preferences name the same keys. Parsed values are
/// compared first so aliases such as `Ctrl` and `Control` match; the string
/// comparison is only a fallback for text that does not parse. Empty means
/// "turned off" and never clashes.
pub fn same_shortcut<T: std::str::FromStr + PartialEq>(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a.is_empty() || b.is_empty() {
        return false;
    }
    match (a.parse::<T>(), b.parse::<T>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => shortcuts_clash(a, b),
    }
}

/// Quick copy can be turned off with an empty preference. That path only
/// releases the current registration and must never try to register "".
pub fn set_quickcopy_registration(
    registrar: &mut impl ShortcutRegistrar,
    previous: Option<&str>,
    requested: &str,
) -> Result<(), RegistrationError> {
    if requested.trim().is_empty() {
        if let Some(previous) = previous {
            registrar
                .unregister(previous)
                .map_err(|message| RegistrationError {
                    message,
                    needs_restart: false,
                })?;
        }
        return Ok(());
    }
    replace_registration(registrar, previous, requested)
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

    #[test]
    fn quick_copy_status_reports_off_for_an_empty_preference() {
        let mut status = RuntimeStatus::default();
        status.reconcile_quickcopy("");
        assert_eq!(status.quickcopy_state, ShortcutState::Unavailable);
        assert_eq!(status.quickcopy_shortcut, None);
    }

    #[test]
    fn quick_copy_status_is_independent_of_quick_save() {
        let mut status = RuntimeStatus::default();
        status.activated("CommandOrControl+Shift+S");
        status.quickcopy_activated("CommandOrControl+Shift+Space");
        status.reconcile_preference("CommandOrControl+Shift+S");
        status.reconcile_quickcopy("CommandOrControl+Shift+Space");
        assert_eq!(status.shortcut_state, ShortcutState::Active);
        assert_eq!(status.quickcopy_state, ShortcutState::Active);
    }

    #[test]
    fn quick_copy_reports_fallback_when_another_shortcut_is_active() {
        let mut status = RuntimeStatus::default();
        status.quickcopy_activated("CommandOrControl+Shift+Space");
        status.reconcile_quickcopy("Alt+Space");
        assert_eq!(status.quickcopy_state, ShortcutState::Fallback);
        assert_eq!(status.shortcut_state, ShortcutState::Unavailable);
        status.reconcile_quickcopy("  ");
        assert_eq!(status.quickcopy_state, ShortcutState::Unavailable);
    }

    #[test]
    fn quick_copy_needs_attention_survives_reconcile_including_turning_off() {
        let mut status = RuntimeStatus::default();
        status.quickcopy_activated("CommandOrControl+Shift+Space");
        status.quickcopy_state = ShortcutState::NeedsAttention;
        status.reconcile_quickcopy("CommandOrControl+Shift+Space");
        assert_eq!(status.quickcopy_state, ShortcutState::NeedsAttention);
        status.reconcile_quickcopy("");
        assert_eq!(status.quickcopy_state, ShortcutState::NeedsAttention);
        assert!(status.quickcopy_shortcut.is_some());
    }

    #[test]
    fn turning_quick_copy_off_forgets_the_active_shortcut() {
        let mut status = RuntimeStatus::default();
        status.activated("CommandOrControl+Shift+S");
        status.quickcopy_activated("CommandOrControl+Shift+Space");
        status.reconcile_quickcopy("");
        assert_eq!(status.quickcopy_state, ShortcutState::Unavailable);
        assert_eq!(status.quickcopy_shortcut, None);
        assert_eq!(
            status.active_shortcut.as_deref(),
            Some("CommandOrControl+Shift+S")
        );
        assert_eq!(status.shortcut_state, ShortcutState::Active);
    }

    #[derive(Default)]
    struct Recorder {
        registered: Vec<String>,
        released: Vec<String>,
        refuse_release: bool,
    }
    impl ShortcutRegistrar for Recorder {
        fn register(&mut self, shortcut: &str) -> Result<(), String> {
            self.registered.push(shortcut.into());
            Ok(())
        }
        fn unregister(&mut self, shortcut: &str) -> Result<(), String> {
            if self.refuse_release {
                return Err("release failed".into());
            }
            self.released.push(shortcut.into());
            Ok(())
        }
    }

    #[test]
    fn turning_quick_copy_off_releases_without_registering_an_empty_shortcut() {
        for requested in ["", "   "] {
            let mut recorder = Recorder::default();
            assert!(set_quickcopy_registration(&mut recorder, Some("old"), requested).is_ok());
            assert!(recorder.registered.is_empty());
            assert_eq!(recorder.released, ["old"]);

            let mut recorder = Recorder::default();
            assert!(set_quickcopy_registration(&mut recorder, None, requested).is_ok());
            assert!(recorder.registered.is_empty());
            assert!(recorder.released.is_empty());
        }
    }

    #[test]
    fn failed_quick_copy_release_is_reported() {
        let mut recorder = Recorder {
            refuse_release: true,
            ..Recorder::default()
        };
        let error = set_quickcopy_registration(&mut recorder, Some("old"), "")
            .err()
            .unwrap();
        assert!(!error.needs_restart);
        assert!(recorder.registered.is_empty());
    }

    #[test]
    fn quick_copy_change_registers_before_releasing() {
        let mut recorder = Recorder::default();
        assert!(set_quickcopy_registration(&mut recorder, Some("old"), "new").is_ok());
        assert_eq!(recorder.registered, ["new"]);
        assert_eq!(recorder.released, ["old"]);
    }

    #[test]
    fn same_shortcut_compares_parsed_keys_and_never_matches_off() {
        use tauri_plugin_global_shortcut::Shortcut;
        assert!(same_shortcut::<Shortcut>("Control+Shift+Q", "shift+ctrl+q"));
        assert!(same_shortcut::<Shortcut>(
            "CommandOrControl+Shift+Space",
            "CmdOrCtrl+Shift+Space"
        ));
        assert!(!same_shortcut::<Shortcut>(
            "CommandOrControl+Shift+S",
            "CommandOrControl+Shift+Space"
        ));
        assert!(!same_shortcut::<Shortcut>("", ""));
        assert!(!same_shortcut::<Shortcut>("Alt+Q", " "));
        // Unparseable text still falls back to the string comparison.
        assert!(same_shortcut::<Shortcut>("Bogus+Key", "key+bogus"));
    }

    #[test]
    fn shortcuts_clash_ignores_case_spacing_and_modifier_order() {
        assert!(shortcuts_clash(
            "CommandOrControl+Shift+S",
            "shift + commandorcontrol + s"
        ));
        assert!(!shortcuts_clash(
            "CommandOrControl+Shift+S",
            "CommandOrControl+Shift+Space"
        ));
        assert!(!shortcuts_clash("", ""));
    }
}
