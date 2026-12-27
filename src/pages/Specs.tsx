import { Fragment, type ReactNode } from "react";
import { BatteryMedium, Cpu, HardDrive, Laptop, MemoryStick, Monitor, Plug, Shield } from "lucide-react";
import { driveSize, gib, join, modelName, NOT_APPLICABLE, type Reading, type Scan } from "../api";
import { Card } from "../ui/parts";

function Row({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[150px_1fr] gap-3 py-2 first:pt-0 last:pb-0">
      <dt className="text-[13px] break-words text-soft">{name}</dt>
      <dd className="min-w-0 font-mono text-[13px] break-words select-text">{children}</dd>
    </div>
  );
}

const Missing = ({ reason }: { reason: string }) => <span className="font-sans text-soft">Not available: {reason}</span>;

function Value<T>({ name, of, children }: { name: string; of: Reading<T>; children: (value: T) => ReactNode }) {
  if (of.status !== "ok" && of.reason === NOT_APPLICABLE) return null;
  return <Row name={name}>{of.status === "ok" ? children(of.value) : <Missing reason={of.reason} />}</Row>;
}

function Each<T>({ name, of, children }: { name: string; of: Reading<T[]>; children: (value: T, index: number) => ReactNode }) {
  if (of.status !== "ok" && of.reason === NOT_APPLICABLE) return null;
  if (of.status !== "ok") return <Row name={name}><Missing reason={of.reason} /></Row>;
  if (of.value.length === 0) return <Row name={name}><span className="font-sans text-soft">None found</span></Row>;
  return <>{of.value.map(children)}</>;
}

const List = ({ children }: { children: ReactNode }) => <dl className="divide-y divide-line">{children}</dl>;
const onOff = (value: boolean) => (value ? "On" : "Off");

export default function Specs({ scan }: { scan: Scan }) {
  const mac = scan.platform === "mac";
  const { system, graphics, storage, power, security, devices } = scan;
  return (
    <div className="mx-auto grid max-w-[1200px] grid-cols-2 items-start gap-4">
      <div className="flex flex-col gap-4">
        <Card title="System" icon={Laptop}>
          <List>
            <Row name="Model">{modelName(scan)}</Row>
            <Value name="Serial number" of={system.bios}>{(b) => b.serial ?? "Not set by the manufacturer"}</Value>
            <Value name={mac ? "Firmware" : "BIOS"} of={system.bios}>{(b) => join(b.vendor, b.version, b.released)}</Value>
            <Value name="Motherboard" of={system.board}>{(b) => join(b.manufacturer, b.product) || "Not reported"}</Value>
            <Value name={mac ? "macOS" : "Windows"} of={system.os}>{(o) => `${o.name} ${o.version}, build ${o.build}`}</Value>
            <Value name="Installed on" of={system.os}>{(o) => o.installed ?? "Not reported"}</Value>
          </List>
        </Card>
        <Card title="Processor" icon={Cpu}>
          <List>
            <Value name="Name" of={system.cpu}>{(c) => c.name}</Value>
            <Value name="Cores and threads" of={system.cpu}>{(c) => `${c.cores} cores, ${c.threads} threads`}</Value>
            <Value name="Base speed" of={system.cpu}>{(c) => (c.maxMhz ? `${c.maxMhz} MHz` : "Not reported")}</Value>
            <Value name="L3 cache" of={system.cpu}>{(c) => (c.l3Kb ? `${(c.l3Kb / 1024).toFixed(0)} MB` : "Not reported")}</Value>
            <Value name="Temperature" of={devices.temperatureC}>{(t) => `${t} °C`}</Value>
          </List>
        </Card>
        <Card title="Memory" icon={MemoryStick}>
          <List>
            <Row name="Usable">{gib(scan.totalMemoryBytes, 1)}</Row>
            <Each name="Modules" of={system.memory}>
              {(m, i) => (
                <Row key={i} name={m.slot ?? `Module ${i + 1}`}>{join(gib(m.bytes), m.kind, m.runningMhz > 0 && `${m.runningMhz} MHz`, m.manufacturer, m.part)}</Row>
              )}
            </Each>
            <Value name="Slots" of={system.memorySlots}>{(n) => n}</Value>
          </List>
        </Card>
        <Card title="Security and ownership" icon={Shield}>
          <List>
            <Value name="TPM" of={security.tpm}>{(t) => (t.present ? `Version ${t.version ?? "not reported"}` : "Not found")}</Value>
            <Value name="Secure Boot" of={security.secureBoot}>{onOff}</Value>
            <Value name="Windows activated" of={security.activated}>{(a) => (a ? "Yes" : "No")}</Value>
            <Value name={mac ? "FileVault" : "BitLocker"} of={security.encryption}>{(e) => e}</Value>
            <Value name="Activation Lock" of={security.activationLock}>{onOff}</Value>
            <Value name="System Integrity Protection" of={security.systemIntegrity}>{onOff}</Value>
            <Value name="Company control" of={security.ownership}>{(o) => (o.signs.length ? o.signs.join(". ") : "None found")}</Value>
          </List>
        </Card>
      </div>
      <div className="flex flex-col gap-4">
        <Card title="Battery" icon={BatteryMedium}>
          <List>
            <Each name="Battery" of={power.batteries}>
              {(b, i) => (
                <Fragment key={i}>
                  <Row name="Pack">{join(b.name, b.manufacturer, b.chemistry) || "Not reported"}</Row>
                  <Row name="Original capacity">{b.design.toLocaleString("en-US")} {b.unit}</Row>
                  <Row name="Capacity now">{b.full.toLocaleString("en-US")} {b.unit}</Row>
                  <Row name="Charge cycles">{b.cycles || "Not reported"}</Row>
                  {b.condition && <Row name="Condition">{b.condition}</Row>}
                </Fragment>
              )}
            </Each>
            {power.batteries.status === "ok" && power.batteries.value.length > 0 && (
              <Value name="Charge" of={power.charge}>{(c) => `${c.percent}%, ${c.onMains ? "plugged in" : "on battery"}`}</Value>
            )}
          </List>
        </Card>
        <Card title="Storage" icon={HardDrive}>
          <List>
            <Each name="Drives" of={storage.disks}>
              {(d, i) => (
                <Fragment key={i}>
                  <Row name={d.system ? "System drive" : "Drive"}>{d.name}</Row>
                  <Row name="Type and size">{join(`${d.bus} ${d.kind}`, driveSize(d.bytes))}</Row>
                  <Row name="Health">{d.health}</Row>
                  <Value name="Wear and hours" of={d.reliability}>
                    {(r) =>
                      join(
                        r.wearPercent !== null && `${r.wearPercent}% worn`,
                        r.hours !== null && `${r.hours.toLocaleString("en-US")} hours`,
                        r.temperatureC !== null && `${r.temperatureC} °C`,
                        r.uncorrectedErrors !== null && `${r.uncorrectedErrors} uncorrected errors`,
                      ) || "Not reported by the drive"
                    }
                  </Value>
                </Fragment>
              )}
            </Each>
          </List>
        </Card>
        <Card title="Graphics and screens" icon={Monitor}>
          <List>
            <Each name="Graphics" of={graphics.adapters}>
              {(a, i) => (
                <Row key={i} name="Graphics">{join(a.name, a.vramBytes ? gib(a.vramBytes, 1) : null, a.driver && `driver ${a.driver}`, a.driverDate)}</Row>
              )}
            </Each>
            <Each name="Screens" of={graphics.displays}>
              {(d, i) => (
                <Row key={i} name={d.builtIn ? "Built-in screen" : "External screen"}>
                  {join(d.name, d.inches !== null && `${d.inches} inch`, d.width !== null && d.height !== null && `${d.width} x ${d.height}`) || "Not reported"}
                </Row>
              )}
            </Each>
          </List>
        </Card>
        <Card title="Devices" icon={Plug}>
          <List>
            <Each name="Faults" of={devices.faults}>
              {(f, i) => <Row key={i} name={`Fault code ${f.code}`}><span className="text-warning">{f.name}</span></Row>}
            </Each>
            <Each name="Network" of={devices.network}>
              {(n, i) => <Row key={i} name={n.kind}>{join(n.name, n.connected ? n.speed : "not connected")}</Row>}
            </Each>
            <Each name="Peripherals" of={devices.peripherals}>
              {(p, i) => <Row key={i} name={p.kind}>{p.name}</Row>}
            </Each>
          </List>
        </Card>
      </div>
    </div>
  );
}
