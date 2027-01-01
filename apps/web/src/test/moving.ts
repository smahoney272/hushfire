import { vi } from "vitest";

/** One thing that was moved, and a way to let it finish. */
interface Moved {
  element: Element;
  frames: PropertyIndexedKeyframes;
  timing: KeyframeAnimationOptions;
}

/**
 * Stands in for the browser's animations, which jsdom hasn't got. Keeps what moved, and finishes when told to.
 * Undo it with `stop`.
 */
export function mockMoving() {
  const moved: Moved[] = [];
  const finishers = new Set<() => void>();
  const animate = vi.fn(function (this: Element, frames: unknown, timing: unknown) {
    moved.push({
      element: this,
      frames: frames as PropertyIndexedKeyframes,
      timing: timing as KeyframeAnimationOptions,
    });
    let finish: () => void = () => undefined;
    const finished = new Promise<void>((done) => (finish = done));
    finishers.add(finish);
    return { finished, finish, cancel: vi.fn() } as unknown as Animation;
  });
  Object.defineProperty(Element.prototype, "animate", { value: animate, configurable: true });
  return {
    moved,
    /** Whether anything with this class moved. */
    has: (name: string) => moved.some(({ element }) => element.classList.contains(name)),
    finish: () => finishers.forEach((finish) => finish()),
    stop: () => Reflect.deleteProperty(Element.prototype, "animate"),
  };
}
