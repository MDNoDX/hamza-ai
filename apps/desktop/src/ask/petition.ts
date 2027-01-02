/**
 * A formal Uzbek request ("ariza") from a fixed text and the owner's own words. No model writes any
 * of it, and nothing is guessed: what the owner leaves empty stays visible in square brackets.
 */
export const PETITION_FIELDS = ["to", "role", "name", "request", "reason", "date"] as const;
export type PetitionField = (typeof PETITION_FIELDS)[number];
export type PetitionValues = Record<PetitionField, string>;

/** The letter is Uzbek in every interface language, so these are not translated. */
const EMPTY: Record<Exclude<PetitionField, "role">, string> = {
  to: "[kimga]",
  name: "[ism-familiya]",
  request: "[nimani]",
  reason: "[sabab]",
  date: "[sana]",
};

/** One line, with the Uzbek letters oʻ, gʻ and ʼ for the quotes people type instead. */
function tidy(text: string): string {
  return text
    .replace(/\s+/gu, " ")
    .trim()
    .replace(/([oOgG])['‘’`´ʼ]/gu, "$1ʻ")
    .replace(/(\p{L})['‘’`´](?=\p{L})/gu, "$1ʼ");
}

const withoutStop = (text: string) => text.replace(/[\s.]+$/u, "");

export function petitionText(values: PetitionValues): string {
  const or = (field: keyof typeof EMPTY, text: string) => text || EMPTY[field];
  const name = or("name", withoutStop(tidy(values.name)));
  const role = tidy(values.role);
  // The sentence already ends with the verb; an owner who typed it too does not get it twice.
  const request = or("request", withoutStop(withoutStop(tidy(values.request)).replace(/(^|\s)soʻrayman$/iu, "")));
  return [
    or("to", tidy(values.to)),
    `${role ? `${role} ` : ""}${name}dan`,
    "",
    "Ariza",
    "",
    `${request.charAt(0).toUpperCase()}${request.slice(1)} soʻrayman. Sabab: ${or("reason", withoutStop(tidy(values.reason)))}.`,
    "",
    or("date", tidy(values.date)),
    `${name} ____________`,
  ].join("\n");
}

/** Fields that still show as square brackets. */
export const missingFields = (values: PetitionValues): PetitionField[] =>
  PETITION_FIELDS.filter((f) => f !== "role" && !values[f].trim());
