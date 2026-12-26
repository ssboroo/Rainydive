import type { CustomPhrase } from "./types";

function key(text: string): string {
  return text.toLowerCase().replace(/ё/g, "е").replace(/\s+/g, " ").trim().replace(/[.,!?… ]+$/u, "");
}

export function buildCorrection(phrases: CustomPhrase[], heard: string, action: string): CustomPhrase {
  const trigger = key(heard);
  if (!trigger || trigger.length > 160 || !key(action) || key(action) === trigger) {
    throw new Error("Богино хэллэг болон түүнээс ялгаатай зөв команд оруулна уу.");
  }
  const existing = phrases.find(p => p.id.startsWith("heard-") && key(p.trigger) === trigger);
  return {
    id: existing?.id ?? "heard-" + crypto.randomUUID(),
    trigger,
    name: "Ярианы засвар",
    action_command: action.trim(),
    enabled: true,
  };
}
