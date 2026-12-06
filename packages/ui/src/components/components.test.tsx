import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Button } from "./Button";
import { Card } from "./Card";
import { EmptyState } from "./EmptyState";
import { Skeleton } from "./Skeleton";
import { VirtualList } from "./VirtualList";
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

describe("EmptyState", () => {
  it("renders a heading, explanation and footer", () => {
    render(
      <EmptyState title="Not connected yet" footer={<StatusBadge tone="planned" label="Planned · Phase 5" />}>
        <p>Metrics appear once measured.</p>
      </EmptyState>,
    );
    expect(screen.getByRole("heading", { level: 3, name: "Not connected yet" })).toBeTruthy();
    expect(screen.getByText("Metrics appear once measured.")).toBeTruthy();
    expect(screen.getByText("Planned · Phase 5")).toBeTruthy();
  });

  it("supports level 2 headings", () => {
    render(<EmptyState title="Nothing yet" level={2} />);
    expect(screen.getByRole("heading", { level: 2, name: "Nothing yet" })).toBeTruthy();
  });
});

describe("Skeleton", () => {
  it("is hidden from assistive tech", () => {
    const { container } = render(<Skeleton lines={2} />);
    const el = container.querySelector("[data-skeleton]");
    expect(el?.getAttribute("aria-hidden")).toBe("true");
    expect(container.querySelectorAll(".hz-skeleton")).toHaveLength(2);
  });

  it("renders a single block when a height is given", () => {
    const { container } = render(<Skeleton height="80px" />);
    expect(container.querySelector("[data-skeleton='block']")).toBeTruthy();
  });
});

describe("Card busy state", () => {
  it("sets aria-busy only while loading", () => {
    const { rerender } = render(<Card title="Core" busy />);
    expect(screen.getByRole("region", { name: "Core" }).getAttribute("aria-busy")).toBe("true");
    rerender(<Card title="Core" />);
    expect(screen.getByRole("region", { name: "Core" }).getAttribute("aria-busy")).toBeNull();
  });
});

describe("VirtualList", () => {
  const rows = Array.from({ length: 1000 }, (_, i) => ({ id: `row-${i}`, label: `Row ${i}` }));

  it("mounts only a window of a long list and reports the full size", () => {
    render(
      <VirtualList
        items={rows}
        label="Rows"
        estimateSize={40}
        getKey={(r) => r.id}
        renderItem={(r) => <span>{r.label}</span>}
      />,
    );
    const list = screen.getByRole("list", { name: "Rows" });
    const items = screen.getAllByRole("listitem");
    expect(items.length).toBeGreaterThan(0);
    expect(items.length).toBeLessThan(rows.length);
    expect(items[0]?.getAttribute("aria-setsize")).toBe("1000");
    expect(items[0]?.getAttribute("aria-posinset")).toBe("1");
    expect(list.textContent).toContain("Row 0");
    expect(list.textContent).not.toContain("Row 999");
  });

  it("renders nothing but the list shell when empty", () => {
    render(<VirtualList items={[]} label="Empty" getKey={(_, i) => i} renderItem={() => null} />);
    expect(screen.getByRole("list", { name: "Empty" })).toBeTruthy();
    expect(screen.queryAllByRole("listitem")).toHaveLength(0);
  });

  it("exposes a polite log region for streaming content", () => {
    render(<VirtualList items={[]} label="Conversation" live="polite" getKey={(_, i) => i} renderItem={() => null} />);
    expect(screen.getByRole("log", { name: "Conversation" }).getAttribute("aria-live")).toBe("polite");
  });
});
