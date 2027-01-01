import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Button } from "./Button";
import { Mark } from "./Mark";
import { axeViolations } from "./testing";

describe("Button", () => {
  it("defaults to a non-submitting secondary button", () => {
    render(<Button>Hold back</Button>);
    const button = screen.getByRole("button", { name: "Hold back" });
    expect(button).toHaveAttribute("type", "button");
    expect(button).toHaveClass("hf-button--secondary");
  });

  it("keeps a danger button's icon out of its name", () => {
    render(
      <Button variant="danger" icon={<svg />}>
        Leave the circle
      </Button>,
    );
    expect(screen.getByRole("button", { name: "Leave the circle" })).toHaveClass(
      "hf-button--danger",
    );
  });

  it("has no axe violations", async () => {
    const { container } = render(
      <div>
        <Button variant="primary">Pull up a chair</Button>
        <Button>Hold back</Button>
        <Button variant="danger" icon={<svg />}>
          Leave the circle
        </Button>
      </div>,
    );
    expect(await axeViolations(container)).toEqual([]);
  });
});

describe("Mark", () => {
  it("is hidden when decorative and an image when labelled", () => {
    const { rerender, container } = render(<Mark />);
    expect(container.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    rerender(<Mark label="Ember Vale" />);
    expect(screen.getByRole("img", { name: "Ember Vale" })).toBeInTheDocument();
  });
});
