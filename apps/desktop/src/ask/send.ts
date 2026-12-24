import { useCallback } from "react";
import { errorCode } from "../core";
import { useI18n } from "../i18n";
import { ipc } from "../ipc";
import { voiceTrace } from "../voice/trace";
import { newId, useAskSession } from "./session";

/**
 * Sends a message in the shared Ask conversation (Ask page and Live voice). During a run the text
 * becomes an instruction for the next safe point. `spoken`: said aloud, so the answer is short.
 */
export function useSend(): (text: string, options?: { spoken?: boolean }) => void {
  const { ask, dispatch, conversationId, localOnly, model } = useAskSession();
  const { locale } = useI18n();
  const runId = ask.run.runId;
  return useCallback(
    (text, options) => {
      if (runId) {
        dispatch({ type: "instruct", userId: newId("u"), text });
        void ipc.chatInstruct(runId, text).catch(() => undefined);
        return;
      }
      const id = newId("run");
      dispatch({ type: "send", runId: id, userId: newId("u"), assistantId: newId("a"), text });
      voiceTrace.sent(id);
      ipc
        .chatSend(
          {
            runId: id,
            conversationId: conversationId.current,
            text,
            locale,
            localOnly,
            model: localOnly ? null : model,
            spoken: options?.spoken ?? false,
          },
          (event) => {
            voiceTrace.chatEvent(id, event);
            dispatch({ type: "event", runId: id, event });
          },
        )
        .then((summary) => {
          // `done` normally arrives first; this covers a run that ended without one.
          if (summary.outcome === "error") {
            voiceTrace.runFailed(id);
            dispatch({ type: "failed", runId: id, code: summary.errorCode ?? "unknown", message: "" });
          }
        })
        .catch((error: unknown) => {
          voiceTrace.runFailed(id);
          dispatch({
            type: "failed",
            runId: id,
            code: errorCode(error),
            message: error instanceof Error ? error.message : String(error),
          });
        });
    },
    [runId, locale, localOnly, model, dispatch, conversationId],
  );
}
