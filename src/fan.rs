//! Acer reports RPM but accepts a percentage per active fan.
//! Match both name and index: the saved layout can include an unused GPU2.
use crate::control::{self, Acer, AppResult};
use serde_json::{json, Value};
use std::time::Duration;

// Zero is an internal marker for an automatic channel, never a firmware speed.
pub const AUTO: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Auto,
    Rpm(u64),
    // An edit of the other fan must preserve this channel's confirmed percentage.
    Hold,
}

impl Target {
    pub fn parse(s: &str) -> AppResult<Self> {
        if s == "auto" {
            Ok(Self::Auto)
        } else {
            target(s).map(Self::Rpm)
        }
    }
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

fn find(rows: &[Value], name: &str, index: u64) -> AppResult<usize> {
    let mut matches = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row["fan_name"] == name && number(&row["fan_index"]) == Some(index));
    match (matches.next(), matches.next()) {
        (Some((i, _)), None) => Ok(i),
        _ => Err(format!("Missing or ambiguous {name} fan.")),
    }
}

#[derive(Clone, Copy)]
struct Channel {
    row: usize,
    min: u64,
    max: u64,
}

fn channels(caps: &Value, current: &Value) -> AppResult<[Channel; 2]> {
    let supported = caps.as_array().ok_or("Missing Acer fan capabilities.")?;
    let rows = current["custom_fan_data"]
        .as_array()
        .ok_or("Missing fan data.")?;
    let channel = |name| -> AppResult<Channel> {
        let cap = &supported[find(supported, name, 0)?];
        let row = find(rows, name, 0)?;
        let min = number(&cap["fan_custom_min_speed"]).ok_or("Missing minimum fan speed.")?;
        let max = number(&cap["fan_custom_max_speed"]).ok_or("Missing maximum fan speed.")?;
        if min >= max || max > 100 {
            return Err(format!("Unsupported {name} fan limits."));
        }
        Ok(Channel { row, min, max })
    };
    Ok([channel("CPU")?, channel("GPU")?])
}

pub fn manual(fan: &Value) -> Option<[u64; 2]> {
    if number(&fan["mode"])? != 2 {
        return None;
    }
    let rows = fan["custom_fan_data"].as_array()?;
    let read = |name| {
        let row = &rows[find(rows, name, 0).ok()?];
        match number(&row["fan_custom_auto"])? {
            1 => Some(AUTO),
            0 => number(&row["fan_custom_speed"]).filter(|p| (1..=100).contains(p)),
            _ => None,
        }
    };
    let pair = [read("CPU")?, read("GPU")?];
    (pair != [AUTO; 2]).then_some(pair)
}

#[derive(Clone, Copy)]
pub struct Curve {
    pub at_60: u64,
    pub at_max: u64,
}

impl Curve {
    fn estimate(self, rpm: u64) -> u64 {
        if rpm <= self.at_60 {
            (rpm * 60 + self.at_60 / 2) / self.at_60
        } else {
            let span = self.at_max - self.at_60;
            60 + ((rpm - self.at_60) * 40 + span / 2) / span
        }
    }
}

// Require two consecutive samples near the target, not a single crossing
// while the rotor is still accelerating. Ignore firmware-controlled channels.
fn settled(targets: [Target; 2], previous: [u64; 2], now: [u64; 2]) -> bool {
    targets.into_iter().enumerate().all(|(i, t)| match t {
        Target::Rpm(goal) => {
            previous[i].abs_diff(goal) <= TOLERANCE
                && now[i].abs_diff(goal) <= TOLERANCE
                && previous[i].abs_diff(now[i]) <= 120
        }
        _ => true,
    })
}

fn send(
    hw: &mut impl Acer,
    current: &Value,
    layout: &[Channel; 2],
    speeds: [u64; 2],
    feedback: Option<[Target; 2]>,
    wait: &impl Fn(Duration),
) -> AppResult<Value> {
    let mut rows = current["custom_fan_data"].clone();
    for (fan, percent) in layout.iter().zip(speeds) {
        if percent == AUTO {
            rows[fan.row]["fan_custom_auto"] = json!(1);
            continue;
        }
        if !(fan.min..=fan.max).contains(&percent) {
            return Err("Speed outside the Acer fan limits.".into());
        }
        rows[fan.row]["fan_custom_speed"] = json!(percent);
        rows[fan.row]["fan_custom_auto"] = json!(0);
    }
    let mut actual = current.clone();
    if manual(current) != Some(speeds) {
        hw.call("set-fan", json!({"mode":2, "custom_fan_data":rows}))?;
        let delays: &[u64] = if feedback.is_some() {
            &[500, 400, 400, 500, 600, 600]
        } else {
            &[500, 2500]
        };
        let mut previous = None;
        for &ms in delays {
            wait(Duration::from_millis(ms));
            actual = hw.get("fan")?;
            if manual(&actual) != Some(speeds) {
                return Err("Acer did not confirm the custom speeds. Check fan status.".into());
            }
            if let Some(targets) = feedback {
                let now = readings(hw)?;
                if previous.is_some_and(|last| settled(targets, last, now)) {
                    break;
                }
                previous = Some(now);
            }
        }
    }
    Ok(actual)
}

pub const STEP: u64 = 1000;
pub const LAST: u64 = 8000;
const TOLERANCE: u64 = 250;
pub(crate) const FLOOR: u64 = 30;

pub fn target(s: &str) -> AppResult<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|rpm| (STEP..=LAST).contains(rpm) && rpm % STEP == 0)
        .ok_or_else(|| "Use a target from 1000 to 8000 RPM in steps of 1000.".into())
}

pub fn saved(speeds: [u64; 2]) -> String {
    let [cpu, gpu] = speeds.map(|v| {
        if v == AUTO {
            "auto".into()
        } else {
            format!("{v}%")
        }
    });
    format!("custom {cpu} {gpu}")
}

pub fn parse_saved(value: &str) -> AppResult<[u64; 2]> {
    let bad = "Invalid saved custom fan speeds.";
    let (cpu, gpu) = value
        .strip_prefix("custom ")
        .and_then(|s| s.split_once(' '))
        .ok_or(bad)?;
    let parse = |s: &str| {
        if s == "auto" {
            return Some(AUTO);
        }
        s.strip_suffix('%')?
            .parse::<u64>()
            .ok()
            .filter(|p| (FLOOR..=100).contains(p))
    };
    let pair = [parse(cpu).ok_or(bad)?, parse(gpu).ok_or(bad)?];
    if pair == [AUTO; 2] {
        return Err(bad.into());
    }
    Ok(pair)
}

pub fn restore(hw: &mut impl Acer, value: &str, wait: impl Fn(Duration)) -> AppResult<()> {
    let speeds = parse_saved(value)?;
    readings(hw)?;
    let current = hw.get("fan")?;
    let layout = channels(&hw.get("fans")?, &current)?;
    send(hw, &current, &layout, speeds, None, &wait)?;
    readings(hw)?;
    Ok(())
}

pub(crate) fn readings(hw: &mut impl Acer) -> AppResult<[u64; 2]> {
    let data = control::rpm(hw)?;
    let read = |name: &str| {
        data[name]
            .as_u64()
            .filter(|v| (1..=20000).contains(v))
            .ok_or_else(|| format!("No valid {name} RPM. Check fans or select auto."))
    };
    Ok([read("cpu")?, read("gpu")?])
}

// Estimate a local correction from actual telemetry. Stop at the device limits,
// never retry a rejected command and never install a resident fan controller.
fn adjust(percent: u64, actual: u64, target: u64, fan: Channel) -> u64 {
    if actual.abs_diff(target) <= TOLERANCE {
        return percent;
    }
    let delta = (percent * actual.abs_diff(target) / actual).clamp(1, 20);
    let value = if actual < target {
        percent + delta
    } else {
        percent.saturating_sub(delta)
    };
    value.clamp(fan.min.max(FLOOR), fan.max)
}

pub fn tune(
    hw: &mut impl Acer,
    targets: [Target; 2],
    supply: &str,
    wait: impl Fn(Duration),
) -> AppResult<Value> {
    if targets == [Target::Auto; 2] {
        return Err("Use fan auto for both channels.".into());
    }
    for t in targets {
        if let Target::Rpm(value) = t {
            target(&value.to_string())?;
        }
    }
    let mut current = hw.get("fan")?;
    if !matches!(number(&current["mode"]), Some(0..=2)) {
        return Err("Unknown fan mode. No change made.".into());
    }
    let caps = hw.get("fans")?;
    let mut layout = channels(&caps, &current)?;
    if layout.iter().any(|c| c.max < FLOOR) {
        return Err("Unsupported fan range.".into());
    }
    let mut measured = readings(hw)?;
    let curves = hw.fan_curve();
    let original = manual(&current);
    let mut percentages = original.unwrap_or([AUTO; 2]);
    for i in 0..2 {
        let fan = layout[i];
        let rpm = match targets[i] {
            Target::Auto => {
                percentages[i] = AUTO;
                continue;
            }
            Target::Hold => {
                if !(fan.min.max(FLOOR)..=fan.max).contains(&percentages[i]) {
                    return Err("Manual fan state changed. Refresh and retry.".into());
                }
                continue;
            }
            Target::Rpm(value) => value,
        };
        percentages[i] = if percentages[i] != AUTO {
            adjust(percentages[i], measured[i], rpm, fan)
        } else if let Some(curve) = curves {
            curve[i].estimate(rpm)
        } else if number(&current["mode"]) == Some(1) {
            adjust(fan.max, measured[i], rpm, fan)
        } else {
            // Start from the upper half of the range when leaving automatic control.
            if measured[i] < rpm {
                80
            } else {
                60
            }
        }
        .clamp(fan.min.max(FLOOR), fan.max);
    }

    for attempt in 0..3 {
        if manual(&current) == Some(percentages) {
            break;
        }
        if control::power(&hw.get("power")?)? != supply {
            return Err("Power source changed. Check fan status.".into());
        }
        if attempt != 0 && manual(&hw.get("fan")?) != manual(&current) {
            return Err("External fan change detected. Tuning stopped.".into());
        }
        current = send(
            hw,
            &current,
            &layout,
            percentages,
            curves.map(|_| targets),
            &wait,
        )?;
        measured = readings(hw)?;
        if attempt == 2 {
            break;
        }
        layout = channels(&caps, &current)?;
        let next = std::array::from_fn(|i| match targets[i] {
            Target::Rpm(rpm) => adjust(percentages[i], measured[i], rpm, layout[i]),
            _ => percentages[i],
        });
        if next == percentages {
            break;
        }
        percentages = next;
    }
    let close = measured.iter().zip(targets).all(|(v, t)| match t {
        Target::Rpm(r) => v.abs_diff(r) <= TOLERANCE,
        _ => true,
    });
    let rpm = targets.map(|t| match t {
        Target::Rpm(r) => json!(r),
        Target::Auto => json!("auto"),
        Target::Hold => json!("hold"),
    });
    let percent = percentages.map(|v| if v == AUTO { Value::Null } else { json!(v) });
    let display = |i: usize| match targets[i] {
        Target::Rpm(r) => format!("{r}"),
        Target::Auto => "auto".into(),
        Target::Hold => format!("{}%", percentages[i]),
    };
    Ok(json!({
        "setting":"fan", "current":"custom", "changed":original!=Some(percentages),
        "targetRpm":{"cpu":rpm[0],"gpu":rpm[1]}, "withinTolerance":close, "preference":saved(percentages),
        "percent":{"cpu":percent[0],"gpu":percent[1]},
        "rpm":{"cpu":measured[0],"gpu":measured[1]},
        "message":format!("{} | CPU {}/{} GPU {}/{} RPM",
            if close {"Near target"} else {"Off target"},
            measured[0], display(0), measured[1], display(1))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crossing_target_or_one_slow_channel_is_not_stable() {
        use Target::*;
        let goals = [Rpm(4000), Rpm(5000)];
        assert!(!settled(goals, [3800, 5000], [4200, 5000]));
        assert!(!settled(goals, [4000, 4600], [4010, 4900]));
        assert!(settled([Rpm(4000), Auto], [4050, 2100], [4010, 3100]));
        assert!(settled(goals, [4050, 5000], [4010, 5050]));
    }
}
