import { useEffect, useRef, useState } from "react";
import { Button } from "../ui/parts";

type Sound = "left" | "right" | "both" | "sweep";
const SOUNDS: [Sound, string][] = [
  ["left", "Left"],
  ["right", "Right"],
  ["both", "Both"],
  ["sweep", "Low to high sweep"],
];

export default function SpeakerTest() {
  const context = useRef<AudioContext | null>(null);
  const [playing, setPlaying] = useState<Sound | null>(null);

  const stop = () => {
    void context.current?.close();
    context.current = null;
    setPlaying(null);
  };
  useEffect(() => () => void context.current?.close(), []);

  const play = (sound: Sound) => {
    stop();
    const audio = new AudioContext();
    context.current = audio;
    const seconds = sound === "sweep" ? 5 : 1.5;
    const end = audio.currentTime + seconds;
    const tone = audio.createOscillator();
    const volume = audio.createGain();
    const side = audio.createStereoPanner();
    tone.frequency.value = sound === "sweep" ? 100 : 440;
    if (sound === "sweep") tone.frequency.exponentialRampToValueAtTime(10000, end);
    // Short fades avoid clicks that could be mistaken for a speaker fault.
    volume.gain.setValueAtTime(0, audio.currentTime);
    volume.gain.linearRampToValueAtTime(0.3, audio.currentTime + 0.05);
    volume.gain.setValueAtTime(0.3, end - 0.05);
    volume.gain.linearRampToValueAtTime(0, end);
    side.pan.value = sound === "left" ? -1 : sound === "right" ? 1 : 0;
    tone.connect(volume).connect(side).connect(audio.destination);
    tone.onended = () => context.current === audio && stop();
    tone.start();
    tone.stop(end);
    setPlaying(sound);
  };

  return (
    <div className="flex gap-2.5">
      {SOUNDS.map(([sound, label]) => (
        <Button key={sound} kind={playing === sound ? "on" : "plain"} onClick={() => (playing === sound ? stop() : play(sound))}>
          {label}
        </Button>
      ))}
    </div>
  );
}
