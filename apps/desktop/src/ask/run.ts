/**
 * Ask HAMZA state: the visible conversation plus the live run (tool activity, approvals, plan,
 * notices). Driven only by `ChatEventView`s from the core; the UI never invents progress.
 */
import type {
  ChatEventView,
  PlanStepEventView,
  RiskLevelView,
  StepStatusView,
  ToolPreviewView,
} from "@hamza/ipc-types";
import { conversationReducer, emptyConversation, type Conversation } from "./conversation";

export interface PendingApproval {
  approvalId: string;
  tool: string;
  capability: string;
  risk: RiskLevelView;
  preview: ToolPreviewView;
  reasons: string[];
  canAlwaysAllow: boolean;
  stepIdx: number | null;
}

export type ToolState = "proposed" | "running" | "ok" | "failed" | "denied";

export interface ToolActivity {
  callId: string;
  tool: string;
  state: ToolState;
  errorCode: string | null;
}

export interface PlanStep extends PlanStepEventView {
  status: StepStatusView;
}

export interface PlanState {
  taskId: number;
  goal: string;
  steps: PlanStep[];
}

export interface Notice {
  code: string;
  provider: string | null;
}

export interface ModelInfo {
  provider: string;
  model: string;
  local: boolean;
}

export interface RunState {
  /** Set while a run is active. */
  runId: string | null;
  /** The assistant message this run streams into. */
  assistantId: string | null;
  model: ModelInfo | null;
  paused: boolean;
  approvals: PendingApproval[];
  tools: ToolActivity[];
  plan: PlanState | null;
  notices: Notice[];
}

export interface AskState {
  conversation: Conversation;
  run: RunState;
  /** Model of the last finished run (shown after the run ends). */
  lastModel: ModelInfo | null;
}

const idleRun: RunState = {
  runId: null,
  assistantId: null,
  model: null,
  paused: false,
  approvals: [],
  tools: [],
  plan: null,
  notices: [],
};

export const emptyAsk: AskState = { conversation: emptyConversation, run: idleRun, lastModel: null };

export type AskAction =
  | { type: "send"; runId: string; userId: string; assistantId: string; text: string }
  /** A mid-run instruction the user typed (shown as their message). */
  | { type: "instruct"; userId: string; text: string }
  | { type: "event"; runId: string; event: ChatEventView }
  /** `chat_send` itself failed (before or instead of a `done` event). */
  | { type: "failed"; runId: string; code: string; message: string }
  | { type: "paused"; paused: boolean }
  | { type: "reset" }
  /** The window was opened again: show the conversation the core kept in memory. */
  | { type: "restore"; conversation: Conversation; lastModel: ModelInfo | null };

export function isRunning(state: AskState): boolean {
  return state.run.runId !== null;
}

function setTool(tools: ToolActivity[], callId: string, patch: Partial<ToolActivity>): ToolActivity[] {
  return tools.map((t) => (t.callId === callId ? { ...t, ...patch } : t));
}

function finish(state: AskState, conversation: Conversation): AskState {
  return { conversation, run: idleRun, lastModel: state.run.model ?? state.lastModel };
}

function applyEvent(state: AskState, event: ChatEventView): AskState {
  const { run } = state;
  const id = run.assistantId ?? "";
  const conv = (e: Parameters<typeof conversationReducer>[1]) => conversationReducer(state.conversation, e);
  switch (event.event) {
    case "run_started":
      return { ...state, run: { ...run, model: { provider: event.data.provider, model: event.data.model, local: event.data.local } } };
    case "model_served":
      return { ...state, run: { ...run, model: { provider: event.data.provider, model: event.data.model, local: event.data.local } } };
    case "notice":
      return { ...state, run: { ...run, notices: [...run.notices, event.data] } };
    case "text_delta":
      return { ...state, conversation: conv({ type: "assistant-delta", id, text: event.data.text }) };
    case "tool_proposed":
      return {
        ...state,
        run: {
          ...run,
          tools: [...run.tools, { callId: event.data.callId, tool: event.data.tool, state: "proposed", errorCode: null }],
        },
      };
    case "approval_requested": {
      const d = event.data;
      const approval: PendingApproval = {
        approvalId: d.approvalId,
        tool: d.tool,
        capability: d.capability,
        risk: d.risk,
        preview: d.preview,
        reasons: d.reasons,
        canAlwaysAllow: d.canAlwaysAllow,
        stepIdx: d.stepIdx,
      };
      return { ...state, run: { ...run, approvals: [...run.approvals, approval] } };
    }
    case "approval_resolved": {
      const resolved = run.approvals.find((a) => a.approvalId === event.data.approvalId);
      const approvals = run.approvals.filter((a) => a.approvalId !== event.data.approvalId);
      const tools =
        !event.data.approved && resolved
          ? run.tools.map((t) => (t.tool === resolved.tool && t.state === "proposed" ? { ...t, state: "denied" as const } : t))
          : run.tools;
      return { ...state, run: { ...run, approvals, tools } };
    }
    case "tool_started":
      return { ...state, run: { ...run, tools: setTool(run.tools, event.data.callId, { state: "running" }) } };
    case "tool_finished":
      return {
        ...state,
        run: {
          ...run,
          tools: setTool(run.tools, event.data.callId, {
            state: event.data.ok ? "ok" : "failed",
            errorCode: event.data.errorCode,
          }),
        },
      };
    case "plan_created":
      return {
        ...state,
        run: {
          ...run,
          plan: {
            taskId: event.data.taskId,
            goal: event.data.goal,
            steps: event.data.steps.map((s) => ({ ...s, status: "pending" as const })),
          },
        },
      };
    case "step_status": {
      const plan = run.plan;
      if (!plan || plan.taskId !== event.data.taskId) return state;
      const steps = plan.steps.map((s) => (s.idx === event.data.idx ? { ...s, status: event.data.status } : s));
      return { ...state, run: { ...run, plan: { ...plan, steps } } };
    }
    case "instruction_received": {
      // What comes next answers the instruction: it gets its own bubble below it.
      const next = `${id}+`;
      let conversation = conv({ type: "assistant-next", id });
      conversation = conversationReducer(conversation, { type: "assistant-start", id: next });
      return { ...state, conversation, run: { ...run, assistantId: next } };
    }
    case "usage":
      return state;
    case "error":
      if (event.data.code === "cancelled") return { ...state, conversation: conv({ type: "assistant-cancel", id }) };
      return {
        ...state,
        conversation: conv({ type: "assistant-error", id, message: event.data.message, code: event.data.code }),
      };
    case "done": {
      const reason = event.data.stopReason;
      const conversation =
        reason === "cancelled"
          ? conv({ type: "assistant-cancel", id })
          : reason === "error"
            ? state.conversation
            : conv({ type: "assistant-done", id });
      return finish(state, conversation);
    }
  }
}

export function askReducer(state: AskState, action: AskAction): AskState {
  switch (action.type) {
    case "send": {
      if (isRunning(state)) return state;
      let conversation = conversationReducer(state.conversation, { type: "user", id: action.userId, text: action.text });
      conversation = conversationReducer(conversation, { type: "assistant-start", id: action.assistantId });
      return { ...state, conversation, run: { ...idleRun, runId: action.runId, assistantId: action.assistantId } };
    }
    case "instruct":
      if (!isRunning(state)) return state;
      return {
        ...state,
        conversation: conversationReducer(state.conversation, { type: "user", id: action.userId, text: action.text }),
      };
    case "event":
      // Late events of an earlier run are ignored.
      if (action.runId !== state.run.runId) return state;
      return applyEvent(state, action.event);
    case "failed": {
      if (action.runId !== state.run.runId) return state;
      const id = state.run.assistantId ?? "";
      return finish(
        state,
        conversationReducer(state.conversation, { type: "assistant-error", id, message: action.message, code: action.code }),
      );
    }
    case "paused":
      return isRunning(state) ? { ...state, run: { ...state.run, paused: action.paused } } : state;
    case "reset":
      return isRunning(state) ? state : emptyAsk;
    case "restore":
      // Something was already typed and sent in this window: keep that.
      return state.conversation.messages.length > 0 || isRunning(state)
        ? state
        : { ...emptyAsk, conversation: action.conversation, lastModel: action.lastModel };
  }
}
