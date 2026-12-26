import assert from "node:assert/strict";
import { buildCorrection } from "../src/lib/correction.ts";

const first = buildCorrection([], " ТОНИ   мишин! ", "тооны машин нээ");
assert.equal(first.trigger, "тони мишин");
assert.equal(first.action_command, "тооны машин нээ");
const edit = buildCorrection([first], "тони мишин.", "calculator");
assert.equal(edit.id, first.id);
assert.equal(edit.action_command, "calculator");
assert.throws(() => buildCorrection([], "  ", "нээ"));
assert.throws(() => buildCorrection([], "үг", "ҮГ!"));
assert.throws(() => buildCorrection([], "a".repeat(161), "нээ"));
