import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApprovalCard } from "./ApprovalCard";
import type { PendingApproval } from "./run";
import { Composer } from "./Composer";
import { createI18n, uz } from "../i18n";
import { MessageList } from "./MessageList";

afterEach(cleanup);

const { t } = createI18n("uz");

describe("Composer", () => {
  it("cannot send without a handler and explains why", () => {
    render(<Composer disabledReason="Hali ulanmagan — {sabab}." />);
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "hello" } });
    const send = screen.getByRole("button", { name: uz.composer.sendAria }) as HTMLButtonElement;
    expect(send.disabled).toBe(true);
    expect(input.getAttribute("aria-describedby")).toBeTruthy();
    expect(screen.getByText(/Hali ulanmagan/)).toBeTruthy();
  });

  it("sends trimmed text on Enter and clears, but not on Shift+Enter", () => {
    const onSend = vi.fn();
    render(<Composer onSend={onSend} />);
    const input = screen.getByLabelText(uz.composer.inputLabel) as HTMLTextAreaElement;
    fireEvent.change(input, { target: { value: "  hi  " } });
    fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onSend).toHaveBeenCalledWith("hi");
    expect(input.value).toBe("");
  });

  it("does not send while a reply is streaming", () => {
    const onSend = vi.fn();
    render(<Composer onSend={onSend} busy />);
    const input = screen.getByLabelText(uz.composer.inputLabel);
    fireEvent.change(input, { target: { value: "hi" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(onSend).not.toHaveBeenCalled();
  });
});

describe("MessageList", () => {
  it("copies a finished reply as it was written", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    render(<MessageList messages={[{ id: "a1", role: "assistant", text: "**Reja**", status: "complete" }]} />);
    expect(screen.getByText("Reja").tagName).toBe("STRONG");
    fireEvent.click(screen.getByRole("button", { name: uz.messages.copy }));
    expect(await screen.findByRole("button", { name: uz.messages.copied })).toBeTruthy();
    expect(writeText).toHaveBeenCalledWith("**Reja**");
    vi.unstubAllGlobals();
  });

  it("renders messages in a polite log and marks streaming replies", () => {
    render(
      <MessageList
        messages={[
          { id: "u1", role: "user", text: "hello", status: "complete" },
          { id: "a1", role: "assistant", text: "Hi th", status: "streaming" },
        ]}
      />,
    );
    expect(screen.getByRole("log", { name: uz.messages.listLabel })).toBeTruthy();
    expect(screen.getByText("hello")).toBeTruthy();
    expect(screen.getByText(uz.messages.replying)).toBeTruthy();
  });

  it("shows reply errors as alerts", () => {
    render(<MessageList messages={[{ id: "a1", role: "assistant", text: "", status: "error", error: "timeout" }]} />);
    expect(screen.getByRole("alert").textContent).toContain("timeout");
  });

  it("shows the localized message for an error code", () => {
    render(
      <MessageList
        messages={[{ id: "a1", role: "assistant", text: "", status: "error", error: "raw", errorCode: "rate_limited" }]}
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe(t("messages.failed", { error: uz.errors.rate_limited }));
  });
});

describe("ApprovalCard", () => {
  const request: PendingApproval = {
    approvalId: "approval-1",
    tool: "notes_create",
    capability: "notes.create",
    risk: "MODIFYING",
    preview: { summary: "Create note", details: ["# Shopping"], targets: ["/data/workspace/notes/shopping.md"] },
    reasons: ["no grant covers notes.create"],
    canAlwaysAllow: true,
    stepIdx: null,
  };

  it("shows the localized tool, risk and the exact preview", () => {
    render(<ApprovalCard request={request} />);
    expect(screen.getByRole("group", { name: uz.tools.notes_create })).toBeTruthy();
    expect(screen.getByText(uz.risk.MODIFYING)).toBeTruthy();
    expect(screen.getByLabelText(uz.approval.previewLabel).textContent).toBe("# Shopping");
    expect(screen.getByLabelText(uz.approval.targets).textContent).toBe("/data/workspace/notes/shopping.md");
  });

  it("a target cannot hide extra lines or direction tricks", () => {
    render(
      <ApprovalCard
        request={{ ...request, preview: { ...request.preview, targets: ["/safe/a.md\n/Users/me/.ssh/id_rsa", "x\u202Edm.exe"] } }}
      />,
    );
    const items = within(screen.getByLabelText(uz.approval.targets)).getAllByRole("listitem");
    expect(items).toHaveLength(2);
    expect(items[0]?.textContent).toBe("/safe/a.md⏎/Users/me/.ssh/id_rsa");
    expect(items[1]?.textContent).toBe("x\\u{202e}dm.exe");
  });

  it("disables decisions when no handler is wired", () => {
    render(<ApprovalCard request={request} />);
    expect((screen.getByRole("button", { name: uz.approval.approveOnce }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("button", { name: uz.approval.deny }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("approves once, then cannot be clicked again", () => {
    const onApprove = vi.fn();
    render(<ApprovalCard request={request} onApprove={onApprove} onDeny={() => undefined} />);
    fireEvent.click(screen.getByRole("button", { name: uz.approval.approveOnce }));
    expect(onApprove).toHaveBeenCalledWith("approval-1", false);
    expect((screen.getByRole("button", { name: uz.approval.deny }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("offers always-allow only when the core allows it", () => {
    const onApprove = vi.fn();
    const { unmount } = render(<ApprovalCard request={request} onApprove={onApprove} onDeny={() => undefined} />);
    fireEvent.click(screen.getByLabelText(uz.approval.alwaysAllow));
    fireEvent.click(screen.getByRole("button", { name: uz.approval.approveAlways }));
    expect(onApprove).toHaveBeenCalledWith("approval-1", true);
    unmount();

    render(<ApprovalCard request={{ ...request, risk: "HIGH_IMPACT", canAlwaysAllow: false }} onDeny={() => undefined} />);
    expect(screen.queryByLabelText(uz.approval.alwaysAllow)).toBeNull();
    expect(screen.getByText(uz.approval.neverAlways)).toBeTruthy();
  });

  it("reports a denial with the approval id", () => {
    const onDeny = vi.fn();
    render(<ApprovalCard request={request} onApprove={() => undefined} onDeny={onDeny} />);
    fireEvent.click(screen.getByRole("button", { name: uz.approval.deny }));
    expect(onDeny).toHaveBeenCalledWith("approval-1");
  });
});
