import type { SummonKeyView } from "@hamza/ipc-types";
import { IS_WINDOWS } from "../platform";

/** The choices for the global "call HAMZA" key, as printed on the keyboard. */
export const SUMMON_KEYS: { key: SummonKeyView; keys: string }[] = [
  { key: "alt_space", keys: IS_WINDOWS ? "Alt+Space" : "⌥ Space" },
  { key: "ctrl_alt_space", keys: IS_WINDOWS ? "Ctrl+Alt+Space" : "⌃ ⌥ Space" },
  { key: "cmd_shift_space", keys: IS_WINDOWS ? "Ctrl+Shift+Space" : "⇧ ⌘ Space" },
];
