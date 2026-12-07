import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApprovalCard, type ApprovalRequest } from "./ApprovalCard";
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
  const request: ApprovalRequest = {
    id: "r1",
    capabilityTitle: "Storage cleanup",
    capabilityId: "storage.cleanup",
    risk: "MODIFYING",
    summary: "Move 2 items to the Trash.",
    preview: "~/Downloads/a.dmg\n~/Downloads/b.zip",
    reversible: true,
  };

  it("shows risk, exact preview and reversibility", () => {
    render(<ApprovalCard request={request} />);
    expect(screen.getByRole("group", { name: uz.capabilities.storage.cleanup.title })).toBeTruthy();
    expect(screen.getByText(uz.risk.MODIFYING)).toBeTruthy();
    expect(screen.getByLabelText(uz.approval.previewLabel).textContent).toBe(request.preview);
    expect(screen.getByText(new RegExp(uz.approval.reversible))).toBeTruthy();
  });

  it("disables decisions when no handler is wired", () => {
    render(<ApprovalCard request={request} />);
    expect((screen.getByRole("button", { name: uz.approval.approveOnce }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("button", { name: uz.approval.deny }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("reports the decision with the request id", () => {
    const onApprove = vi.fn();
    const onDeny = vi.fn();
    render(<ApprovalCard request={{ ...request, reversible: false }} onApprove={onApprove} onDeny={onDeny} />);
    fireEvent.click(screen.getByRole("button", { name: uz.approval.approveOnce }));
    fireEvent.click(screen.getByRole("button", { name: uz.approval.deny }));
    expect(onApprove).toHaveBeenCalledWith("r1");
    expect(onDeny).toHaveBeenCalledWith("r1");
    expect(screen.getByText(new RegExp(uz.approval.irreversible))).toBeTruthy();
  });
});
