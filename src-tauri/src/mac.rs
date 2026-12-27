//! Hardware readings on macOS, from the command line tools that ship with it.
//! Fetching and parsing are separate so the parsers can be tested on any system.
use crate::command;
use crate::model::*;
use serde_json::Value;
use std::process::Command;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(40);
const NOT_REPORTED: &str = "macOS does not report this";

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    command::run(Command::new(program).args(args), LIMIT)
}

fn profile(types: &[&str]) -> Result<Value, String> {
    let mut args = vec!["-json"];
    args.extend(types);
    let text = run("/usr/sbin/system_profiler", &args)?;
    serde_json::from_str(&text).map_err(|e| format!("Unreadable answer from macOS: {e}"))
}

fn list<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> Option<String> {
    let t = value.as_str()?.trim();
    (!t.is_empty() && !t.eq_ignore_ascii_case("empty") && !t.eq_ignore_ascii_case("unknown")).then(|| t.to_string())
}

/// First number in a text such as "8 GB", "2667 MHz" or "89%".
fn number(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let rest = &text[start..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn bytes(text: &str) -> Option<u64> {
    let unit = match () {
        () if text.contains("TB") => 1u64 << 40,
        () if text.contains("GB") => 1 << 30,
        () if text.contains("MB") => 1 << 20,
        () => return None,
    };
    Some((number(text)? * unit as f64) as u64)
}

/// Value of a line such as "hw.physicalcpu: 8".
fn field<'a>(output: &'a str, key: &str) -> Option<&'a str> {
    output.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key).then(|| value.trim())
    })
}

/// Top-level value from `ioreg` text output. Nested values have no spaces around the equals sign.
fn registry(output: &str, key: &str) -> Option<u64> {
    let start = format!("\"{key}\" = ");
    output.lines().find_map(|line| line.trim_start_matches([' ', '|']).strip_prefix(&start)?.trim().parse().ok())
}

fn some<T>(value: Option<T>) -> Reading<T> {
    value.map_or_else(|| Reading::missing(NOT_REPORTED), |value| Reading::Ok { value })
}

fn from_result<T>(value: Result<T, String>) -> Reading<T> {
    match value {
        Ok(value) => Reading::Ok { value },
        Err(reason) => Reading::Unavailable { reason },
    }
}

fn parse_system(data: &Value, sysctl: &str) -> SystemInfo {
    let hw = &data["SPHardwareDataType"][0];
    let name = text(&hw["machine_name"]);
    let count = |key: &str| field(sysctl, key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);

    let os = data["SPSoftwareDataType"][0]["os_version"].as_str().map(|full| {
        // "macOS 14.5 (23F79)"
        let (left, build) = full.split_once(" (").unwrap_or((full, ""));
        let (name, version) = left.rsplit_once(' ').unwrap_or((left, ""));
        Os {
            name: name.into(),
            version: version.into(),
            build: build.trim_end_matches(')').into(),
            architecture: if hw["chip_type"].is_string() { "Apple silicon" } else { "Intel" }.into(),
            installed: None,
        }
    });
    let cpu = text(&hw["chip_type"]).or_else(|| text(&hw["cpu_type"])).map(|name| Cpu {
        name,
        cores: count("hw.physicalcpu") as u32,
        threads: count("hw.logicalcpu") as u32,
        max_mhz: (count("hw.cpufrequency_max") / 1_000_000) as u32,
        l3_kb: count("hw.l3cachesize") / 1024,
        virtualization: true,
    });

    let entries = list(data, "SPMemoryDataType");
    // Intel Macs list modules one level down. Apple silicon gives one entry for all memory.
    let slots: Vec<&Value> = entries.iter().flat_map(|e| list(e, "_items")).collect();
    let module = |m: &Value, size: &Value, slot: Option<String>| {
        let mhz = m["dimm_speed"].as_str().and_then(number).unwrap_or(0.0) as u32;
        Some(MemoryModule {
            slot,
            bytes: bytes(size.as_str()?)?,
            kind: text(&m["dimm_type"]),
            rated_mhz: mhz,
            running_mhz: mhz,
            manufacturer: text(&m["dimm_manufacturer"]),
            part: text(&m["dimm_part_number"]),
        })
    };
    let memory: Vec<_> = if slots.is_empty() {
        entries.iter().filter_map(|m| module(m, &m["SPMemoryDataType"], Some("Built in".into()))).collect()
    } else {
        slots.iter().filter_map(|m| module(m, &m["dimm_size"], text(&m["_name"]))).collect()
    };

    SystemInfo {
        computer: some(name.clone().map(|name| Computer {
            manufacturer: Some("Apple".into()),
            model: Some(match text(&hw["machine_model"]) {
                Some(id) => format!("{name} ({id})"),
                None => name,
            }),
            sku: text(&hw["model_number"]),
        })),
        bios: Reading::Ok {
            value: Bios {
                serial: text(&hw["serial_number"]),
                vendor: Some("Apple".into()),
                version: text(&hw["boot_rom_version"]),
                released: None,
            },
        },
        board: Reading::missing(NOT_REPORTED),
        chassis: some(name.map(|n| Chassis { portable: n.contains("MacBook"), types: vec![] })),
        os: some(os),
        cpu: some(cpu),
        memory: if memory.is_empty() { Reading::missing(NOT_REPORTED) } else { Reading::Ok { value: memory } },
        memory_slots: if slots.is_empty() {
            Reading::missing("The memory is built in and cannot be upgraded")
        } else {
            Reading::Ok { value: slots.len() as u32 }
        },
    }
}

fn parse_graphics(data: &Value) -> Graphics {
    let chips = list(data, "SPDisplaysDataType");
    let adapters = chips
        .iter()
        .filter_map(|c| {
            Some(Adapter {
                name: text(&c["sppci_model"]).or_else(|| text(&c["_name"]))?,
                vram_bytes: c["spdisplays_vram"].as_str().or(c["spdisplays_vram_shared"].as_str()).and_then(bytes),
                driver: None,
                driver_date: None,
                width: None,
                height: None,
                refresh_hz: None,
            })
        })
        .collect();
    let displays = chips
        .iter()
        .flat_map(|c| list(c, "spdisplays_ndrvs"))
        .map(|d| {
            let pixels = d["_spdisplays_pixels"].as_str().or(d["spdisplays_pixelresolution"].as_str()).unwrap_or_default();
            let size = pixels.split_once('x').map(|(w, h)| (number(w), number(h)));
            Display {
                name: text(&d["_name"]),
                built_in: d["spdisplays_connection_type"].as_str() == Some("spdisplays_internal"),
                inches: None,
                width: size.and_then(|s| s.0).map(|w| w as u32),
                height: size.and_then(|s| s.1).map(|h| h as u32),
            }
        })
        .collect();
    Graphics { adapters: Reading::Ok { value: adapters }, displays: Reading::Ok { value: displays } }
}

/// `diskutil` names the physical part of the system volume, for example disk0s2.
fn system_disk(diskutil: &str) -> Option<String> {
    let part = field(diskutil, "APFS Physical Store").or_else(|| field(diskutil, "Part of Whole"))?;
    let digits = part.strip_prefix("disk")?;
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    Some(format!("disk{}", &digits[..end]))
}

fn parse_storage(data: &Value, diskutil: &str) -> Storage {
    let system = system_disk(diskutil);
    let disks: Vec<_> = [("SPNVMeDataType", "NVMe"), ("SPSerialATADataType", "SATA")]
        .into_iter()
        .flat_map(|(key, bus)| list(data, key).iter().flat_map(|c| list(c, "_items")).map(move |d| (bus, d)))
        .filter_map(|(bus, d)| {
            // Optical drives have no size.
            let size = d["size_in_bytes"].as_u64()?;
            let medium = d["spsata_medium_type"].as_str().unwrap_or_default();
            Some(Disk {
                name: text(&d["device_model"]).or_else(|| text(&d["_name"])).unwrap_or_else(|| "Drive".into()),
                kind: if bus == "NVMe" || medium.contains("Solid") {
                    "SSD"
                } else if medium.contains("Rotational") {
                    "HDD"
                } else {
                    "Unknown type"
                }
                .into(),
                bus: bus.into(),
                bytes: size,
                health: match d["smart_status"].as_str() {
                    Some("Verified") => "Healthy",
                    Some("Failing") => "Unhealthy",
                    _ => "Unknown",
                }
                .into(),
                firmware: text(&d["device_revision"]),
                system: d["bsd_name"].is_string() && d["bsd_name"].as_str() == system.as_deref(),
                reliability: Reading::missing(NOT_REPORTED),
            })
        })
        .collect();
    Storage { disks: Reading::Ok { value: disks }, smart_prediction: Reading::missing(NOT_REPORTED) }
}

fn parse_power(data: &Value, ioreg: &str, pmset: &str) -> Power {
    let info = list(data, "SPPowerDataType").iter().find(|p| p["sppower_battery_health_info"].is_object());
    let Some(info) = info else {
        return Power { batteries: Reading::Ok { value: vec![] }, charge: Reading::missing("No battery") };
    };
    let health = &info["sppower_battery_health_info"];
    let model = &info["sppower_battery_model_info"];
    let design = registry(ioreg, "DesignCapacity");
    // The first value is what System Settings bases its percentage on. Older systems only have the others,
    // and on Apple silicon MaxCapacity is a percentage, which is why small values are ignored.
    let full = ["NominalChargeCapacity", "AppleRawMaxCapacity", "MaxCapacity"]
        .iter()
        .find_map(|key| registry(ioreg, key).filter(|v| *v > 100));
    let cycles = health["sppower_battery_cycle_count"].as_u64().or_else(|| registry(ioreg, "CycleCount"));
    // Without raw values, the percentage macOS shows still gives the health.
    let shown = health["sppower_battery_health_maximum_capacity"].as_str().and_then(number);
    let (design, full, unit) = match (design, full, shown) {
        (Some(d), Some(f), _) => (d, f, "mAh"),
        (_, _, Some(percent)) => (100, percent as u64, "%"),
        _ => (0, 0, "mAh"),
    };
    let battery = Battery {
        name: text(&model["sppower_battery_device_name"]),
        manufacturer: text(&model["sppower_battery_manufacturer"]),
        chemistry: None,
        design,
        full,
        unit: unit.into(),
        cycles: cycles.unwrap_or(0),
        condition: text(&health["sppower_battery_health"]),
    };
    let percent = pmset.split('%').next().and_then(|s| s.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
    Power {
        batteries: Reading::Ok { value: vec![battery] },
        charge: some(percent.map(|percent| Charge { percent, on_mains: pmset.contains("AC Power") })),
    }
}

fn parse_activation_lock(data: &Value) -> Reading<bool> {
    let hw = &data["SPHardwareDataType"][0];
    match hw["activation_lock_status"].as_str() {
        Some("activation_lock_enabled") => Reading::Ok { value: true },
        Some("activation_lock_disabled") => Reading::Ok { value: false },
        // Only Apple silicon and Intel Macs with a T2 chip support the lock.
        _ if hw["cpu_type"].is_string() && list(data, "SPiBridgeDataType").is_empty() => Reading::missing(NOT_APPLICABLE),
        _ => Reading::missing(NOT_REPORTED),
    }
}

fn parse_enrollment(output: &str) -> Result<Ownership, String> {
    let by_apple = field(output, "Enrolled via DEP").ok_or("macOS returned no enrollment status")?;
    let managed = field(output, "MDM enrollment").ok_or("macOS returned no enrollment status")?;
    let mut signs = Vec::new();
    if managed.starts_with("Yes") {
        signs.push("Managed by a company or school (MDM)".to_string());
    }
    if by_apple.starts_with("Yes") {
        signs.push("Registered to an organization with Apple".to_string());
    }
    Ok(Ownership { signs, work_account: false })
}

fn on_off(output: Result<String, String>, on: &str, off: &str) -> Result<bool, String> {
    let output = output?;
    if output.contains(on) {
        Ok(true)
    } else if output.contains(off) {
        Ok(false)
    } else {
        Err(NOT_REPORTED.into())
    }
}

fn parse_devices(data: &Value) -> Devices {
    let network = list(data, "SPNetworkDataType")
        .iter()
        .filter_map(|n| {
            let kind = match n["type"].as_str()? {
                "AirPort" => "Wi-Fi",
                "Ethernet" => "Ethernet",
                _ => return None,
            };
            let name = text(&n["_name"])?;
            (!name.contains("Bridge") && !name.contains("iPhone")).then(|| NetworkAdapter {
                name,
                kind: kind.into(),
                connected: !list(n, "ip_address").is_empty(),
                speed: None,
            })
        })
        .collect();
    let mut peripherals = Vec::new();
    let mut add = |kind: &str, name: Option<String>| {
        peripherals.extend(name.map(|name| Peripheral { kind: kind.into(), name }));
    };
    for camera in list(data, "SPCameraDataType") {
        add("Camera", text(&camera["_name"]));
    }
    // Only built-in audio. Headsets belong to the owner, not to the laptop.
    for audio in list(data, "SPAudioDataType").iter().flat_map(|a| list(a, "_items")) {
        if audio["coreaudio_device_transport"].as_str() == Some("coreaudio_device_type_builtin") {
            add("Audio", text(&audio["_name"]));
        }
    }
    for radio in list(data, "SPBluetoothDataType") {
        add("Bluetooth", text(&radio["controller_properties"]["controller_chipset"]));
    }
    Devices {
        faults: Reading::missing(NOT_APPLICABLE),
        network: Reading::Ok { value: network },
        peripherals: Reading::Ok { value: peripherals },
        temperature_c: Reading::missing(NOT_REPORTED),
    }
}

fn or_missing<T: Probe>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|reason| T::all_missing(&reason))
}

pub fn system() -> SystemInfo {
    or_missing(profile(&["SPHardwareDataType", "SPSoftwareDataType", "SPMemoryDataType"]).map(|data| {
        let keys = ["hw.physicalcpu", "hw.logicalcpu", "hw.cpufrequency_max", "hw.l3cachesize"];
        parse_system(&data, &run("/usr/sbin/sysctl", &keys).unwrap_or_default())
    }))
}

pub fn graphics() -> Graphics {
    or_missing(profile(&["SPDisplaysDataType"]).map(|data| parse_graphics(&data)))
}

pub fn storage() -> Storage {
    or_missing(
        profile(&["SPNVMeDataType", "SPSerialATADataType"])
            .map(|data| parse_storage(&data, &run("/usr/sbin/diskutil", &["info", "/"]).unwrap_or_default())),
    )
}

pub fn power() -> Power {
    or_missing(profile(&["SPPowerDataType"]).map(|data| {
        let ioreg = run("/usr/sbin/ioreg", &["-r", "-n", "AppleSmartBattery", "-w", "0"]).unwrap_or_default();
        parse_power(&data, &ioreg, &run("/usr/bin/pmset", &["-g", "batt"]).unwrap_or_default())
    }))
}

pub fn security() -> Security {
    let hardware = profile(&["SPHardwareDataType", "SPiBridgeDataType"]);
    let enrollment = run("/usr/bin/profiles", &["status", "-type", "enrollment"]);
    let file_vault = on_off(run("/usr/bin/fdesetup", &["status"]), "FileVault is On", "FileVault is Off");
    let integrity = on_off(run("/usr/bin/csrutil", &["status"]), "status: enabled", "status: disabled");
    Security {
        tpm: Reading::missing(NOT_APPLICABLE),
        secure_boot: Reading::missing(NOT_APPLICABLE),
        activated: Reading::missing(NOT_APPLICABLE),
        encryption: from_result(file_vault.map(|on| if on { "On" } else { "Off" }.to_string())),
        ownership: from_result(enrollment.and_then(|text| parse_enrollment(&text))),
        activation_lock: match hardware {
            Ok(data) => parse_activation_lock(&data),
            Err(reason) => Reading::Unavailable { reason },
        },
        system_integrity: from_result(integrity),
    }
}

pub fn devices() -> Devices {
    or_missing(
        profile(&["SPNetworkDataType", "SPCameraDataType", "SPAudioDataType", "SPBluetoothDataType"])
            .map(|data| parse_devices(&data)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apple_silicon() -> Value {
        json!({
            "SPHardwareDataType": [{ "machine_name": "MacBook Pro", "machine_model": "Mac14,9", "chip_type": "Apple M2 Pro",
                "number_processors": "proc 10:6:4", "physical_memory": "16 GB", "serial_number": "SAMPLE0001",
                "boot_rom_version": "10151.121.1", "activation_lock_status": "activation_lock_enabled" }],
            "SPSoftwareDataType": [{ "os_version": "macOS 14.5 (23F79)" }],
            "SPMemoryDataType": [{ "SPMemoryDataType": "16 GB", "dimm_manufacturer": "Micron", "dimm_type": "LPDDR5" }]
        })
    }

    #[test]
    fn reads_apple_silicon() {
        let s = parse_system(&apple_silicon(), "hw.physicalcpu: 10\nhw.logicalcpu: 10\n");
        assert_eq!(s.computer.get().unwrap().model.as_deref(), Some("MacBook Pro (Mac14,9)"));
        assert!(s.chassis.get().unwrap().portable);
        let os = s.os.get().unwrap();
        assert_eq!((os.name.as_str(), os.version.as_str(), os.build.as_str()), ("macOS", "14.5", "23F79"));
        let cpu = s.cpu.get().unwrap();
        assert_eq!((cpu.name.as_str(), cpu.cores, cpu.max_mhz), ("Apple M2 Pro", 10, 0));
        assert_eq!(s.memory.get().unwrap()[0].bytes, 16 << 30);
        assert!(s.memory_slots.get().is_err());
        assert_eq!(parse_activation_lock(&apple_silicon()).get(), Ok(&true));
    }

    #[test]
    fn reads_intel_memory_and_skips_empty_slots() {
        let data = json!({
            "SPHardwareDataType": [{ "machine_name": "MacBook Pro", "cpu_type": "Quad-Core Intel Core i5" }],
            "SPiBridgeDataType": [],
            "SPMemoryDataType": [{ "_items": [
                { "_name": "BANK 0/DIMM0", "dimm_size": "8 GB", "dimm_type": "LPDDR3", "dimm_speed": "2133 MHz" },
                { "_name": "BANK 1/DIMM0", "dimm_size": "empty", "dimm_type": "empty" }
            ] }]
        });
        let s = parse_system(&data, "hw.physicalcpu: 4\nhw.logicalcpu: 8\nhw.cpufrequency_max: 2400000000\n");
        let memory = s.memory.get().unwrap();
        assert_eq!((memory.len(), memory[0].running_mhz), (1, 2133));
        assert_eq!(s.memory_slots.get(), Ok(&2));
        assert_eq!(s.cpu.get().unwrap().max_mhz, 2400);
        assert_eq!(parse_activation_lock(&data).get(), Err(NOT_APPLICABLE));
    }

    #[test]
    fn reads_battery_like_system_settings() {
        let data = json!({ "SPPowerDataType": [{ "_name": "spbattery_information",
            "sppower_battery_health_info": { "sppower_battery_cycle_count": 312, "sppower_battery_health": "Good", "sppower_battery_health_maximum_capacity": "89%" },
            "sppower_battery_model_info": { "sppower_battery_device_name": "bq40z651" } }] });
        let ioreg = "+-o AppleSmartBattery\n    {\n      \"BatteryData\" = {\"DesignCapacity\"=1,\"CycleCount\"=2}\n      \"MaxCapacity\" = 100\n      \"AppleRawMaxCapacity\" = 5300\n      \"NominalChargeCapacity\" = 5400\n      \"DesignCapacity\" = 6068\n    }\n";
        let pmset = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1234)\t95%; charging; 0:40 remaining present: true\n";
        let p = parse_power(&data, ioreg, pmset);
        let b = &p.batteries.get().unwrap()[0];
        assert_eq!((b.design, b.full, b.cycles, b.unit.as_str()), (6068, 5400, 312, "mAh"));
        let c = p.charge.get().unwrap();
        assert_eq!((c.percent, c.on_mains), (95, true));
        let fallback = parse_power(&data, "", "");
        let b = &fallback.batteries.get().unwrap()[0];
        assert_eq!((b.design, b.full, b.unit.as_str()), (100, 89, "%"));
        assert!(parse_power(&json!({ "SPPowerDataType": [{ "_name": "sppower_information" }] }), "", "").batteries.get().unwrap().is_empty());
    }

    #[test]
    fn finds_the_system_drive() {
        let data = json!({ "SPNVMeDataType": [{ "_items": [
            { "_name": "APPLE SSD AP0512Q", "bsd_name": "disk0", "device_model": "APPLE SSD AP0512Q", "size_in_bytes": 500277792768u64, "smart_status": "Verified" }
        ] }], "SPSerialATADataType": [{ "_items": [
            { "_name": "HDD", "bsd_name": "disk1", "size_in_bytes": 1000u64, "smart_status": "Failing", "spsata_medium_type": "Rotational" },
            { "_name": "SuperDrive" }
        ] }] });
        let s = parse_storage(&data, "   Part of Whole:             disk3\n   APFS Physical Store:       disk0s2\n");
        let d = s.disks.get().unwrap();
        assert_eq!(d.len(), 2);
        assert!(d[0].system && !d[1].system);
        assert_eq!((d[0].health.as_str(), d[1].health.as_str(), d[1].kind.as_str()), ("Healthy", "Unhealthy", "HDD"));
    }

    #[test]
    fn reads_screens_and_devices() {
        let g = parse_graphics(&json!({ "SPDisplaysDataType": [{ "sppci_model": "Apple M2 Pro", "spdisplays_ndrvs": [
            { "_name": "Color LCD", "_spdisplays_pixels": "3024 x 1964", "spdisplays_connection_type": "spdisplays_internal" } ] }] }));
        let d = &g.displays.get().unwrap()[0];
        assert_eq!((d.built_in, d.width, d.height), (true, Some(3024), Some(1964)));
        let devices = parse_devices(&json!({
            "SPNetworkDataType": [{ "_name": "Wi-Fi", "type": "AirPort", "ip_address": ["10.0.0.2"] }, { "_name": "Thunderbolt Bridge", "type": "Ethernet" }],
            "SPAudioDataType": [{ "_items": [
                { "_name": "MacBook Pro Speakers", "coreaudio_device_transport": "coreaudio_device_type_builtin" },
                { "_name": "Someone's AirPods", "coreaudio_device_transport": "coreaudio_device_type_bluetooth" } ] }]
        }));
        assert_eq!(devices.network.get().unwrap().len(), 1);
        assert_eq!(devices.peripherals.get().unwrap().len(), 1);
    }

    #[test]
    fn reads_company_enrollment() {
        let clean = parse_enrollment("Enrolled via DEP: No\nMDM enrollment: No\n").unwrap();
        assert!(clean.signs.is_empty());
        let managed = parse_enrollment("Enrolled via DEP: Yes\nMDM enrollment: Yes (User Approved)\n").unwrap();
        assert_eq!(managed.signs.len(), 2);
        assert!(parse_enrollment("something else").is_err());
    }

    /// Runs on a real Mac only: every tool must exist and answer in the expected shape.
    #[cfg(target_os = "macos")]
    #[test]
    fn live_readings() {
        let (s, st, p, sec, d, g) = (system(), storage(), power(), security(), devices(), graphics());
        println!("{s:#?}\n{st:#?}\n{p:#?}\n{sec:#?}\n{d:#?}\n{g:#?}");
        assert!(s.computer.get().is_ok() && s.os.get().is_ok() && s.cpu.get().unwrap().cores > 0);
        assert!(st.disks.get().is_ok() && p.batteries.get().is_ok() && g.displays.get().is_ok());
        assert!(sec.ownership.get().is_ok() && sec.encryption.get().is_ok() && sec.system_integrity.get().is_ok());
        assert!(d.network.get().is_ok());
    }
}
