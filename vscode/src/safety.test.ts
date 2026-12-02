import assert from "node:assert/strict";
import test from "node:test";
import { applySafetyFlags, isGitSafetyFailure } from "./safety";

test("normal IDE applies use the clean-git gate", () => {
  assert.deepEqual(applySafetyFlags(true), ["--auto-yes"]);
  assert.deepEqual(applySafetyFlags(true, true), ["--force"]);
  assert.deepEqual(applySafetyFlags(false), []);
});

test("git safety failures are recognized for an explicit force retry", () => {
  assert.equal(
    isGitSafetyFailure("Aborting to prevent mixing uncommitted work with iconwire changes"),
    true,
  );
  assert.equal(isGitSafetyFailure("network unavailable"), false);
});
