/** The largest file the server takes, in bytes. */
const mostBytes = 10 * 1024 * 1024;
/** The most pixels sent as they are. The server opens a few more. */
const mostPixels = 24_000_000;
/** The shorter side of a photo made smaller here. The server's copy is smaller still. */
const side = 1024;
/** What the server opens. A phone may give others, which its own browser can turn into one. */
const opened: readonly string[] = ["image/jpeg", "image/png", "image/webp"];

/** A photo the server can open: the file itself, or a smaller copy if it's too large or of another kind. */
export async function smaller(file: File): Promise<Blob> {
  try {
    const photo = await createImageBitmap(file, { imageOrientation: "from-image" });
    const { width, height } = photo;
    if (opened.includes(file.type) && file.size <= mostBytes && width * height <= mostPixels) {
      photo.close();
      return file;
    }
    const scale = Math.min(1, side / Math.min(width, height));
    const canvas = document.createElement("canvas");
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    const paper = canvas.getContext("2d");
    if (!paper) return file;
    // What was see-through is white, as in the server's own copy.
    paper.fillStyle = "white";
    paper.fillRect(0, 0, canvas.width, canvas.height);
    paper.drawImage(photo, 0, 0, canvas.width, canvas.height);
    photo.close();
    return await new Promise((resolve) =>
      canvas.toBlob((copy) => resolve(copy ?? file), "image/jpeg", 0.9),
    );
  } catch {
    // This browser can't open it. The server says so if it can't either.
    return file;
  }
}
