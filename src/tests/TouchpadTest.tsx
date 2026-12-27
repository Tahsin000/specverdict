import { useState } from "react";
import { Button } from "../ui/parts";

const COLUMNS = 16;
const ROWS = 8;
const START = { left: false, right: false, scroll: false };

export default function TouchpadTest() {
  const [cells, setCells] = useState<ReadonlySet<number>>(new Set());
  const [actions, setActions] = useState(START);

  const move = (e: React.PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    const column = Math.floor(((e.clientX - box.left) / box.width) * COLUMNS);
    const row = Math.floor(((e.clientY - box.top) / box.height) * ROWS);
    if (column < 0 || row < 0 || column >= COLUMNS || row >= ROWS) return;
    const cell = row * COLUMNS + column;
    setCells((s) => (s.has(cell) ? s : new Set(s).add(cell)));
  };

  const labels = { left: "Left click", right: "Right click", scroll: "Two-finger scroll" };
  return (
    <>
      <div
        onPointerMove={move}
        onPointerDown={(e) => e.button === 0 && setActions((a) => ({ ...a, left: true }))}
        onContextMenu={(e) => {
          e.preventDefault();
          setActions((a) => ({ ...a, right: true }));
        }}
        onWheel={() => setActions((a) => ({ ...a, scroll: true }))}
        className="grid h-72 cursor-crosshair gap-px overflow-hidden rounded-lg border border-line-strong bg-line"
        style={{ gridTemplateColumns: `repeat(${COLUMNS}, 1fr)` }}
      >
        {Array.from({ length: COLUMNS * ROWS }, (_, i) => (
          <div key={i} className={cells.has(i) ? "bg-brand/40" : "bg-raised"} />
        ))}
      </div>
      <div className="mt-3 flex items-center gap-5 text-[13px]">
        <span className="font-mono text-soft">{Math.round((cells.size * 100) / (COLUMNS * ROWS))}% covered</span>
        {(Object.keys(labels) as (keyof typeof labels)[]).map((k) => (
          <span key={k} className={actions[k] ? "text-pass" : "text-soft"}>
            {labels[k]}: {actions[k] ? "works" : "not seen"}
          </span>
        ))}
        <Button
          className="ml-auto"
          onClick={() => {
            setCells(new Set());
            setActions(START);
          }}
        >
          Reset
        </Button>
      </div>
    </>
  );
}
