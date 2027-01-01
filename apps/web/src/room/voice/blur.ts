import wasmBinaryPath from "@mediapipe/tasks-vision/vision_wasm_internal.wasm?url";
import wasmLoaderPath from "@mediapipe/tasks-vision/vision_wasm_internal.js?url";
import type { ImageSegmenter } from "@mediapipe/tasks-vision";
import model from "./selfie_segmenter.tflite?url";

/** How wide the background is drawn before it's stretched again. Little enough that no words or faces are left in it. */
const ROUGH = 28;
/** The least time between pictures, in milliseconds. */
const EVERY = 50;

/** A camera with everything but the person blurred. */
export interface Blurred {
  stream: MediaStream;
  /** Stops blurring. The camera itself goes on. */
  stop: () => void;
}

/** What finds the person, fetched from this instance the first time someone wants it and kept until the page closes. */
let finder: Promise<ImageSegmenter> | undefined;

function find(): Promise<ImageSegmenter> {
  finder ??= import("@mediapipe/tasks-vision").then(({ ImageSegmenter }) =>
    ImageSegmenter.createFromOptions(
      { wasmBinaryPath, wasmLoaderPath },
      {
        baseOptions: { modelAssetPath: model, delegate: "CPU" },
        runningMode: "VIDEO",
        outputConfidenceMasks: true,
        outputCategoryMask: false,
      },
    ),
  );
  // Another try can work, such as once they're back online.
  finder.catch(() => (finder = undefined));
  return finder;
}

function drawing(width: number, height: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d");
  if (!pen) throw new Error("This browser can't draw.");
  return { canvas, pen };
}

/**
 * Blurs what's behind someone, on their own device (ADR 0161). Nothing that isn't blurred is ever in what it gives
 * back: if it can't tell where they are, there's no new picture. `onLost` is told if it has to give up.
 */
export async function blur(camera: MediaStream, onLost: () => void): Promise<Blurred> {
  const segmenter = await find();
  const video = document.createElement("video");
  video.muted = true;
  video.playsInline = true;
  video.srcObject = camera;
  await video.play();
  const { videoWidth: width, videoHeight: height } = video;
  const whole = drawing(width, height);
  const person = drawing(width, height);
  const rough = drawing(ROUGH, Math.max(1, Math.round((ROUGH * height) / width)));

  let timer: ReturnType<typeof setTimeout> | undefined;
  let mask: ReturnType<typeof drawing> | undefined;
  let pixels: ImageData | undefined;

  const draw = () => {
    segmenter.segmentForVideo(video, performance.now(), ({ confidenceMasks }) => {
      const found = confidenceMasks?.[0];
      if (!found) return;
      if (mask?.canvas.width !== found.width || mask.canvas.height !== found.height) {
        mask = drawing(found.width, found.height);
        pixels = mask.pen.createImageData(found.width, found.height);
      }
      if (!pixels) return;
      const sure = found.getAsFloat32Array();
      for (let i = 0; i < sure.length; i++) pixels.data[4 * i + 3] = 255 * (sure[i] ?? 0);
      mask.pen.putImageData(pixels, 0, 0);

      person.pen.globalCompositeOperation = "copy";
      person.pen.drawImage(mask.canvas, 0, 0, width, height);
      person.pen.globalCompositeOperation = "source-in";
      person.pen.drawImage(video, 0, 0, width, height);
      rough.pen.drawImage(video, 0, 0, rough.canvas.width, rough.canvas.height);
      whole.pen.drawImage(rough.canvas, 0, 0, width, height);
      whole.pen.drawImage(person.canvas, 0, 0);
    });
  };
  const stop = () => {
    clearTimeout(timer);
    timer = undefined;
    video.srcObject = null;
    for (const track of stream.getTracks()) track.stop();
  };
  const next = () => {
    const from = performance.now();
    try {
      draw();
    } catch {
      stop();
      onLost();
      return;
    }
    // Two thirds of a slow device's time is left for everything else.
    timer = setTimeout(next, Math.max(EVERY, 2 * (performance.now() - from)));
  };
  const stream = whole.canvas.captureStream();
  next();
  return { stream, stop };
}
