import { invoke } from "@tauri-apps/api/core";

export type Reading<T> = { status: "ok"; value: T } | { status: "unavailable"; reason: string };
type Text = string | null;

export interface Disk {
  name: string;
  kind: string;
  bus: string;
  bytes: number;
  health: string;
  firmware: Text;
  system: boolean;
  reliability: Reading<{
    wearPercent: number | null;
    hours: number | null;
    temperatureC: number | null;
    uncorrectedErrors: number | null;
  }>;
}

export interface Battery {
  name: Text;
  manufacturer: Text;
  chemistry: Text;
  design: number;
  full: number;
  unit: string;
  cycles: number;
  condition: Text;
}

export interface Scan {
  platform: "windows" | "mac";
  scannedAt: string;
  elevated: boolean;
  totalMemoryBytes: number;
  uptimeSeconds: number;
  system: {
    computer: Reading<{ manufacturer: Text; model: Text; sku: Text }>;
    bios: Reading<{ serial: Text; vendor: Text; version: Text; released: Text }>;
    board: Reading<{ manufacturer: Text; product: Text; serial: Text }>;
    chassis: Reading<{ portable: boolean; types: number[] }>;
    os: Reading<{ name: string; version: string; build: string; architecture: string; installed: Text }>;
    cpu: Reading<{ name: string; cores: number; threads: number; maxMhz: number; l3Kb: number; virtualization: boolean }>;
    memory: Reading<
      { slot: Text; bytes: number; kind: Text; ratedMhz: number; runningMhz: number; manufacturer: Text; part: Text }[]
    >;
    memorySlots: Reading<number>;
  };
  graphics: {
    adapters: Reading<
      { name: string; vramBytes: number | null; driver: Text; driverDate: Text; refreshHz: number | null }[]
    >;
    displays: Reading<
      { name: Text; builtIn: boolean; inches: number | null; width: number | null; height: number | null }[]
    >;
  };
  storage: { disks: Reading<Disk[]>; smartPrediction: Reading<{ checked: number; failing: number }> };
  power: { batteries: Reading<Battery[]>; charge: Reading<{ percent: number; onMains: boolean }> };
  security: {
    tpm: Reading<{ present: boolean; version: Text }>;
    secureBoot: Reading<boolean>;
    activated: Reading<boolean>;
    encryption: Reading<string>;
    activationLock: Reading<boolean>;
    systemIntegrity: Reading<boolean>;
    ownership: Reading<{ signs: string[]; workAccount: boolean }>;
  };
  devices: {
    faults: Reading<{ name: string; code: number }[]>;
    network: Reading<{ name: string; kind: string; connected: boolean; speed: Text }[]>;
    peripherals: Reading<{ kind: string; name: string }[]>;
    temperatureC: Reading<number>;
  };
}

export type Status = "pass" | "note" | "warning" | "critical" | "unknown";
export interface Check {
  id: string;
  title: string;
  status: Status;
  detail: string;
  advice: string | null;
}
export interface Verdict {
  level: "recommended" | "negotiate" | "avoid";
  label: string;
  score: number | null;
  coverage: number;
  provisional: boolean;
  checks: Check[];
}

export type Outcome = "pass" | "issue";
export interface TestResult {
  id: string;
  outcome: Outcome | null;
  note: string;
}

export interface Host {
  platform: "windows" | "mac";
  elevated: boolean;
}

/** Same text as NOT_APPLICABLE in src-tauri/src/model.rs. */
export const NOT_APPLICABLE = "Does not apply to this computer";

export const api = {
  scan: () => invoke<Scan>("run_scan"),
  evaluate: (tests: TestResult[]) => invoke<Verdict>("evaluate", { tests }),
  reportHtml: (tests: TestResult[]) => invoke<string>("report_html", { tests }),
  saveReport: (format: "html" | "json", folder: string | null, tests: TestResult[]) =>
    invoke<string>("save_report", { format, folder, tests }),
  defaultFolder: () => invoke<string>("default_folder"),
  host: () => invoke<Host>("host"),
  restartElevated: () => invoke<void>("restart_elevated"),
};

export function modelName(scan: Scan): string {
  const { computer, board } = scan.system;
  if (computer.status === "ok" && computer.value.model) {
    const { manufacturer, model } = computer.value;
    return manufacturer && !model.toLowerCase().includes(manufacturer.toLowerCase()) ? `${manufacturer} ${model}` : model;
  }
  if (board.status === "ok" && board.value.product) return `Motherboard ${board.value.product}`;
  return "Unknown model";
}

export const gib = (bytes: number, digits = 0) => `${(bytes / 1024 ** 3).toFixed(digits)} GB`;
export const driveSize = (bytes: number) => (bytes >= 1e12 ? `${(bytes / 1e12).toFixed(1)} TB` : `${(bytes / 1e9).toFixed(0)} GB`);
export const join = (...parts: (string | null | undefined | false)[]) => parts.filter(Boolean).join(", ");
