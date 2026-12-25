import { expect, test } from "vitest";
import { onboardingCopy, resolveUiLocale } from "../src/core/uiLocale";
import { speechLocale } from "../src/ui/voice";
import { modeInfo } from "../src/ui/modes";
test("Mongolian UI, controls and dictation",()=>{
  expect(resolveUiLocale("mn")).toBe("mn");
  expect(onboardingCopy("mn").starters[0]).toContain("Тооны машин");
  expect(onboardingCopy("en").back).toBe("Back");
  expect(speechLocale("mn","en-US")).toBe("mn-MN");
  expect(modeInfo("act",true).run).toBe("Гүйцэтгэх");
});