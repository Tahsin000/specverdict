import { useCallback, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button, ErrorText, message } from "../ui/parts";

const COLORS = ["#ffffff", "#000000", "#ff0000", "#00ff00", "#0000ff", "#808080"];

export default function DisplayTest() {
  const [step, setStep] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const active = step !== null;

  const fullscreen = useCallback((on: boolean) => {
    getCurrentWindow().setFullscreen(on).catch((e) => setError(message(e)));
  }, []);
  const next = useCallback(() => setStep((s) => (s === null || s + 1 >= COLORS.length ? null : s + 1)), []);

  useEffect(() => {
    if (!active) return;
    fullscreen(true);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") setStep(null);
      else if (!e.repeat) next();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      fullscreen(false);
    };
  }, [active, fullscreen, next]);

  return (
    <>
      <Button kind="primary" onClick={() => setStep(0)}>
        Start full screen colors
      </Button>
      <p className="mt-2.5 text-[13px] text-soft">Click or press any key for the next color. Press Escape to stop.</p>
      {error && <ErrorText>{error}</ErrorText>}
      {active && <div onClick={next} className="fixed inset-0 z-50 cursor-none" style={{ background: COLORS[step] }} />}
    </>
  );
}
