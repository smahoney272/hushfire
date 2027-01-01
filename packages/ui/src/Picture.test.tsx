import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Picture, pictureNames } from "./Picture";
import { axeViolations } from "./testing";

const made = (name: string) => {
  const { container } = render(<Picture name={name} />);
  return container.innerHTML;
};

describe("a picture", () => {
  it("is made from the name when none was chosen, always the same way", () => {
    expect(made("Bo")).toContain(">B<");
    expect(made("Bo")).toBe(made("Bo"));
    const names = ["Ana", "Bo", "Cai", "Dee", "Eli", "Fay", "Gus", "Hal", "Ivy"];
    const patterns = names.map((name) => made(name).replace(/<text.*/, ""));
    expect(new Set(patterns).size).toBeGreaterThan(3);
    // A letter outside the basic plane isn't cut in half.
    expect(made("𝔅o")).toContain(">𝔅<");
  });

  it("is the one they chose, unless the app doesn't have it", () => {
    for (const picture of pictureNames) {
      const { container } = render(<Picture name="Bo" picture={picture} />);
      expect(container.querySelector("svg")).toHaveAttribute("data-picture", picture);
      expect(container).not.toHaveTextContent("B");
    }
    for (const unknown of ["dragon", "constructor"]) {
      const { container } = render(<Picture name="Bo" picture={unknown} />);
      expect(container).toHaveTextContent("B");
    }
  });

  it("is their photo if they have one, and as without it if that can't be shown", async () => {
    const { container, rerender } = render(
      <Picture name="Bo" picture="owl" photo="/a" size={40} />,
    );
    const photo = container.querySelector("img");
    expect(photo).toHaveAttribute("src", "/a");
    expect(photo).toHaveAttribute("alt", "");
    expect(photo).toHaveAttribute("width", "40");
    fireEvent.error(photo!);
    expect(container.querySelector("svg")).toHaveAttribute("data-picture", "owl");
    // Another one is tried.
    rerender(<Picture name="Bo" picture="owl" photo="/b" label="Bo's photo" />);
    expect(screen.getByRole("img", { name: "Bo's photo" })).toHaveAttribute("src", "/b");
    expect(await axeViolations(container)).toEqual([]);
  });

  it("is silent beside a name, and has one of its own when alone", async () => {
    const { container } = render(
      <>
        <Picture name="Bo" picture="owl" />
        <Picture name="Bo" picture="owl" label="Owl" />
      </>,
    );
    expect(screen.getAllByRole("img")).toHaveLength(1);
    expect(screen.getByRole("img", { name: "Owl" })).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });
});
