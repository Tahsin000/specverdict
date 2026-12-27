import { useEffect, useRef, useState } from "react";
import { Button, ErrorText } from "../ui/parts";
import { mediaError, stopStream } from "./media";

export default function WebcamTest() {
  const video = useRef<HTMLVideoElement>(null);
  const mounted = useRef(true);
  const current = useRef<MediaStream | null>(null);
  const [stream, setStream] = useState<MediaStream | null>(null);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      stopStream(current.current);
    };
  }, []);
  useEffect(() => {
    current.current = stream;
    if (video.current) video.current.srcObject = stream;
  }, [stream]);

  const start = async () => {
    setError(null);
    setStarting(true);
    try {
      const opened = await navigator.mediaDevices.getUserMedia({ video: { width: { ideal: 1920 }, height: { ideal: 1080 } } });
      if (!mounted.current) return stopStream(opened);
      setStream(opened);
    } catch (e) {
      if (mounted.current) setError(mediaError(e, "webcam"));
    } finally {
      if (mounted.current) setStarting(false);
    }
  };
  const stop = () => {
    stopStream(stream);
    setStream(null);
  };

  const track = stream?.getVideoTracks()[0];
  const { width, height } = track?.getSettings() ?? {};
  return (
    <div className="flex flex-col gap-3.5">
      <div className="flex items-center gap-3">
        <Button kind={stream ? "plain" : "primary"} disabled={starting} onClick={stream ? stop : start}>
          {stream ? "Stop webcam" : starting ? "Starting" : "Start webcam"}
        </Button>
        {track && (
          <span className="text-[13px] text-soft">
            {track.label}, <span className="font-mono">{width} x {height}</span>
          </span>
        )}
      </div>
      {stream && <video ref={video} autoPlay muted playsInline className="max-h-[380px] w-full rounded-lg bg-black object-contain" />}
      {error && <ErrorText>{error}</ErrorText>}
    </div>
  );
}
