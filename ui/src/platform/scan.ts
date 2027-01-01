// Reading a QR code with the camera, in the web view. Ported from the old UI,
// where it was tried on a phone. The camera is only open while scanning.

import jsQR from "jsqr";

/** Decoding cost grows with pixels; this is plenty for a code on a screen. */
const MAX_SIDE = 1024;
const EVERY_MS = 150;
/** How long the app may take to show again after a permission prompt. */
const SETTLE_MS = 1000;

export type ScanProblem = "denied" | "failed" | "foreign";

export interface ScanEvents {
  /** The camera is showing. */
  ready: () => void;
  /** A pairing code was read. Scanning has stopped. */
  found: (code: string) => void;
  /** `foreign`: a QR code that is not ours, scanning goes on. The others end it. */
  problem: (problem: ScanProblem) => void;
  /** The app went to the background, and the camera was closed. */
  hidden: () => void;
}

export const canScan = () => !!navigator.mediaDevices?.getUserMedia;

/** Start the camera in `video`. Returns what stops it. */
export function startScan(video: HTMLVideoElement, on: ScanEvents): () => void {
  const canvas = document.createElement("canvas");
  let stream: MediaStream | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Set by stop, so that a camera which opens late, after the user has already
  // cancelled, is closed again. Easy to lose.
  let stopped = false;

  function stop() {
    stopped = true;
    clearTimeout(timer);
    stream?.getTracks().forEach((track) => track.stop());
    stream = undefined;
    video.srcObject = null;
    document.removeEventListener("visibilitychange", away);
  }

  // Never keep the camera open in the background.
  function leave() {
    stop();
    on.hidden();
  }

  function away() {
    // While the camera is still opening, Android's permission prompt hides the
    // app too; `open` looks again once it has the camera.
    if (document.visibilityState === "hidden" && stream) leave();
  }

  function frame() {
    if (stopped) return;
    const { videoWidth, videoHeight } = video;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (context && videoWidth && videoHeight) {
      const scale = Math.min(1, MAX_SIDE / Math.max(videoWidth, videoHeight));
      canvas.width = Math.round(videoWidth * scale);
      canvas.height = Math.round(videoHeight * scale);
      context.drawImage(video, 0, 0, canvas.width, canvas.height);
      const image = context.getImageData(0, 0, canvas.width, canvas.height);
      const result = jsQR(image.data, image.width, image.height, { inversionAttempts: "dontInvert" });
      if (result) {
        if (/^HR1/i.test(result.data)) {
          stop();
          on.found(result.data);
          return;
        }
        on.problem("foreign");
      }
    }
    timer = setTimeout(frame, EVERY_MS);
  }

  async function open() {
    try {
      const opened = await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 } },
      });
      if (stopped) {
        opened.getTracks().forEach((track) => track.stop());
        return;
      }
      stream = opened;
      if (document.visibilityState === "hidden") {
        // The prompt may not be gone yet. If the app is still hidden after a
        // moment, the user has left.
        await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
        if (stopped) return;
        if (document.visibilityState === "hidden") return leave();
      }
      video.srcObject = opened;
      await video.play();
      if (stopped) return;
      on.ready();
      frame();
    } catch (error) {
      if (stopped) return;
      stop();
      on.problem((error as DOMException).name === "NotAllowedError" ? "denied" : "failed");
    }
  }

  document.addEventListener("visibilitychange", away);
  void open();
  return stop;
}
