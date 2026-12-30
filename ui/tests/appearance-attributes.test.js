import test from "node:test";
import assert from "node:assert/strict";
import { orderedAttributes, physicalFacts, reusableAttributes } from "../profile-traits.js";

test("appearance preserves mixed order and appends populated legacy fields", () => {
  const custom = { name: "Posture", value: "Upright" };
  const profile = { age: "30", height: "170 cm", build: "Slim", outfit: "Coat",
    appearance_attributes: ["build", custom, "age", "age", "face", "stale", { name: "Empty", value: " " }] };
  assert.deepEqual(orderedAttributes(profile), ["build", custom, "age", "height"]);
  assert.deepEqual(physicalFacts(profile, {}).map(f => f.value), ["Slim", "Upright", "30", "170 cm", "Coat"]);
  assert.equal(physicalFacts(profile, {})[1].label, "Posture");
  assert.deepEqual(orderedAttributes({ height: "170 cm", age: "30" }), ["age", "height"]);
});

test("custom choices follow saved usage and disappear with their last owner", () => {
  const posture = { name: "Posture", value: "Upright" };
  const elias = { appearance_attributes: ["age", posture] };
  const june = { appearance_attributes: [{ name: " posture ", value: "Relaxed" }] };
  const profiles = [elias, june, {}];
  const choices = (order = []) => reusableAttributes(profiles, order, {});
  assert.deepEqual(choices(), [{ name: "Posture", values: new Set(["Upright", "Relaxed"]) }]);
  assert.deepEqual(choices([posture]), []);
  june.appearance_attributes = [];
  assert.deepEqual(choices(), [{ name: "Posture", values: new Set(["Upright"]) }]);
  profiles.shift();
  assert.deepEqual(choices(), []);
});
