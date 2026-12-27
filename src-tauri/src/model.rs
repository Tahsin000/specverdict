//! Shapes of the hardware readings. Every reading is either a real value or a
//! stated reason why it is missing, so nothing downstream can mistake a gap for a pass.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Reading<T> {
    Ok { value: T },
    Unavailable { reason: String },
}

impl<T> Reading<T> {
    pub fn missing(reason: &str) -> Self {
        Self::Unavailable {
            reason: reason.to_string(),
        }
    }

    pub fn get(&self) -> Result<&T, &str> {
        match self {
            Self::Ok { value } => Ok(value),
            Self::Unavailable { reason } => Err(reason),
        }
    }
}

/// Reason for readings that make no sense on the current system. The verdict skips them.
pub const NOT_APPLICABLE: &str = "Does not apply to this computer";

impl<T> Default for Reading<T> {
    fn default() -> Self {
        Self::missing(NOT_APPLICABLE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Mac,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") { Self::Mac } else { Self::Windows }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Mac => "macOS",
        }
    }
}

/// A group of readings produced by one probe script.
pub trait Probe: Sized {
    fn all_missing(reason: &str) -> Self;
}

macro_rules! probe {
    ($name:ident { $($field:ident : $kind:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $(#[serde(default)] pub $field: Reading<$kind>),* }

        impl Probe for $name {
            fn all_missing(reason: &str) -> Self {
                Self { $($field: Reading::missing(reason)),* }
            }
        }
    };
}

macro_rules! record {
    ($name:ident { $($field:ident : $kind:ty),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $(pub $field: $kind),* }
    };
}

record!(Computer { manufacturer: Option<String>, model: Option<String>, sku: Option<String> });
record!(Bios { serial: Option<String>, vendor: Option<String>, version: Option<String>, released: Option<String> });
record!(Board { manufacturer: Option<String>, product: Option<String>, serial: Option<String> });
record!(Chassis { portable: bool, types: Vec<u32> });
record!(Os { name: String, version: String, build: String, architecture: String, installed: Option<String> });
record!(Cpu { name: String, cores: u32, threads: u32, max_mhz: u32, l3_kb: u64, virtualization: bool });
record!(MemoryModule {
    slot: Option<String>, bytes: u64, kind: Option<String>, rated_mhz: u32, running_mhz: u32,
    manufacturer: Option<String>, part: Option<String>,
});
record!(Adapter {
    name: String, vram_bytes: Option<u64>, driver: Option<String>, driver_date: Option<String>,
    width: Option<u32>, height: Option<u32>, refresh_hz: Option<u32>,
});
record!(Display { name: Option<String>, built_in: bool, inches: Option<f64>, width: Option<u32>, height: Option<u32> });
record!(Prediction { checked: u32, failing: u32 });
record!(Reliability {
    wear_percent: Option<u32>, hours: Option<u64>, temperature_c: Option<f64>, uncorrected_errors: Option<u64>,
});
record!(Disk {
    name: String, kind: String, bus: String, bytes: u64, health: String, firmware: Option<String>,
    system: bool, reliability: Reading<Reliability>,
});
record!(Battery {
    name: Option<String>, manufacturer: Option<String>, chemistry: Option<String>,
    design: u64, full: u64, unit: String, cycles: u64, condition: Option<String>,
});
record!(Charge { percent: u32, on_mains: bool });
record!(Tpm { present: bool, version: Option<String> });
record!(Ownership { signs: Vec<String>, work_account: bool });
record!(Fault { name: String, code: u32 });
record!(NetworkAdapter { name: String, kind: String, connected: bool, speed: Option<String> });
record!(Peripheral { kind: String, name: String });

probe!(SystemInfo {
    computer: Computer, bios: Bios, board: Board, chassis: Chassis, os: Os, cpu: Cpu,
    memory: Vec<MemoryModule>, memory_slots: u32,
});
probe!(Graphics { adapters: Vec<Adapter>, displays: Vec<Display> });
probe!(Storage { disks: Vec<Disk>, smart_prediction: Prediction });
probe!(Power { batteries: Vec<Battery>, charge: Charge });
probe!(Security {
    tpm: Tpm, secure_boot: bool, activated: bool, encryption: String, ownership: Ownership,
    activation_lock: bool, system_integrity: bool,
});
probe!(Devices { faults: Vec<Fault>, network: Vec<NetworkAdapter>, peripherals: Vec<Peripheral>, temperature_c: f64 });

record!(Scan {
    platform: Platform,
    scanned_at: String, elevated: bool, total_memory_bytes: u64, uptime_seconds: u64,
    system: SystemInfo, graphics: Graphics, storage: Storage, power: Power,
    security: Security, devices: Devices,
});

impl Scan {
    /// Best available product name, falling back to the motherboard on custom PCs.
    pub fn model_name(&self) -> String {
        let named = self.system.computer.get().ok().and_then(|c| {
            let model = c.model.clone()?;
            Some(match &c.manufacturer {
                Some(m) if !model.to_lowercase().contains(&m.to_lowercase()) => format!("{m} {model}"),
                _ => model,
            })
        });
        named
            .or_else(|| {
                let b = self.system.board.get().ok()?;
                b.product.as_ref().map(|p| format!("Motherboard {p}"))
            })
            .unwrap_or_else(|| "Unknown model".into())
    }

    pub fn serial(&self) -> Option<&str> {
        self.system.bios.get().ok()?.serial.as_deref()
    }
}

/// Result of one hands-on test, set by the person inspecting the laptop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Pass,
    Issue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub id: String,
    pub outcome: Option<Outcome>,
    #[serde(default)]
    pub note: String,
}
