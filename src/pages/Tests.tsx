import { useState, type ComponentType } from "react";
import { Bluetooth, Camera, Keyboard, Laptop, Mic, Monitor, MousePointer2, Plug, Volume2, Wifi, Wrench, Zap, type LucideIcon } from "lucide-react";
import type { Outcome, TestResult } from "../api";
import { Button, Card, StatusTag } from "../ui/parts";
import DisplayTest from "../tests/DisplayTest";
import KeyboardTest from "../tests/KeyboardTest";
import TouchpadTest from "../tests/TouchpadTest";
import SpeakerTest from "../tests/SpeakerTest";
import MicrophoneTest from "../tests/MicrophoneTest";
import WebcamTest from "../tests/WebcamTest";

interface TestInfo {
  id: string;
  title: string;
  icon: LucideIcon;
  tool?: ComponentType<{ mac: boolean }>;
  steps: string[];
}

// The ids match the checks in src-tauri/src/verdict.rs.
const TESTS: TestInfo[] = [
  { id: "display", title: "Screen", icon: Monitor, tool: DisplayTest, steps: ["Look for dots that stay one color, dark patches, lines and uneven brightness."] },
  { id: "keyboard", title: "Keyboard", icon: Keyboard, tool: KeyboardTest, steps: ["Press every key once. Keys light up when they work."] },
  { id: "touchpad", title: "Touchpad", icon: MousePointer2, tool: TouchpadTest, steps: ["Use the built-in touchpad, not a mouse.", "Cover the whole area, then click both buttons and scroll with two fingers."] },
  { id: "speakers", title: "Speakers", icon: Volume2, tool: SpeakerTest, steps: ["Turn the volume up. Each side should be clear, without buzzing."] },
  { id: "microphone", title: "Microphone", icon: Mic, tool: MicrophoneTest, steps: ["Speak normally. The bar should move, and the playback should be clear."] },
  { id: "webcam", title: "Webcam", icon: Camera, tool: WebcamTest, steps: ["Check that the picture is sharp. Open the privacy shutter first, if there is one."] },
  { id: "ports", title: "Ports", icon: Plug, steps: ["Plug a USB drive into every USB port, including USB-C.", "Test HDMI and the headphone jack.", "Move each plug gently. The connection should hold."] },
  { id: "charging", title: "Charging", icon: Zap, steps: ["Connect the charger. The battery icon should show that it is charging.", "Move the plug gently. Charging should not stop.", "Unplug it. The laptop should stay on."] },
  { id: "hinges", title: "Hinges and lid", icon: Laptop, steps: ["Open and close the lid slowly. It should not creak, wobble or drop.", "The picture should not flicker while the lid moves."] },
  { id: "body", title: "Body and screws", icon: Wrench, steps: ["Look for cracks, dents, missing screws and marks from opening the case.", "Set it on a flat table. If it rocks or the touchpad bulges, the battery may be swollen."] },
  { id: "wireless", title: "Wi-Fi and Bluetooth", icon: Wifi, steps: ["Connect to Wi-Fi, for example a phone hotspot, and open a website.", "Turn on Bluetooth and check that it finds a nearby device."] },
];

export const emptyResults = (): TestResult[] => TESTS.map(({ id }) => ({ id, outcome: null, note: "" }));

export default function Tests({ results, onChange, mac }: { results: TestResult[]; onChange: (results: TestResult[]) => void; mac: boolean }) {
  const [selected, setSelected] = useState(0);
  const test = TESTS[selected];
  const result = results[selected];
  const Tool = test.tool;
  const update = (change: Partial<TestResult>) => onChange(results.map((r, i) => (i === selected ? { ...r, ...change } : r)));
  const mark = (outcome: Outcome) => update({ outcome: result.outcome === outcome ? null : outcome });

  return (
    <div className="mx-auto grid max-w-[1200px] grid-cols-[250px_1fr] items-start gap-4">
      <Card>
        <p className="mb-3 text-[13px] text-soft">
          <span className="font-mono">{results.filter((r) => r.outcome).length} of {TESTS.length}</span> done
        </p>
        <ul className="-mx-2 flex flex-col gap-0.5">
          {TESTS.map(({ id, title, icon: Icon }, i) => (
            <li key={id}>
              <button
                type="button"
                aria-current={i === selected ? "true" : undefined}
                onClick={() => setSelected(i)}
                className={`flex h-9 w-full items-center gap-2.5 rounded-lg px-2 text-left text-[13px] transition-colors ${i === selected ? "bg-tint text-text" : "text-soft hover:bg-raised hover:text-text"}`}
              >
                <Icon size={18} strokeWidth={1.6} />
                <span className="flex-1 truncate">{title}</span>
                {results[i].outcome && <span className={`text-[12px] ${results[i].outcome === "pass" ? "text-pass" : "text-critical"}`}>{results[i].outcome === "pass" ? "Pass" : "Issue"}</span>}
              </button>
            </li>
          ))}
        </ul>
      </Card>

      <Card title={test.title} icon={test.id === "wireless" ? Bluetooth : test.icon} action={!result.outcome && <StatusTag status="unknown" />}>
        <ul className="mb-4 list-disc space-y-1 pl-5 text-soft">
          {test.steps.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ul>
        {Tool && <Tool key={test.id} mac={mac} />}
        <div className="mt-5 flex items-center gap-2.5 border-t border-line pt-4">
          <Button kind={result.outcome === "pass" ? "on" : "plain"} aria-pressed={result.outcome === "pass"} onClick={() => mark("pass")}>
            Pass
          </Button>
          <Button kind={result.outcome === "issue" ? "issue" : "plain"} aria-pressed={result.outcome === "issue"} onClick={() => mark("issue")}>
            Issue found
          </Button>
          <input
            value={result.note}
            maxLength={200}
            onChange={(e) => update({ note: e.target.value })}
            placeholder="Note for the report"
            aria-label={`Note about ${test.title}`}
            className="h-9 min-w-0 flex-1 rounded-lg border border-line bg-raised px-3 text-[13px] placeholder:text-muted"
          />
          <Button disabled={selected === TESTS.length - 1} onClick={() => setSelected(selected + 1)}>
            Next test
          </Button>
        </div>
      </Card>
    </div>
  );
}
