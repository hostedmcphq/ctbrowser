// firstrun.ts: what Start browsing on the first run page does, in order.
import { test } from "node:test";
import assert from "node:assert/strict";

const { startBrowsing } = await import("../dist/firstrun.js");

function steps(rebuild) {
  const done = [];
  return {
    done,
    steps: {
      engine: async () => void done.push("engine"),
      preset: async () => void done.push("preset"),
      rebuild: async () => {
        done.push("rebuild");
        await rebuild();
      },
      update: () => void done.push("update"),
      finish: async () => void done.push("finish"),
    },
  };
}

test("a_new_level_saves_rebuilds_and_downloads_its_lists", async () => {
  const run = steps(async () => {});
  await startBrowsing(true, run.steps);
  assert.deepEqual(run.done, ["engine", "preset", "rebuild", "update", "finish"]);
});

test("the_same_level_only_saves_the_engine", async () => {
  const run = steps(async () => {});
  await startBrowsing(false, run.steps);
  assert.deepEqual(run.done, ["engine", "finish"]);
});

// Before any list of the level has downloaded (a first run offline, or Start pressed before the
// first download ends) the core cannot build the engine; Start must still download and finish.
test("start_goes_on_when_no_list_has_downloaded_yet", async () => {
  const run = steps(async () => {
    throw new Error("engine: no list downloaded yet");
  });
  await startBrowsing(true, run.steps);
  assert.deepEqual(run.done, ["engine", "preset", "rebuild", "update", "finish"]);
});
