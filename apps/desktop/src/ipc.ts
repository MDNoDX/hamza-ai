/**
 * The only place the UI talks to the Rust core. Every command here must also be listed in
 * `src-tauri/build.rs` (AppManifest) and allowed in `src-tauri/capabilities/main.json`.
 * Types come from Rust via ts-rs (`@hamza/ipc-types`).
 */
import { invoke } from "@tauri-apps/api/core";
import type { AppInfo, AuditSummary, CapabilityView, IpcError } from "@hamza/ipc-types";

export type { AppInfo, AuditSummary, CapabilityView, IpcError };

/** True when running inside the Tauri webview (false in a plain browser or tests). */
export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function isIpcError(error: unknown): error is IpcError {
  return (
    typeof error === "object" &&
    error !== null &&
    typeof (error as IpcError).message === "string" &&
    typeof (error as IpcError).code === "string"
  );
}

/** Error thrown by every command: `code` selects the localized text, `message` is detail only. */
function toError(error: unknown): Error & { code: string } {
  if (isIpcError(error)) return Object.assign(new Error(error.message), { code: error.code });
  const message = error instanceof Error ? error.message : String(error);
  return Object.assign(new Error(message), { code: "unknown" });
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toError(error);
  }
}

export const ipc = {
  appInfo: () => call<AppInfo>("app_info"),
  capabilities: () => call<CapabilityView[]>("capabilities"),
  auditSummary: () => call<AuditSummary>("audit_summary"),
};
