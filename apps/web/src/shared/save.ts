/** How long a browser gets to start saving before the file is let go, in milliseconds. */
const SAVING = 60_000;

/** Saves something to the device as a JSON file, laid out for a person to read. */
export const saveJson = (value: unknown, name: string): void =>
  save(JSON.stringify(value, null, 2), "application/json", name);

/** Saves text to the device as a file of some type. */
export function save(text: string, type: string, name: string): void {
  const file = new Blob([text], { type });
  const url = URL.createObjectURL(file);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), SAVING);
}
