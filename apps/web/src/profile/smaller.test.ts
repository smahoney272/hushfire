import { afterEach, describe, expect, it, vi } from "vitest";
import { smaller } from "./smaller";

const file = (type: string) => new File(["x"], "photo", { type });
const small = new Blob(["y"], { type: "image/jpeg" });
let drawn: unknown[];

/** A browser that opens a photo of this size. */
function opens(width: number, height: number) {
  drawn = [];
  const photo = { width, height, close: () => {} };
  vi.stubGlobal("createImageBitmap", () => Promise.resolve(photo));
  const paper = {
    fillRect: () => {},
    drawImage: (_: unknown, ...at: unknown[]) => (drawn = at),
  } as unknown as CanvasRenderingContext2D;
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(paper);
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((done) => done(small));
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("a photo being sent", () => {
  it("is the file itself if the server can open it", async () => {
    opens(4000, 3000);
    const photo = file("image/jpeg");
    expect(await smaller(photo)).toBe(photo);
  });

  it("is made smaller if it has too many pixels, or is of a kind the server can't open", async () => {
    opens(8064, 6048);
    expect(await smaller(file("image/jpeg"))).toBe(small);
    expect(drawn).toEqual([0, 0, 1365, 1024]);
    opens(400, 300);
    expect(await smaller(file("image/heic"))).toBe(small);
    // Never larger.
    expect(drawn).toEqual([0, 0, 400, 300]);
  });

  it("is left for the server to judge if this browser can't open it", async () => {
    vi.stubGlobal("createImageBitmap", () => Promise.reject(new Error("no")));
    const photo = file("image/png");
    expect(await smaller(photo)).toBe(photo);
  });
});
