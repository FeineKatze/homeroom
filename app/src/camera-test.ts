// Temporary check before building QR scanning: can this web view open the
// camera, show it, and read the pixels back (which decoding needs)?

/** Start or stop the test. `report` receives the findings so far. */
export function cameraTest(video: HTMLVideoElement, report: (text: string) => void) {
  let stream: MediaStream | null = null;

  function stop() {
    stream?.getTracks().forEach((track) => track.stop());
    stream = null;
    video.srcObject = null;
    video.hidden = true;
  }

  async function start() {
    const lines: string[] = [];
    const say = (line: string) => {
      lines.push(line);
      report(lines.join("\n"));
    };
    say(`page: ${location.origin} (secure context: ${window.isSecureContext ? "yes" : "NO"})`);
    if (!navigator.mediaDevices?.getUserMedia) {
      say("FAIL: this web view offers no camera API");
      return;
    }
    say("asking for the camera…");
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 } },
      });
      const track = stream.getVideoTracks()[0];
      say(`opened: ${track.label || "camera"} (facing ${track.getSettings().facingMode ?? "?"})`);
      video.hidden = false;
      video.srcObject = stream;
      await video.play();
      await new Promise((resolve) => setTimeout(resolve, 1500));
      const { videoWidth: width, videoHeight: height } = video;
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const context = canvas.getContext("2d", { willReadFrequently: true });
      if (!context || !width || !height) {
        say("FAIL: the camera opened but delivered no picture");
        return;
      }
      context.drawImage(video, 0, 0);
      const pixels = context.getImageData(0, 0, width, height).data;
      let low = 255;
      let high = 0;
      for (let i = 0; i < pixels.length; i += 4 * 97) {
        low = Math.min(low, pixels[i]);
        high = Math.max(high, pixels[i]);
      }
      say(`frame: ${width}×${height}, brightness ${low}–${high}`);
      say(
        high - low > 20
          ? "PASS: preview running and pixels readable (check that you can see it)"
          : "UNCLEAR: the frame is one flat shade. Point at something with contrast and retry",
      );
    } catch (error) {
      const e = error as DOMException;
      say(`FAIL: ${e.name}: ${e.message}`);
      stop();
    }
  }

  // Never keep the camera open in the background.
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") stop();
  });

  return {
    get running() {
      return stream !== null;
    },
    start,
    stop,
  };
}
