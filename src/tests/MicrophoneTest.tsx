import { useEffect, useRef, useState } from "react";
import { Button, ErrorText } from "../ui/parts";
import { mediaError, stopStream } from "./media";

const SECONDS = 5;

export default function MicrophoneTest() {
  const [state, setState] = useState<"idle" | "starting" | "recording">("idle");
  const [level, setLevel] = useState(0);
  const [peak, setPeak] = useState(0);
  const [clip, setClip] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const cleanup = useRef<() => void>(() => {});
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      cleanup.current();
    };
  }, []);
  useEffect(() => () => void (clip && URL.revokeObjectURL(clip)), [clip]);

  const record = async () => {
    setError(null);
    setClip(null);
    setPeak(0);
    setState("starting");
    let stream: MediaStream | null = null;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } });
      if (!mounted.current) return stopStream(stream);
      const live = stream;
      setName(live.getAudioTracks()[0].label);

      const audio = new AudioContext();
      const meter = audio.createAnalyser();
      audio.createMediaStreamSource(live).connect(meter);
      const samples = new Float32Array(meter.fftSize);
      let frame = 0;
      const measure = () => {
        meter.getFloatTimeDomainData(samples);
        const loudest = samples.reduce((max, s) => Math.max(max, Math.abs(s)), 0);
        setLevel(loudest);
        setPeak((p) => Math.max(p, loudest));
        frame = requestAnimationFrame(measure);
      };

      const recorder = new MediaRecorder(live);
      const parts: Blob[] = [];
      recorder.ondataavailable = (e) => parts.push(e.data);
      const timer = setTimeout(() => recorder.stop(), SECONDS * 1000);
      cleanup.current = () => {
        clearTimeout(timer);
        cancelAnimationFrame(frame);
        stopStream(live);
        void audio.close();
        cleanup.current = () => {};
      };
      recorder.onstop = () => {
        cleanup.current();
        if (!mounted.current) return;
        setClip(URL.createObjectURL(new Blob(parts, { type: recorder.mimeType })));
        setLevel(0);
        setState("idle");
      };
      recorder.start();
      measure();
      setState("recording");
    } catch (e) {
      stopStream(stream);
      if (!mounted.current) return;
      setError(mediaError(e, "microphone"));
      setState("idle");
    }
  };

  return (
    <div className="flex flex-col gap-3.5">
      <div>
        <Button kind="primary" disabled={state !== "idle"} onClick={record}>
          {state === "recording" ? "Recording" : state === "starting" ? "Starting" : `Record ${SECONDS} seconds`}
        </Button>
      </div>
      <div className="h-2.5 overflow-hidden rounded-full bg-line">
        <div className="h-full bg-brand" style={{ width: `${Math.min(level * 100, 100)}%` }} />
      </div>
      {name && <p className="text-[13px] text-soft">Using: {name}</p>}
      {clip && (
        <>
          {peak < 0.01 && <ErrorText>Almost no sound was recorded. Check that the microphone is not muted.</ErrorText>}
          <audio controls src={clip} className="h-10 w-full" />
        </>
      )}
      {error && <ErrorText>{error}</ErrorText>}
    </div>
  );
}
