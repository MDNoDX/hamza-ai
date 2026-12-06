import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Button } from "./Button";
import { Card } from "./Card";
import { StatusBadge } from "./StatusBadge";

afterEach(cleanup);

describe("Button", () => {
  it("defaults to type=button so it never submits forms by accident", () => {
    render(<Button>Save</Button>);
    const button = screen.getByRole("button", { name: "Save" });
    expect(button.getAttribute("type")).toBe("button");
    expect(button.className).toContain("hz-button--secondary");
  });

  it("applies variant and size classes", () => {
    render(
      <Button variant="primary" size="sm" disabled>
        Go
      </Button>,
    );
    const button = screen.getByRole("button", { name: "Go" }) as HTMLButtonElement;
    expect(button.className).toContain("hz-button--primary");
    expect(button.className).toContain("hz-button--sm");
    expect(button.disabled).toBe(true);
  });
});

describe("Card", () => {
  it("is a region labelled by its title", () => {
    render(<Card title="Capabilities">body</Card>);
    expect(screen.getByRole("region", { name: "Capabilities" })).toBeTruthy();
  });
});

describe("StatusBadge", () => {
  it("shows its label as text, not only color", () => {
    render(<StatusBadge tone="missing" label="Not connected" />);
    const badge = screen.getByText("Not connected");
    expect(badge.getAttribute("data-tone")).toBe("missing");
  });
});
