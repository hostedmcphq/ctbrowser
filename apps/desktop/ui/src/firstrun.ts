// What Start browsing on the first run page does (P4 Task 12), apart from the page so node tests
// can run it: each step is one of the app's calls, given by screens/welcome.ts.

export interface FirstRunSteps {
  /** Saves the search engine. */
  engine(): Promise<unknown>;
  /** Saves the blocking level. */
  preset(): Promise<unknown>;
  /** Builds the engine from the level's lists. */
  rebuild(): Promise<void>;
  /** Downloads the level's lists that never came; not waited for. */
  update(): void;
  /** Marks the first run done and shows the new tab page. */
  finish(): Promise<void>;
}

/** Runs Start: `levelChanged` when the chosen level is not the saved one. */
export async function startBrowsing(levelChanged: boolean, steps: FirstRunSteps): Promise<void> {
  await steps.engine();
  if (levelChanged) {
    await steps.preset();
    // Before any of the level's lists has downloaded (a first run offline, or Start pressed before
    // the first download ends) the core cannot build the engine from them. The blocking running
    // now stays; the update builds the engine again when the lists come.
    await steps.rebuild().catch(() => undefined);
    steps.update();
  }
  await steps.finish();
}
