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

function toMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) {
    const message = (error as IpcError).message;
    if (typeof message === "string") return message;
  }
  return String(error);
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw new Error(toMessage(error));
  }
}

export const ipc = {
  appInfo: () => call<AppInfo>("app_info"),
  capabilities: () => call<CapabilityView[]>("capabilities"),
  auditSummary: () => call<AuditSummary>("audit_summary"),
};
