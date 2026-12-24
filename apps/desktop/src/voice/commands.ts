/**
 * Short spoken commands of a live conversation, understood on this Mac without a model. Only a
 * turn that is nothing but the command counts, so "musiqani toʻxtat" still reaches HAMZA.
 */
export type SpokenCommand = "stop" | "end";

const STOP = new Set([
  "to'xta", "to'xtang", "to'xtat", "toxta", "bo'ldi", "boldi", "yetar", "yetarli", "jim", "jim bo'l", "bas", "stop", "enough", "be quiet", "стоп", "хватит",
]);
const END = new Set([
  "suhbatni tugat", "suhbatni tugatamiz", "suhbatni yakunla", "suhbat tugadi", "end the conversation", "end conversation",
]);

export function spokenCommand(text: string): SpokenCommand | null {
  const said = text
    .toLowerCase()
    .replace(/[\u02bb\u02bc\u2018\u2019`]/g, "'")
    .replace(/[^\p{L}\p{N}' ]+/gu, " ")
    .split(" ")
    .filter((w) => w !== "" && w !== "hamza");
  const phrase = said.join(" ");
  if (END.has(phrase)) return "end";
  // Said twice or more: "toʻxta, toʻxta".
  if (STOP.has(phrase) || (said.length > 0 && said.length <= 4 && said.every((w) => STOP.has(w)))) return "stop";
  return null;
}
