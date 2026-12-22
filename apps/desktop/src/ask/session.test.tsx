import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { AskSessionProvider, serializeSession, useAskSession, type SavedSession } from "./session";

afterEach(cleanup);

function Page() {
  const { ask, dispatch, conversationId } = useAskSession();
  return (
    <div>
      <p data-testid="count">{ask.conversation.messages.length}</p>
      <p data-testid="conv">{conversationId.current}</p>
      <button type="button" onClick={() => dispatch({ type: "send", runId: "r1", userId: "u1", assistantId: "a1", text: "Salom" })}>
        send
      </button>
    </div>
  );
}

function Shell() {
  const [onAsk, setOnAsk] = useState(true);
  return (
    <>
      <button type="button" onClick={() => setOnAsk((v) => !v)}>
        toggle
      </button>
      {onAsk ? <Page /> : <p>other page</p>}
    </>
  );
}

describe("AskSessionProvider", () => {
  it("keeps the conversation when the Ask page unmounts and comes back (K19)", () => {
    render(
      <AskSessionProvider>
        <Shell />
      </AskSessionProvider>,
    );
    const conv = screen.getByTestId("conv").textContent;
    fireEvent.click(screen.getByText("send"));
    const count = screen.getByTestId("count").textContent;
    expect(Number(count)).toBeGreaterThan(0);
    fireEvent.click(screen.getByText("toggle"));
    expect(screen.queryByTestId("count")).toBeNull();
    fireEvent.click(screen.getByText("toggle"));
    expect(screen.getByTestId("count").textContent).toBe(count);
    expect(screen.getByTestId("conv").textContent).toBe(conv);
  });
});

it("a very long conversation is dropped from the saved session, the local-only choice is not", () => {
  const saved: SavedSession = {
    conversationId: "c",
    conversation: { messages: [{ id: "u", role: "user", text: "x".repeat(1_100_000), status: "complete" }] },
    lastModel: null,
    localOnly: true,
    model: null,
  };
  expect(JSON.parse(serializeSession(saved))).toMatchObject({ localOnly: true, conversation: { messages: [] } });
});
