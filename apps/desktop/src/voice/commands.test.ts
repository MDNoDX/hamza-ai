import { describe, expect, it } from "vitest";
import { spokenCommand } from "./commands";

describe("spokenCommand", () => {
  it.each(["Toʻxta.", "to'xta, to'xta", "Hamza, boʻldi!", "Bo‘ldi", "Jim boʻl", "Stop", "Yetarli"])("stops on %s", (s) =>
    expect(spokenCommand(s)).toBe("stop"),
  );
  it.each(["Suhbatni tugat.", "Hamza, suhbatni tugat", "End the conversation"])("ends on %s", (s) =>
    expect(spokenCommand(s)).toBe("end"),
  );
  it.each(["", "Hamza", "Musiqani toʻxtat", "Boʻldi, endi ob-havoni ayt", "Yetarli pul bormi?"])("lets %s through", (s) =>
    expect(spokenCommand(s)).toBeNull(),
  );
});
