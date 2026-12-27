//! Self-contained HTML and JSON reports. The HTML version is also what gets printed.
use crate::model::{Battery, NOT_APPLICABLE, Platform, Reading, Scan, TestResult};
use crate::verdict::{Check, Level, Status, Verdict};
use serde::Deserialize;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const LOGO: &str = include_str!("../../public/SpecVerdict.svg");
const STYLE: &str = include_str!("report.css");

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Html,
    Json,
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn size(bytes: u64) -> String {
    format!("{:.0} GB", bytes as f64 / 1_073_741_824.0)
}

/// Drive makers count in decimal units, so drives are shown the way they are sold.
fn drive_size(bytes: u64) -> String {
    if bytes >= 1_000_000_000_000 {
        format!("{:.1} TB", bytes as f64 / 1e12)
    } else {
        format!("{:.0} GB", bytes as f64 / 1e9)
    }
}

pub fn battery_capacity(b: &Battery) -> String {
    if b.unit == "%" { format!("{}% of original capacity", b.full) } else { format!("{} of {} {}", b.full, b.design, b.unit) }
}

type Row = (String, String);

fn row(name: &str, value: impl Into<String>) -> Row {
    (name.to_string(), value.into())
}

fn show<T>(name: &str, reading: &Reading<T>, format: impl Fn(&T) -> String) -> Row {
    match reading.get() {
        Ok(value) => row(name, format(value)),
        Err(reason) => row(name, format!("Not available: {reason}")),
    }
}

fn show_list<T>(name: &str, reading: &Reading<Vec<T>>, format: impl Fn(&T) -> Row) -> Vec<Row> {
    match reading.get() {
        Ok(list) if list.is_empty() => vec![row(name, "None found")],
        Ok(list) => list.iter().map(format).collect(),
        Err(reason) => vec![row(name, format!("Not available: {reason}"))],
    }
}

fn join(parts: &[Option<String>]) -> String {
    parts.iter().flatten().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(", ")
}

fn specs(scan: &Scan) -> Vec<(&'static str, Vec<Row>)> {
    let mac = scan.platform == Platform::Mac;
    let os = scan.platform.name();
    let on = |b: &bool| if *b { "On" } else { "Off" }.to_string();
    let system = vec![
        row("Model", scan.model_name()),
        row("Serial number", scan.serial().unwrap_or("Not set by the manufacturer")),
        show(if mac { "Firmware" } else { "BIOS" }, &scan.system.bios, |b| join(&[b.vendor.clone(), b.version.clone(), b.released.clone()])),
        show(os, &scan.system.os, |o| format!("{} {}, build {}", o.name, o.version, o.build)),
        show("Processor", &scan.system.cpu, |c| {
            let speed = if c.max_mhz > 0 { format!(", {} MHz", c.max_mhz) } else { String::new() };
            format!("{}, {} cores, {} threads{speed}", c.name, c.cores, c.threads)
        }),
    ];
    let mut memory = show_list("Memory", &scan.system.memory, |m| {
        row(
            m.slot.as_deref().unwrap_or("Module"),
            join(&[Some(size(m.bytes)), m.kind.clone(), (m.running_mhz > 0).then(|| format!("{} MHz", m.running_mhz)), m.manufacturer.clone(), m.part.clone()]),
        )
    });
    memory.push(show("Slots", &scan.system.memory_slots, u32::to_string));
    let mut disks = Vec::new();
    disks.extend(show_list("Drives", &scan.storage.disks, |d| {
        let life = match d.reliability.get() {
            Err(reason) => format!("wear not available: {reason}"),
            Ok(r) => join(&[
                r.wear_percent.map(|w| format!("{w}% worn")),
                r.hours.map(|h| format!("{h} hours")),
                r.temperature_c.map(|t| format!("{t:.0} C")),
            ]),
        };
        row(&d.name, join(&[Some(format!("{} {}", d.bus, d.kind)), Some(drive_size(d.bytes)), Some(d.health.clone()), Some(life)]))
    }));
    let battery = show_list("Battery", &scan.power.batteries, |b| {
        let cycles = if b.cycles > 0 { format!("{} cycles", b.cycles) } else { "cycles not reported".into() };
        row(b.name.as_deref().unwrap_or("Battery"), join(&[Some(battery_capacity(b)), Some(cycles), b.condition.as_ref().map(|c| format!("condition: {c}"))]))
    });
    let mut graphics = show_list("Graphics", &scan.graphics.adapters, |a| {
        row("Graphics", join(&[Some(a.name.clone()), a.vram_bytes.map(|v| format!("{:.1} GB", v as f64 / 1_073_741_824.0)), a.driver.as_ref().map(|d| format!("driver {d}"))]))
    });
    graphics.extend(show_list("Displays", &scan.graphics.displays, |d| {
        row(
            if d.built_in { "Built-in screen" } else { "External screen" },
            join(&[d.name.clone(), d.inches.map(|i| format!("{i:.1} inch")), d.width.zip(d.height).map(|(w, h)| format!("{w} x {h}"))]),
        )
    }));
    let mut security = vec![
        show("TPM", &scan.security.tpm, |t| match (&t.version, t.present) {
            (Some(v), _) => format!("Version {v}"),
            (None, true) => "Present, version not reported".into(),
            (None, false) => "Not found".into(),
        }),
        show("Secure Boot", &scan.security.secure_boot, on),
        show("Windows activated", &scan.security.activated, |a| if *a { "Yes" } else { "No" }.into()),
        show(if mac { "FileVault" } else { "BitLocker" }, &scan.security.encryption, String::clone),
        show("Activation Lock", &scan.security.activation_lock, on),
        show("System Integrity Protection", &scan.security.system_integrity, on),
        show("Company control", &scan.security.ownership, |o| if o.signs.is_empty() { "None found".into() } else { o.signs.join(". ") }),
    ];
    let skipped = format!("Not available: {NOT_APPLICABLE}");
    security.retain(|(_, value)| *value != skipped);
    let mut devices = show_list("Network", &scan.devices.network, |n| row(&n.kind, n.name.clone()));
    devices.extend(show_list("Peripherals", &scan.devices.peripherals, |p| row(&p.kind, p.name.clone())));
    vec![
        ("System", system),
        ("Memory", memory),
        ("Storage", disks),
        ("Battery", battery),
        ("Graphics and screens", graphics),
        ("Security", security),
        ("Devices", devices),
    ]
}

fn status_text(status: Status) -> (&'static str, &'static str) {
    match status {
        Status::Pass => ("pass", "Pass"),
        Status::Note => ("note", "Note"),
        Status::Warning => ("warning", "Warning"),
        Status::Critical => ("critical", "Critical"),
        Status::Unknown => ("unknown", "Not checked"),
    }
}

fn check_row(check: &Check) -> String {
    let (class, label) = status_text(check.status);
    format!(
        "<tr><th>{}</th><td>{}</td><td class=\"{class}\">{label}</td></tr>",
        escape(check.title),
        escape(&check.detail)
    )
}

pub fn html(scan: &Scan, verdict: &Verdict, tests: &[TestResult]) -> String {
    let model = escape(&scan.model_name());
    let serial = escape(scan.serial().unwrap_or("Not set by the manufacturer"));
    let level = match verdict.level {
        Level::Recommended => "pass",
        Level::Negotiate => "warning",
        Level::Avoid => "critical",
    };
    let score = verdict.score.map_or("No score".into(), |s| format!("{s} / 100"));
    let mut page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>SpecVerdict report: {model}</title><style>{STYLE}</style></head><body>\
         <header>{LOGO}<div><h1>SpecVerdict</h1><p>Laptop inspection report</p></div></header>\
         <dl><dt>Model</dt><dd>{model}</dd><dt>Serial number</dt><dd>{serial}</dd><dt>Scanned</dt><dd>{}</dd><dt>{}</dt><dd>{}</dd></dl>\
         <section class=\"verdict {level}\"><h2>{}</h2><strong>{score}</strong></section>",
        escape(&scan.scanned_at),
        if scan.platform == Platform::Mac { "System" } else { "Access" },
        match (scan.platform, scan.elevated) {
            (Platform::Mac, _) => "macOS",
            (_, true) => "Administrator",
            (_, false) => "Standard user",
        },
        verdict.label,
    );
    if verdict.provisional {
        let open: Vec<_> = verdict.checks.iter().filter(|c| c.status == Status::Unknown).map(|c| c.title).collect();
        let _ = write!(
            page,
            "<p class=\"open\">Provisional: {}% of the checks have an answer. Still open: {}.</p>",
            verdict.coverage,
            escape(&open.join(", "))
        );
    }
    let notes: Vec<_> = verdict.checks.iter().filter_map(|c| c.advice.as_ref().map(|a| (c.title, a))).collect();
    if !notes.is_empty() {
        page.push_str("<h2>Raise with the seller</h2><ul>");
        for (title, advice) in notes {
            let _ = write!(page, "<li><b>{}:</b> {}</li>", escape(title), escape(advice));
        }
        page.push_str("</ul>");
    }
    page.push_str("<h2>Checks</h2><table>");
    page.extend(verdict.checks.iter().map(check_row));
    page.push_str("</table>");
    for (title, rows) in specs(scan) {
        let _ = write!(page, "<h2>{title}</h2><table>");
        for (name, value) in rows {
            let _ = write!(page, "<tr><th>{}</th><td>{}</td></tr>", escape(&name), escape(&value));
        }
        page.push_str("</table>");
    }
    let done = tests.iter().filter(|t| t.outcome.is_some()).count();
    let _ = write!(page, "<footer>SpecVerdict 1.0. Hands-on tests recorded: {done}.</footer></body></html>");
    page
}

fn file_name(scan: &Scan, extension: &str) -> String {
    let clean = |text: &str| -> String {
        let safe: String = text.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        safe.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-").chars().take(48).collect()
    };
    let serial = scan.serial().map(|s| format!("_{}", clean(s))).unwrap_or_default();
    let time = chrono::Local::now().format("%Y%m%d-%H%M%S");
    format!("SpecVerdict_{}{serial}_{time}.{extension}", clean(&scan.model_name()))
}

pub fn save(format: Format, folder: &Path, scan: &Scan, verdict: &Verdict, tests: &[TestResult]) -> Result<PathBuf, String> {
    let (extension, content) = match format {
        Format::Html => ("html", html(scan, verdict, tests)),
        Format::Json => (
            "json",
            serde_json::to_string_pretty(&serde_json::json!({ "verdict": verdict, "tests": tests, "scan": scan }))
                .map_err(|e| e.to_string())?,
        ),
    };
    let path = folder.join(file_name(scan, extension));
    std::fs::write(&path, content)
        .map_err(|e| format!("Could not save to {}: {e}. Choose another folder.", folder.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Outcome;
    use crate::verdict::{evaluate, tests::{all_tests, scan_with}};
    use serde_json::json;

    #[test]
    fn report_escapes_text_and_states_gaps() {
        let scan = scan_with("/system/computer/value/model", json!("<script>alert(1)</script>"));
        let page = html(&scan, &evaluate(&scan, &[]), &[]);
        assert!(!page.contains("<script>"));
        assert!(page.contains("&lt;script&gt;"));
        assert!(page.contains("Provisional"));
        assert!(!page.contains('\u{2014}'));
    }

    #[test]
    fn saves_both_formats_with_safe_names() {
        let folder = std::env::temp_dir().join(format!("specverdict-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let scan = scan_with("/system/bios/value/serial", json!("A/B:C*1"));
        let tests = all_tests(Outcome::Pass);
        let verdict = evaluate(&scan, &tests);
        for format in [Format::Html, Format::Json] {
            let path = save(format, &folder, &scan, &verdict, &tests).unwrap();
            assert!(path.file_name().unwrap().to_str().unwrap().starts_with("SpecVerdict_Dell-Latitude-7420_A-B-C-1_"));
            assert!(std::fs::metadata(&path).unwrap().len() > 500);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn unwritable_folder_gives_a_clear_error() {
        let scan = scan_with("", json!(null));
        let error = save(Format::Json, Path::new(r"C:\no-such-folder-specverdict"), &scan, &evaluate(&scan, &[]), &[]).unwrap_err();
        assert!(error.contains("Choose another folder"));
    }
}
