/** Plain-language reason for a camera or microphone failure. */
export function mediaError(e: unknown, device: string): string {
  const name = e instanceof DOMException ? e.name : "";
  if (name === "NotFoundError") return `Windows found no ${device}.`;
  if (name === "NotAllowedError") return `Access to the ${device} was blocked. Allow it in the prompt, or in Windows Settings, Privacy & security.`;
  if (name === "NotReadableError") return `The ${device} did not start. Another program may be using it.`;
  return `The ${device} did not start: ${e instanceof Error ? e.message : String(e)}`;
}

export const stopStream = (stream: MediaStream | null) => stream?.getTracks().forEach((t) => t.stop());
