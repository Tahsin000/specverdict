import { useEffect, useState } from "react";
import { Button } from "../ui/parts";

type Key = [code: string, label: string, width?: number];
const letters = (text: string): Key[] => [...text].map((c) => [`Key${c}`, c]);

const ROWS: Key[][] = [
  [["Escape", "Esc"], ...Array.from({ length: 12 }, (_, i): Key => [`F${i + 1}`, `F${i + 1}`]), ["Delete", "Del", 2]],
  [["Backquote", "`"], ...[..."1234567890"].map((d): Key => [`Digit${d}`, d]), ["Minus", "-"], ["Equal", "="], ["Backspace", "Back", 2]],
  [["Tab", "Tab", 1.5], ...letters("QWERTYUIOP"), ["BracketLeft", "["], ["BracketRight", "]"], ["Backslash", "\\", 1.5]],
  [["CapsLock", "Caps", 1.75], ...letters("ASDFGHJKL"), ["Semicolon", ";"], ["Quote", "'"], ["Enter", "Enter", 2.25]],
  [["ShiftLeft", "Shift", 2.25], ...letters("ZXCVBNM"), ["Comma", ","], ["Period", "."], ["Slash", "/"], ["ShiftRight", "Shift", 2.75]],
  [["ControlLeft", "Ctrl", 1.25], ["AltLeft", "Alt", 1.25], ["Space", "Space", 6], ["AltRight", "Alt", 1.25], ["ControlRight", "Ctrl", 1.25], ["ArrowLeft", "Left"], ["ArrowUp", "Up"], ["ArrowDown", "Down"], ["ArrowRight", "Right"]],
];
const MAC_LABELS: Record<string, string> = { Backspace: "Delete", Enter: "Return", AltLeft: "Option", AltRight: "Option", ControlLeft: "Control" };
// Mac laptops have no separate Delete key and no right Control key.
const MAC_ROWS = ROWS.map((row) =>
  row.filter(([code]) => code !== "Delete" && code !== "ControlRight").map(([code, label, width]): Key => [code, MAC_LABELS[code] ?? label, width]),
);

export default function KeyboardTest({ mac }: { mac: boolean }) {
  const rows = mac ? MAC_ROWS : ROWS;
  const expected = rows.flat().map(([code]) => code);
  const [active, setActive] = useState(false);
  const [down, setDown] = useState<ReadonlySet<string>>(new Set());
  const [seen, setSeen] = useState<ReadonlySet<string>>(new Set());

  useEffect(() => {
    if (!active) return;
    const press = (e: KeyboardEvent) => {
      e.preventDefault();
      setDown((s) => new Set(s).add(e.code));
      setSeen((s) => new Set(s).add(e.code));
    };
    const release = (e: KeyboardEvent) => {
      e.preventDefault();
      setDown((s) => new Set([...s].filter((c) => c !== e.code)));
    };
    const clear = () => setDown(new Set());
    window.addEventListener("keydown", press);
    window.addEventListener("keyup", release);
    window.addEventListener("blur", clear);
    return () => {
      window.removeEventListener("keydown", press);
      window.removeEventListener("keyup", release);
      window.removeEventListener("blur", clear);
    };
  }, [active]);

  const extra = [...seen].filter((c) => c && !expected.includes(c));
  return (
    <>
      <div className="mb-4 flex items-center gap-2.5">
        <Button
          kind={active ? "on" : "primary"}
          onClick={(e) => {
            e.currentTarget.blur();
            setDown(new Set());
            setActive(!active);
          }}
        >
          {active ? "Stop" : "Start"}
        </Button>
        <Button disabled={seen.size === 0} onClick={() => setSeen(new Set())}>Reset</Button>
        <span className="font-mono text-[13px] text-soft">
          {expected.filter((c) => seen.has(c)).length} of {expected.length} keys
        </span>
      </div>
      <div className="flex flex-col gap-1.5" aria-hidden>
        {rows.map((row, i) => (
          <div key={i} className="flex gap-1.5">
            {row.map(([code, label, width = 1]) => (
              <div
                key={code}
                style={{ flex: `${width} 1 0` }}
                className={`flex h-10 min-w-0 items-center justify-center rounded-md border text-[12px] ${
                  down.has(code) ? "border-transparent bg-brand text-on-brand" : seen.has(code) ? "border-tint-line bg-tint text-brand" : "border-line bg-raised text-soft"
                }`}
              >
                {label}
              </div>
            ))}
          </div>
        ))}
      </div>
      {extra.length > 0 && <p className="mt-3 font-mono text-[12px] text-soft">Also working: {extra.join(", ")}</p>}
      <p className="mt-3 text-[13px] text-soft">The layout shown is US. Labels can differ, positions match. {mac ? "The Command, Fn and Touch ID keys" : "The Windows and Fn keys"} cannot be shown reliably: test them by hand.</p>
    </>
  );
}
