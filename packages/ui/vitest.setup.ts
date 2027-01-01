import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(cleanup);

// axe-core probes canvas for icon ligatures; jsdom has none, so say so quietly.
HTMLCanvasElement.prototype.getContext = () => null;
