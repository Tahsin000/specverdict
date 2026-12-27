//! Turns readings and hands-on results into a score, a verdict and negotiation notes.
//!
//! Rules: any critical check means Avoid, any warning means Negotiate. The score only
//! counts checks that produced an answer, and unanswered ones are listed separately.
use crate::model::{NOT_APPLICABLE, Outcome, Platform, Reading, Scan, TestResult};
use crate::report::battery_capacity;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    /// Worth knowing, does not change the verdict.
    Note,
    Warning,
    Critical,
    /// Could not be read, or not tested yet.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Recommended,
    Negotiate,
    Avoid,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Self::Recommended => "Recommended to buy",
            Self::Negotiate => "Negotiate the price",
            Self::Avoid => "Avoid",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub detail: String,
    /// What to raise with the seller, for warnings and critical results.
    pub advice: Option<String>,
    #[serde(skip)]
    weight: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verdict {
    pub level: Level,
    pub label: &'static str,
    /// 0 to 100, or None when nothing could be checked.
    pub score: Option<u32>,
    /// Share of the checks, by weight, that produced an answer.
    pub coverage: u32,
    /// True while any check is unanswered.
    pub provisional: bool,
    pub checks: Vec<Check>,
}

struct Rule(&'static str, &'static str, u32);

impl Rule {
    fn result(self, status: Status, detail: impl Into<String>, advice: Option<&str>) -> Check {
        Check {
            id: self.0,
            title: self.1,
            weight: self.2,
            status,
            detail: detail.into(),
            advice: advice.map(str::to_string),
        }
    }
    fn pass(self, detail: impl Into<String>) -> Check {
        self.result(Status::Pass, detail, None)
    }
    fn note(self, detail: impl Into<String>, advice: &str) -> Check {
        self.result(Status::Note, detail, Some(advice))
    }
    fn warn(self, detail: impl Into<String>, advice: &str) -> Check {
        self.result(Status::Warning, detail, Some(advice))
    }
    fn critical(self, detail: impl Into<String>, advice: &str) -> Check {
        self.result(Status::Critical, detail, Some(advice))
    }
    fn unknown(self, reason: &str) -> Check {
        self.result(Status::Unknown, reason, None)
    }
}

/// Hands-on tests: id, title, weight, advice when the tester reports an issue.
pub const TESTS: [(&str, &str, u32, &str); 11] = [
    ("display", "Screen", 10, "Screen fault found. Price in a replacement panel or walk away."),
    ("keyboard", "Keyboard", 8, "Keyboard fault found. Price in a replacement keyboard."),
    ("touchpad", "Touchpad", 6, "Touchpad fault found. Price in a repair."),
    ("speakers", "Speakers", 4, "Speaker fault found. Ask for a reduction."),
    ("microphone", "Microphone", 3, "Microphone fault found. Ask for a reduction."),
    ("webcam", "Webcam", 3, "Webcam fault found. Ask for a reduction."),
    ("ports", "Ports", 6, "Port fault found. Board-level port repairs can be costly."),
    ("charging", "Charging", 8, "Charging fault found. It may be the charger, the port or the board."),
    ("hinges", "Hinges and lid", 5, "Hinge fault found. Loose hinges can crack the lid and the screen."),
    ("body", "Body and screws", 4, "Body damage found. Look for signs of drops, liquid or swelling."),
    ("wireless", "Wi-Fi and Bluetooth", 5, "Wireless fault found. Price in a new card and check it is not soldered."),
];

fn gib(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

fn battery(scan: &Scan, checks: &mut Vec<Check>) {
    let health = || Rule("battery", "Battery health", 15);
    let portable = scan.system.chassis.get().map(|c| c.portable);
    match scan.power.batteries.get() {
        Err(reason) => checks.push(health().unknown(reason)),
        Ok(list) if list.is_empty() => match portable {
            Ok(false) => {}
            Ok(true) => checks.push(health().warn(
                "No battery detected",
                "The system sees no battery. It is missing, dead or disconnected: price in a new one.",
            )),
            Err(reason) => checks.push(health().unknown(reason)),
        },
        Ok(list) => {
            let usable: Vec<_> = list.iter().filter(|b| b.design > 0 && b.full > 0).collect();
            if usable.is_empty() {
                checks.push(health().unknown("The battery does not report its capacity"));
            } else {
                // With two batteries the weaker one decides.
                let (percent, b) = usable
                    .iter()
                    .map(|b| ((b.full * 100 / b.design).min(100), b))
                    .min_by_key(|(p, _)| *p)
                    .expect("list is not empty");
                let mut detail = match b.unit.as_str() {
                    "%" => battery_capacity(b),
                    _ => format!("{percent}% of original capacity ({})", battery_capacity(b)),
                };
                // macOS has its own judgement, for example "Fair" or "Check Battery".
                let service = b.condition.as_ref().filter(|c| !matches!(c.as_str(), "Good" | "Normal"));
                if let Some(condition) = service {
                    detail.push_str(&format!(", condition: {condition}"));
                }
                checks.push(match percent {
                    80.. if service.is_none() => health().pass(detail),
                    60.. => health().warn(detail, "The battery is worn. Ask for the cost of a replacement off the price."),
                    _ => health().critical(detail, "The battery is close to the end of its life and must be replaced."),
                });
            }
            let cycles = list.iter().map(|b| b.cycles).max().unwrap_or(0);
            // Many batteries report zero because they do not count, so zero says nothing.
            if cycles > 0 {
                let rule = Rule("cycles", "Battery cycles", 4);
                let detail = format!("{cycles} charge cycles");
                checks.push(if cycles >= 800 {
                    rule.warn(detail, "High cycle count. Expect the battery to fade soon.")
                } else {
                    rule.pass(detail)
                });
            }
        }
    }
}

fn storage(scan: &Scan, checks: &mut Vec<Check>) {
    let health = || Rule("disk", "Drive health", 15);
    let os = scan.platform.name();
    let disks = match scan.storage.disks.get() {
        Err(reason) => return checks.push(health().unknown(reason)),
        Ok(d) if d.is_empty() => return checks.push(health().unknown(&format!("{os} listed no internal drives"))),
        Ok(d) => d,
    };

    let failing: Vec<_> = disks
        .iter()
        .filter(|d| matches!(d.health.as_str(), "Warning" | "Unhealthy"))
        .map(|d| format!("{}: {}", d.name, d.health))
        .collect();
    let predicted = scan.storage.smart_prediction.get().map_or(0, |p| p.failing);
    let errors: u64 = disks
        .iter()
        .filter_map(|d| d.reliability.get().ok()?.uncorrected_errors)
        .sum();
    let replace = "A drive is failing. Do not buy without a new drive and a price cut.";
    checks.push(if !failing.is_empty() {
        health().critical(failing.join(", "), replace)
    } else if predicted > 0 {
        health().critical("SMART predicts a drive failure", replace)
    } else if errors > 0 {
        health().warn(
            format!("{errors} uncorrected read or write errors"),
            "The drive has lost data before. Ask for a new drive or a price cut.",
        )
    } else if disks.iter().all(|d| d.health == "Healthy") {
        health().pass(format!("{os} reports every internal drive as healthy"))
    } else {
        health().unknown(&format!("{os} does not know the health of every drive"))
    });

    let Some(main) = disks.iter().find(|d| d.system) else {
        return;
    };
    match main.kind.as_str() {
        "HDD" => checks.push(Rule("disktype", "System drive type", 6).warn(
            format!("{} is a hard disk", main.name),
            "The system runs from a slow hard disk. Price in an SSD.",
        )),
        "SSD" => checks.push(Rule("disktype", "System drive type", 6).pass(format!("{} SSD, {:.0} GB", main.bus, main.bytes as f64 / 1e9))),
        _ => checks.push(Rule("disktype", "System drive type", 6).unknown("The drive does not report its type")),
    }

    // macOS never reports wear. An open check that nobody can close would only mislead.
    if scan.platform == Platform::Mac {
        return;
    }
    let wear = || Rule("wear", "Drive wear", 8);
    match main.reliability.get() {
        Err(reason) => checks.push(wear().unknown(reason)),
        Ok(r) => {
            if main.kind != "HDD" {
                checks.push(match r.wear_percent {
                    None => wear().unknown("The drive does not report wear"),
                    Some(w @ 90..) => wear().critical(format!("{w}% of rated life used"), "The SSD is worn out. Price in a replacement."),
                    Some(w @ 50..) => wear().warn(format!("{w}% of rated life used"), "The SSD is well used. Ask for a reduction."),
                    Some(w) => wear().pass(format!("{w}% of rated life used")),
                });
            }
            if let Some(hours) = r.hours.filter(|h| *h > 0) {
                let rule = Rule("hours", "Drive hours", 4);
                let detail = format!("Powered on for {hours} hours");
                checks.push(if hours >= 20_000 {
                    rule.warn(detail, "The laptop has seen heavy use. Ask for a reduction.")
                } else {
                    rule.pass(detail)
                });
            }
        }
    }
}

fn platform(scan: &Scan, checks: &mut Vec<Check>) {
    let installed: u64 = scan.system.memory.get().map_or(0, |m| m.iter().map(|x| x.bytes).sum());
    // Installed modules are exact. The usable total is slightly lower, so allow for that.
    let memory = gib(if installed > 0 { installed } else { scan.total_memory_bytes });
    let rule = Rule("memory", "Memory", 8);
    checks.push(if memory < 7.0 {
        rule.warn(format!("{memory:.0} GB"), "Under 8 GB is tight for a current system. Price in an upgrade, if the memory is not soldered.")
    } else {
        rule.pass(format!("{memory:.0} GB"))
    });

    let rule = Rule("tpm", "TPM 2.0", 6);
    checks.push(match scan.security.tpm.get() {
        Err(reason) => rule.unknown(reason),
        Ok(t) if !t.present => rule.warn("No TPM found", "Windows 11 needs TPM 2.0. Check whether it is turned off in the BIOS."),
        Ok(t) => match t.version.as_deref() {
            Some("2.0") => rule.pass("Present"),
            Some(v) => rule.warn(format!("Version {v}"), "This laptop does not meet the Windows 11 requirements."),
            None => rule.unknown("Present, version not reported"),
        },
    });

    let rule = Rule("secureboot", "Secure Boot", 2);
    checks.push(match scan.security.secure_boot.get() {
        Err(reason) => rule.unknown(reason),
        Ok(true) => rule.pass("On"),
        Ok(false) => rule.note("Off", "Secure Boot is off. It can usually be turned on in the BIOS."),
    });

    let rule = Rule("activation", "Windows activation", 5);
    checks.push(match scan.security.activated.get() {
        Err(reason) => rule.unknown(reason),
        Ok(true) => rule.pass("Activated"),
        Ok(false) => rule.warn("Not activated", "Windows has no valid license here. Ask for one or price it in."),
    });

    let rule = Rule("ownership", "Company lock", 15);
    checks.push(match scan.security.ownership.get() {
        Err(reason) => rule.unknown(reason),
        Ok(o) if !o.signs.is_empty() => rule.critical(
            o.signs.join(". "),
            "A company still controls this laptop and may lock it. Do not buy until the company releases it.",
        ),
        Ok(o) if o.work_account => rule.note("A work or school account is added", "Ask the seller to remove the account and reset the laptop."),
        Ok(_) => rule.pass("No sign of company control"),
    });

    let rule = Rule("activationlock", "Activation Lock", 15);
    checks.push(match scan.security.activation_lock.get() {
        Err(reason) => rule.unknown(reason),
        Ok(false) => rule.pass("Off"),
        Ok(true) => rule.critical(
            "On",
            "The Mac is tied to someone's Apple Account and is useless without it. Do not pay until the seller signs out and this check passes.",
        ),
    });

    let rule = Rule("integrity", "System Integrity Protection", 2);
    checks.push(match scan.security.system_integrity.get() {
        Err(reason) => rule.unknown(reason),
        Ok(true) => rule.pass("On"),
        Ok(false) => rule.note("Off", "A core macOS protection is turned off. Reinstall macOS after you buy."),
    });

    let rule = Rule("bitlocker", "Drive encryption", 2);
    checks.push(match scan.security.encryption.get().map(String::as_str) {
        Err(reason) => rule.unknown(reason),
        Ok("Off") => rule.pass("Off"),
        Ok(state) => rule.note(
            format!("{}: {state}", if scan.platform == Platform::Mac { "FileVault" } else { "BitLocker" }),
            "Have the seller erase the laptop and set it up in front of you, or ask for the recovery key.",
        ),
    });

    let rule = Rule("devices", "Device faults", 8);
    checks.push(match scan.devices.faults.get() {
        Err(reason) => rule.unknown(reason),
        Ok(list) if list.is_empty() => rule.pass("Windows reports no faulty devices"),
        Ok(list) => {
            // Codes 22 (turned off) and 28 (no driver) are settings, not broken hardware.
            let names: Vec<_> = list.iter().map(|f| format!("{} (code {})", f.name, f.code)).collect();
            if list.iter().all(|f| matches!(f.code, 22 | 28)) {
                rule.note(names.join(", "), "Install the missing drivers or turn the devices on, then scan again.")
            } else {
                rule.warn(names.join(", "), "Windows reports a device problem. Ask the seller to show it working.")
            }
        }
    });
}

fn hands_on(scan: &Scan, tests: &[TestResult], checks: &mut Vec<Check>) {
    let desktop = matches!(&scan.system.chassis, Reading::Ok { value } if !value.portable);
    for (id, title, weight, advice) in TESTS {
        if desktop && matches!(id, "charging" | "hinges" | "touchpad") {
            continue;
        }
        let rule = Rule(id, title, weight);
        let result = tests.iter().find(|t| t.id == id);
        let note = result.map(|t| t.note.trim()).unwrap_or_default();
        let describe = |fallback: &str| if note.is_empty() { fallback.to_string() } else { note.to_string() };
        checks.push(match result.and_then(|t| t.outcome) {
            None => rule.unknown("Not tested"),
            Some(Outcome::Pass) => rule.pass(describe("Tested, no fault found")),
            Some(Outcome::Issue) => rule.warn(describe("Fault found by the tester"), advice),
        });
    }
}

pub fn evaluate(scan: &Scan, tests: &[TestResult]) -> Verdict {
    let mut checks = Vec::new();
    battery(scan, &mut checks);
    storage(scan, &mut checks);
    platform(scan, &mut checks);
    checks.retain(|c| !(c.status == Status::Unknown && c.detail == NOT_APPLICABLE));
    hands_on(scan, tests, &mut checks);

    let has = |s: Status| checks.iter().any(|c| c.status == s);
    let level = if has(Status::Critical) {
        Level::Avoid
    } else if has(Status::Warning) {
        Level::Negotiate
    } else {
        Level::Recommended
    };

    let total: u32 = checks.iter().map(|c| c.weight).sum();
    let answered: u32 = checks.iter().filter(|c| c.status != Status::Unknown).map(|c| c.weight).sum();
    let earned: f64 = checks
        .iter()
        .map(|c| {
            f64::from(c.weight)
                * match c.status {
                    Status::Pass => 1.0,
                    Status::Note => 0.8,
                    Status::Warning => 0.4,
                    Status::Critical | Status::Unknown => 0.0,
                }
        })
        .sum();
    // The cap keeps one serious fault from hiding behind many good results.
    let cap = match level {
        Level::Recommended => 100,
        Level::Negotiate => 79,
        Level::Avoid => 39,
    };
    let score = (answered > 0).then(|| ((earned * 100.0 / f64::from(answered)).round() as u32).min(cap));

    let provisional = has(Status::Unknown);
    Verdict {
        level,
        // Never advise buying while checks are still open.
        label: if provisional && level == Level::Recommended {
            "No faults found so far"
        } else {
            level.label()
        },
        score,
        coverage: (answered * 100).checked_div(total).unwrap_or(0),
        provisional,
        checks,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::model::Scan;
    use serde_json::{Value, json};

    fn ok(value: Value) -> Value {
        json!({ "status": "ok", "value": value })
    }

    /// A healthy laptop in the same JSON shape the probe scripts produce.
    pub fn healthy() -> Value {
        json!({
            "platform": "windows", "scannedAt": "2026-01-01 10:00:00", "elevated": true,
            "totalMemoryBytes": 16_900_000_000u64, "uptimeSeconds": 60,
            "system": {
                "computer": ok(json!({ "manufacturer": "Dell", "model": "Latitude 7420", "sku": null })),
                "bios": ok(json!({ "serial": "ABC1234", "vendor": "Dell", "version": "1.2", "released": "2024-01-01" })),
                "board": ok(json!({ "manufacturer": null, "product": null, "serial": null })),
                "chassis": ok(json!({ "portable": true, "types": [10] })),
                "os": ok(json!({ "name": "Windows 11 Pro", "version": "25H2", "build": "1", "architecture": "64-bit", "installed": null })),
                "cpu": ok(json!({ "name": "Core i5", "cores": 4, "threads": 8, "maxMhz": 2600, "l3Kb": 8192, "virtualization": true })),
                "memory": ok(json!([{ "slot": null, "bytes": 17_179_869_184u64, "kind": "DDR4", "ratedMhz": 3200, "runningMhz": 3200, "manufacturer": null, "part": null }])),
                "memorySlots": ok(json!(2))
            },
            "graphics": { "adapters": ok(json!([])), "displays": ok(json!([])) },
            "storage": {
                "disks": ok(json!([{ "name": "Test SSD", "kind": "SSD", "bus": "NVMe", "bytes": 512_000_000_000u64, "health": "Healthy", "firmware": null, "system": true,
                    "reliability": ok(json!({ "wearPercent": 5, "hours": 2000, "temperatureC": 35.0, "uncorrectedErrors": 0 })) }])),
                "smartPrediction": ok(json!({ "checked": 1, "failing": 0 }))
            },
            "power": {
                "batteries": ok(json!([{ "name": null, "manufacturer": null, "chemistry": "LiP", "design": 60000, "full": 54000, "unit": "mWh", "cycles": 200, "condition": null }])),
                "charge": ok(json!({ "percent": 80, "onMains": true }))
            },
            "security": {
                "tpm": ok(json!({ "present": true, "version": "2.0" })), "secureBoot": ok(json!(true)), "activated": ok(json!(true)),
                "encryption": ok(json!("Off")), "ownership": ok(json!({ "signs": [], "workAccount": false }))
            },
            "devices": { "faults": ok(json!([])), "network": ok(json!([])), "peripherals": ok(json!([])), "temperatureC": ok(json!(48.0)) }
        })
    }

    /// The healthy laptop with one value replaced, addressed by JSON pointer.
    pub fn scan_with(pointer: &str, value: Value) -> Scan {
        let mut data = healthy();
        if !pointer.is_empty() {
            *data.pointer_mut(pointer).expect("pointer exists") = value;
        }
        serde_json::from_value(data).expect("valid scan")
    }

    pub fn all_tests(outcome: Outcome) -> Vec<TestResult> {
        TESTS
            .iter()
            .map(|t| TestResult { id: t.0.into(), outcome: Some(outcome), note: String::new() })
            .collect()
    }

    fn status(v: &Verdict, id: &str) -> Option<Status> {
        v.checks.iter().find(|c| c.id == id).map(|c| c.status)
    }

    fn judge(pointer: &str, value: Value) -> Verdict {
        evaluate(&scan_with(pointer, value), &all_tests(Outcome::Pass))
    }

    #[test]
    fn healthy_laptop_is_recommended() {
        let v = judge("", Value::Null);
        assert_eq!((v.level, v.score, v.coverage, v.provisional), (Level::Recommended, Some(100), 100, false));
        assert_eq!(v.label, "Recommended to buy");
    }

    #[test]
    fn battery_thresholds() {
        for (full, expected, level) in [
            (48000, Status::Pass, Level::Recommended),
            (47999, Status::Warning, Level::Negotiate),
            (36000, Status::Warning, Level::Negotiate),
            (35999, Status::Critical, Level::Avoid),
        ] {
            let v = judge("/power/batteries/value/0/full", json!(full));
            assert_eq!((status(&v, "battery"), v.level), (Some(expected), level), "{full} mWh");
        }
    }

    #[test]
    fn missing_battery_depends_on_the_kind_of_pc() {
        let laptop = judge("/power/batteries/value", json!([]));
        assert_eq!(status(&laptop, "battery"), Some(Status::Warning));
        let mut data = healthy();
        data["power"]["batteries"]["value"] = json!([]);
        data["system"]["chassis"]["value"]["portable"] = json!(false);
        let desktop = evaluate(&serde_json::from_value(data).unwrap(), &[]);
        assert_eq!(status(&desktop, "battery"), None);
        assert_eq!(status(&desktop, "hinges"), None);
    }

    #[test]
    fn battery_without_design_capacity_is_unknown() {
        let v = judge("/power/batteries/value/0/design", json!(0));
        assert_eq!(status(&v, "battery"), Some(Status::Unknown));
    }

    #[test]
    fn failing_drive_and_company_lock_mean_avoid() {
        let drive = judge("/storage/disks/value/0/health", json!("Unhealthy"));
        let smart = judge("/storage/smartPrediction/value/failing", json!(1));
        let company = judge("/security/ownership/value/signs", json!(["Joined to company domain corp"]));
        for v in [drive, smart, company] {
            assert_eq!(v.level, Level::Avoid);
            assert!(v.score.unwrap() <= 39);
        }
    }

    #[test]
    fn unreadable_values_never_pass() {
        let v = judge("/storage/disks", json!({ "status": "unavailable", "reason": "Needs Administrator" }));
        assert_eq!(status(&v, "disk"), Some(Status::Unknown));
        assert!(v.provisional && v.coverage < 100);
    }

    #[test]
    fn untested_items_keep_the_verdict_provisional() {
        let v = evaluate(&scan_with("", Value::Null), &[]);
        assert!(v.provisional);
        assert_eq!(status(&v, "display"), Some(Status::Unknown));
        assert_eq!(v.label, "No faults found so far");
    }

    #[test]
    fn reported_fault_means_negotiate_and_keeps_the_note() {
        let mut tests = all_tests(Outcome::Pass);
        tests[0] = TestResult { id: "display".into(), outcome: Some(Outcome::Issue), note: "Two dead pixels".into() };
        let v = evaluate(&scan_with("", Value::Null), &tests);
        assert_eq!(v.level, Level::Negotiate);
        assert!(v.checks.iter().any(|c| c.detail == "Two dead pixels" && c.advice.is_some()));
    }

    #[test]
    fn missing_driver_is_only_a_note() {
        let v = judge("/devices/faults/value", json!([{ "name": "PCI Device", "code": 28 }]));
        assert_eq!((status(&v, "devices"), v.level), (Some(Status::Note), Level::Recommended));
        let v = judge("/devices/faults/value", json!([{ "name": "Wi-Fi", "code": 10 }]));
        assert_eq!(v.level, Level::Negotiate);
    }

    /// A healthy MacBook: Windows-only readings are absent, Mac readings are present.
    fn mac(lock: Value) -> Verdict {
        let mut data = healthy();
        data["platform"] = json!("mac");
        data["security"] = json!({
            "encryption": ok(json!("Off")), "ownership": ok(json!({ "signs": [], "workAccount": false })),
            "activationLock": lock, "systemIntegrity": ok(json!(true))
        });
        data["devices"].as_object_mut().unwrap().remove("faults");
        data["storage"]["disks"]["value"][0]["reliability"] = json!({ "status": "unavailable", "reason": "macOS does not report this" });
        evaluate(&serde_json::from_value(data).unwrap(), &all_tests(Outcome::Pass))
    }

    #[test]
    fn healthy_mac_is_recommended_without_windows_checks() {
        let v = mac(ok(json!(false)));
        assert_eq!((v.level, v.score, v.provisional), (Level::Recommended, Some(100), false));
        for id in ["tpm", "secureboot", "activation", "devices", "wear"] {
            assert_eq!(status(&v, id), None, "{id}");
        }
        assert_eq!(status(&judge("", Value::Null), "activationlock"), None);
    }

    #[test]
    fn activation_lock_means_avoid_and_unknown_stays_open() {
        assert_eq!(mac(ok(json!(true))).level, Level::Avoid);
        let v = mac(json!({ "status": "unavailable", "reason": "macOS does not report this" }));
        assert_eq!((status(&v, "activationlock"), v.provisional), (Some(Status::Unknown), true));
    }

    #[test]
    fn battery_marked_for_service_is_a_warning() {
        let v = judge("/power/batteries/value/0/condition", json!("Check Battery"));
        assert_eq!(status(&v, "battery"), Some(Status::Warning));
    }

    /// docs/scoring.md promises exact points, totals and examples. This keeps the promise.
    #[test]
    fn scoring_page_matches_the_code() {
        let page = include_str!("../../docs/scoring.md");
        for (v, total) in [(judge("", Value::Null), 160), (mac(ok(json!(false))), 144)] {
            for c in &v.checks {
                assert!(page.contains(&format!("| {} | {} |", c.title, c.weight)), "{} {}", c.title, c.weight);
            }
            assert_eq!(v.checks.iter().map(|c| c.weight).sum::<u32>(), total);
            assert!(page.contains(&format!("**{total} points**")));
        }

        let mut tests = all_tests(Outcome::Pass);
        tests[1].outcome = Some(Outcome::Issue);
        let v = evaluate(&scan_with("/power/batteries/value/0/full", json!(43200)), &tests);
        assert_eq!((v.level, v.score), (Level::Negotiate, Some(79)));
        assert_eq!(v.checks.iter().filter(|c| c.status == Status::Warning).map(|c| c.weight).sum::<u32>(), 23);

        let mut data = healthy();
        data["power"]["batteries"]["value"][0]["full"] = json!(32400);
        data["security"]["ownership"]["value"]["signs"] = json!(["Registered for Windows Autopilot"]);
        let v = evaluate(&serde_json::from_value(data).unwrap(), &all_tests(Outcome::Pass));
        assert_eq!((v.level, v.score), (Level::Avoid, Some(39)));
        assert_eq!(v.checks.iter().filter(|c| c.status == Status::Pass).map(|c| c.weight).sum::<u32>(), 130);
    }

    #[test]
    fn limits_from_the_scoring_page() {
        let cases = [
            ("/power/batteries/value/0/cycles", json!(799), "cycles", Status::Pass),
            ("/power/batteries/value/0/cycles", json!(800), "cycles", Status::Warning),
            ("/storage/disks/value/0/reliability/value/wearPercent", json!(49), "wear", Status::Pass),
            ("/storage/disks/value/0/reliability/value/wearPercent", json!(50), "wear", Status::Warning),
            ("/storage/disks/value/0/reliability/value/wearPercent", json!(90), "wear", Status::Critical),
            ("/storage/disks/value/0/reliability/value/hours", json!(19_999), "hours", Status::Pass),
            ("/storage/disks/value/0/reliability/value/hours", json!(20_000), "hours", Status::Warning),
            ("/storage/disks/value/0/reliability/value/uncorrectedErrors", json!(1), "disk", Status::Warning),
            ("/storage/disks/value/0/kind", json!("HDD"), "disktype", Status::Warning),
            ("/system/memory/value/0/bytes", json!(8u64 << 30), "memory", Status::Pass),
            ("/system/memory/value/0/bytes", json!(4u64 << 30), "memory", Status::Warning),
            ("/security/tpm/value/version", json!("1.2"), "tpm", Status::Warning),
            ("/security/secureBoot/value", json!(false), "secureboot", Status::Note),
            ("/security/activated/value", json!(false), "activation", Status::Warning),
            ("/security/encryption/value", json!("On"), "bitlocker", Status::Note),
            ("/security/ownership/value/workAccount", json!(true), "ownership", Status::Note),
        ];
        for (pointer, value, id, expected) in cases {
            let v = judge(pointer, value.clone());
            assert_eq!(status(&v, id), Some(expected), "{pointer} = {value}");
        }
    }
}
