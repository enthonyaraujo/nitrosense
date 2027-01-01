//! Owned by the GUI's single hardware worker. No COM handle or hardware
//! lock survives a job. Only validated inventory and expected values do.
use super::*;
use crate::{device, service::Session};
use std::time::Instant;

enum Expected {
    Device(Value),
    Fan {
        source: &'static str,
        target: String,
    },
}

impl Expected {
    fn key(&self) -> &str {
        match self {
            Self::Device(row) => crate::label(row, "setting"),
            Self::Fan { .. } => "fan",
        }
    }

    fn verify(&self, session: &mut Session, report: &Value, last: bool) -> AppResult<()> {
        match self {
            Self::Device(expected) => {
                let actual = device::run_verified(
                    session,
                    Some(report),
                    self.key(),
                    "status",
                    Verification::Blocking,
                )?;
                verify_device(expected, &actual)?;
            }
            Self::Fan { source, target } => {
                let current = State::read(&session.wmi)?;
                verify_fan(&current, source, target, last)?;
                if last {
                    check_source(&session.wmi, source)?;
                    persist::save_setting(
                        &preferences(report)?,
                        source,
                        Setting::Fan,
                        target,
                        &mut json!({}),
                    )?;
                }
            }
        }
        Ok(())
    }
}

fn verify_device(expected: &Value, actual: &Value) -> AppResult<()> {
    if actual["enabled"] != expected["enabled"]
        || actual["cutoffPercent"] != expected["cutoffPercent"]
    {
        return Err(format!(
            "{}: change did not persist.",
            crate::label(expected, "setting")
        ));
    }
    Ok(())
}

fn verify_fan(state: &State, source: &str, target: &str, last: bool) -> AppResult<()> {
    if state.power != source || state.fan != Setting::Fan.code(target)? {
        return Err("Power or fan mode changed. Preference not saved.".into());
    }
    if last && target == "max" && state.rpm.contains(&0) {
        return Err("Maximum requested but a fan reports zero RPM. Check cooling.".into());
    }
    Ok(())
}

struct Pending {
    expected: Expected,
    due: Instant,
    last: bool,
}

#[derive(Default)]
pub(crate) struct Dashboard {
    inventory: Option<(Instant, Value)>,
    refresh: Option<thread::JoinHandle<AppResult<(Instant, Value)>>>,
    pending: Vec<Pending>,
}

impl Dashboard {
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn due(&self, now: Instant) -> bool {
        self.pending.iter().any(|p| p.due <= now)
    }

    pub fn cancel_fan(&mut self) {
        self.pending.retain(|p| p.expected.key() != "fan");
    }

    fn schedule(&mut self, expected: Expected, start: Instant) {
        self.pending.retain(|p| p.expected.key() != expected.key());
        self.pending.push(Pending {
            expected,
            due: start + Duration::from_millis(500),
            last: false,
        });
    }

    fn session<T>(
        &mut self,
        op: impl FnOnce(&mut Session, &Value) -> AppResult<T>,
    ) -> AppResult<T> {
        let result = self.with_inventory(op);
        if result.is_err() {
            self.inventory = None;
            self.refresh = None;
        }
        result
    }

    fn with_inventory<T>(
        &mut self,
        op: impl FnOnce(&mut Session, &Value) -> AppResult<T>,
    ) -> AppResult<T> {
        const MAX_AGE: Duration = Duration::from_secs(30);
        const RENEW_AT: Duration = Duration::from_secs(20);
        let expired = self
            .inventory
            .as_ref()
            .is_none_or(|(stamp, _)| stamp.elapsed() >= MAX_AGE);
        if self
            .refresh
            .as_ref()
            .is_some_and(|job| expired || job.is_finished())
        {
            let job = self.refresh.take().unwrap();
            self.inventory = Some(job.join().map_err(|_| "Inventory refresh failed.")??);
        }
        let (stamp, report) = match self.inventory.take() {
            Some((stamp, report)) if stamp.elapsed() < MAX_AGE && model::still_matches(&report) => {
                (stamp, report)
            }
            _ => {
                self.refresh = None;
                (Instant::now(), model::detect()?)
            }
        };
        let (mut session, report) = open_report(report)?;
        let result = op(&mut session, &report)?;
        drop(session);
        self.inventory = Some((stamp, report));
        // Only static inventory runs concurrently. Never move COM or lock
        // ownership across threads or reuse metadata past its deadline.
        if self.refresh.is_none() && stamp.elapsed() >= RENEW_AT {
            self.refresh = Some(thread::spawn(|| Ok((Instant::now(), model::detect()?))));
        }
        Ok(result)
    }

    pub fn read(&mut self, settings: bool) -> AppResult<Value> {
        self.session(|session, report| panel(session, report, settings))
    }

    pub fn device(&mut self, key: &str, op: &str) -> AppResult<Value> {
        let row = self.session(|session, report| {
            device::run_verified(session, Some(report), key, op, Verification::Interactive)
        })?;
        if row["changed"] == true {
            self.schedule(Expected::Device(row.clone()), Instant::now());
        }
        Ok(row)
    }

    pub fn fan(&mut self, target: &str) -> AppResult<()> {
        if !matches!(target, "auto" | "max") {
            return Err("Expected auto or max.".into());
        }
        let pending = self.pending.iter().any(|p| p.expected.key() == "fan");
        let (source, changed) = self.session(|session, report| {
            let dir = preferences(report)?;
            let state = State::read(&session.wmi)?;
            let source = state.power;
            persist::validate(source, Setting::Fan, target)?;
            power::ensure_v15()?;
            let mut result = apply_state(
                &session.wmi,
                state,
                Setting::Fan,
                target,
                Verification::Interactive,
                thread::sleep,
            )?;
            check_source(&session.wmi, source)?;
            if result["changed"] == false && !pending {
                persist::save_setting(&dir, source, Setting::Fan, target, &mut result)?;
            }
            Ok((source, result["changed"] == true))
        })?;
        if changed || pending {
            self.schedule(
                Expected::Fan {
                    source,
                    target: target.into(),
                },
                Instant::now(),
            );
        }
        Ok(())
    }

    pub fn verify_due(&mut self) -> AppResult<()> {
        let now = Instant::now();
        let Some(i) = self.pending.iter().position(|p| p.due <= now) else {
            return Ok(());
        };
        let mut check = self.pending.remove(i);
        self.session(|session, report| check.expected.verify(session, report, check.last))?;
        if !check.last {
            check.last = true;
            check.due = Instant::now() + Duration::from_millis(2500);
            self.pending.push(check);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_inventory_refresh_blocks_operations_and_invalidates_cache() {
        let mut hw = Dashboard {
            inventory: Some((Instant::now() - Duration::from_secs(31), json!({}))),
            refresh: Some(thread::spawn(|| Err("inventory failed".into()))),
            ..Default::default()
        };
        let result: AppResult<()> = hw.session(|_, _| panic!("stale access"));
        assert_eq!(result.unwrap_err(), "inventory failed");
        assert!(hw.inventory.is_none() && hw.refresh.is_none());
    }

    #[test]
    fn newer_target_supersedes_only_its_own_checks() {
        let mut hw = Dashboard::default();
        let now = Instant::now();
        let fan = |target: &str| Expected::Fan {
            source: "ac",
            target: target.into(),
        };
        hw.schedule(fan("max"), now);
        hw.schedule(
            Expected::Device(json!({"setting":"usb-charging","enabled":true})),
            now,
        );
        hw.schedule(fan("auto"), now);
        assert_eq!(hw.pending.len(), 2);
        assert!(!hw.due(now + Duration::from_millis(499)));
        assert!(hw.due(now + Duration::from_millis(500)));
        assert!(matches!(&hw.pending[1].expected, Expected::Fan{target,..} if target=="auto"));
        hw.cancel_fan();
        assert_eq!(hw.pending.len(), 1);
        assert_eq!(hw.pending[0].expected.key(), "usb-charging");
    }

    #[test]
    fn deferred_checks_reject_reversion_or_changed_cutoff() {
        let expected = json!({"setting":"usb-charging","enabled":true,"cutoffPercent":30});
        assert!(verify_device(&expected, &expected).is_ok());
        for actual in [
            json!({"enabled":false,"cutoffPercent":30}),
            json!({"enabled":true,"cutoffPercent":20}),
        ] {
            assert!(verify_device(&expected, &actual).is_err());
        }
    }

    #[test]
    fn fan_must_match_source_target_and_final_rpm() {
        let mut state = State {
            power: "ac",
            mode: 1,
            fan: 1,
            behavior: 0x82,
            percent: [0, 0],
            rpm: [5000, 0],
            temperatures: [65, 50],
        };
        assert!(verify_fan(&state, "ac", "max", false).is_ok());
        assert!(verify_fan(&state, "ac", "max", true).is_err());
        state.rpm[1] = 5000;
        assert!(verify_fan(&state, "ac", "max", true).is_ok());
        assert!(verify_fan(&state, "ac", "auto", true).is_err());
        assert!(verify_fan(&state, "battery", "max", true).is_err());
    }
}
