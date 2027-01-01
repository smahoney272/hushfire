import { encode } from "uqr";

interface QrCodeProps {
  /** What the code holds, such as a link. */
  value: string;
  /** What it is, for people who can't see it. */
  label: string;
}

/**
 * A QR code, drawn as one SVG path in the text colour on the page's background, with the quiet
 * zone scanners need around it.
 */
export function QrCode({ value, label }: QrCodeProps) {
  const { data, size } = encode(value, { ecc: "M", border: 4 });
  const path = data
    .flatMap((row, y) => row.map((dark, x) => (dark ? `M${x} ${y}h1v1h-1z` : "")))
    .join("");
  return (
    <svg
      className="role-sheet__qr"
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label={label}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} className="role-sheet__qr-light" />
      <path d={path} className="role-sheet__qr-dark" />
    </svg>
  );
}
