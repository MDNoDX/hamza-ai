import { useCallback, useEffect, useState } from "react";

/** "system" follows macOS (Accessibility → Reduce motion); "reduce" forces it on in HAMZA. */
export type MotionPreference = "system" | "reduce";

const STORAGE_KEY = "hamza.motion";
const QUERY = "(prefers-reduced-motion: reduce)";

export function readMotionPreference(storage: Pick<Storage, "getItem"> = window.localStorage): MotionPreference {
  try {
    return storage.getItem(STORAGE_KEY) === "reduce" ? "reduce" : "system";
  } catch {
    return "system";
  }
}

/** Applies the preference to <html data-motion>, which tokens.css and motion.css honour. */
export function applyMotionPreference(pref: MotionPreference, root: HTMLElement = document.documentElement): void {
  if (pref === "reduce") root.dataset.motion = "reduce";
  else delete root.dataset.motion;
}

function systemReducesMotion(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(QUERY).matches;
}

export function useMotion(): {
  preference: MotionPreference;
  setPreference: (pref: MotionPreference) => void;
  systemReduced: boolean;
  reduced: boolean;
} {
  const [preference, setPref] = useState<MotionPreference>(() => readMotionPreference());
  const [systemReduced, setSystemReduced] = useState<boolean>(() => systemReducesMotion());

  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const mql = window.matchMedia(QUERY);
    const onChange = () => setSystemReduced(mql.matches);
    mql.addEventListener("change", onChange);
    return () => mql.removeEventListener("change", onChange);
  }, []);

  useEffect(() => applyMotionPreference(preference), [preference]);

  const setPreference = useCallback((pref: MotionPreference) => {
    try {
      window.localStorage.setItem(STORAGE_KEY, pref);
    } catch {
      // Storage unavailable: the preference still applies for this session.
    }
    setPref(pref);
  }, []);

  return { preference, setPreference, systemReduced, reduced: preference === "reduce" || systemReduced };
}
