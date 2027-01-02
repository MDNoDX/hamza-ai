import { describe, expect, it } from "vitest";
import { missingFields, petitionText, type PetitionValues } from "./petition";

const empty: PetitionValues = { to: "", role: "", name: "", request: "", reason: "", date: "" };
const full: PetitionValues = {
  to: "Fakultet dekani A. Karimovga",
  role: "2-kurs talabasi",
  name: "Sardor Aliyev",
  request: "imtihonni 25-yanvarga koʻchirishingizni",
  reason: "kasallik",
  date: "2027-yil 2-yanvar",
};

describe("petitionText", () => {
  it("puts the owner's words into the fixed letter", () => {
    expect(petitionText(full)).toBe(
      [
        "Fakultet dekani A. Karimovga",
        "2-kurs talabasi Sardor Aliyevdan",
        "",
        "Ariza",
        "",
        "Imtihonni 25-yanvarga koʻchirishingizni soʻrayman. Sabab: kasallik.",
        "",
        "2027-yil 2-yanvar",
        "Sardor Aliyev ____________",
      ].join("\n"),
    );
    expect(missingFields(full)).toEqual([]);
  });

  it("invents nothing: every missing fact stays in brackets, an empty role is left out", () => {
    const text = petitionText({ ...empty, name: "  " });
    for (const gap of ["[kimga]", "[ism-familiya]dan", "[nimani] soʻrayman", "Sabab: [sabab].", "[sana]"]) expect(text).toContain(gap);
    expect(missingFields({ ...empty, name: "  " })).toEqual(["to", "name", "request", "reason", "date"]);
  });

  it("writes oʻ, gʻ and ʼ whatever quote was typed, and keeps numbers and links", () => {
    const text = petitionText({ ...full, request: "ma'lumotni o‘zgartirishingizni", reason: "to`lov 1 250 000 so'm, https://example.com/a?id=7" });
    expect(text).toContain("Maʼlumotni oʻzgartirishingizni soʻrayman. Sabab: toʻlov 1 250 000 soʻm, https://example.com/a?id=7.");
  });

  it("does not repeat the verb or the full stop, and keeps the sentence on one line", () => {
    const text = petitionText({ ...full, request: "3 kun ta'til berishingizni\nso'rayman.", reason: "oilaviy sharoit." });
    expect(text).toContain("3 kun taʼtil berishingizni soʻrayman. Sabab: oilaviy sharoit.\n");
    expect(petitionText({ ...full, request: "So'rayman" })).toContain("[nimani] soʻrayman.");
  });
});
