// Read a pairing code from a QR code with the camera.

import jsQR from "jsqr";

/** Decoding cost grows with pixels; this is plenty for a code on a screen. */
const MAX_SIDE = 1024;

export function scanner(
  video: HTMLVideoElement,
  status: (text: string) => void,
  found: (code: string) => void,
) {
  const canvas = document.createElement("canvas");
  let stream: MediaStream | null = null;
  let timer: number | undefined;
  // Bumped by every start and stop, so that a camera which opens late, after
  // the user has already cancelled, is closed again.
  let session = 0;

  function stop() {
    session++;
    clearTimeout(timer);
    stream?.getTracks().forEach((track) => track.stop());
    stream = null;
    video.srcObject = null;
    video.hidden = true;
  }

  function scanFrame() {
    const { videoWidth, videoHeight } = video;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (context && videoWidth && videoHeight) {
      const scale = Math.min(1, MAX_SIDE / Math.max(videoWidth, videoHeight));
      canvas.width = Math.round(videoWidth * scale);
      canvas.height = Math.round(videoHeight * scale);
      context.drawImage(video, 0, 0, canvas.width, canvas.height);
      const image = context.getImageData(0, 0, canvas.width, canvas.height);
      const result = jsQR(image.data, image.width, image.height, {
        inversionAttempts: "dontInvert",
      });
      if (result) {
        if (/^SS1/i.test(result.data)) {
          stop();
          status("");
          found(result.data);
          return;
        }
        status("That QR code is not a pairing code from this app.");
      }
    }
    timer = window.setTimeout(scanFrame, 150);
  }

  async function start() {
    stop();
    const mine = session;
    status("Opening the camera…");
    try {
      const opened = await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 } },
      });
      if (mine !== session) {
        opened.getTracks().forEach((track) => track.stop());
        return;
      }
      stream = opened;
      video.hidden = false;
      video.srcObject = opened;
      await video.play();
      video.scrollIntoView({ behavior: "smooth", block: "center" });
      status("Point the camera at the code on the other device.");
      scanFrame();
    } catch (error) {
      if (mine !== session) return;
      stop();
      const reason =
        (error as DOMException).name === "NotAllowedError"
          ? "Camera access was denied."
          : "The camera could not be opened.";
      status(`${reason} Paste the code instead.`);
    }
  }

  // Never keep the camera open in the background.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      stop();
      status("");
    }
  });

  return { start, stop };
}
