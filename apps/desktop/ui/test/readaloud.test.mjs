// readaloud.ts: read aloud in simplified view (docs/superpowers/specs/2026-12-19-five-features-design.md §1).
import { test } from "node:test";
import assert from "node:assert/strict";

const { ReadAloud, nextSpeed, speedLabel } = await import("../dist/readaloud.js");

/** speechSynthesis as the chrome sees it: queued utterances, cancel empties the queue. */
function fakeSynth(voices = 1) {
  const synth = {
    queue: [],
    cancels: 0,
    speak(u) { this.queue.push(u); },
    cancel() { this.cancels++; this.queue = []; },
    getVoices() { return Array.from({ length: voices }, () => ({})); },
  };
  return synth;
}
const make = (text) => ({ text, lang: "", rate: 1, onstart: null, onend: null });

test("speeds_cycle_one_then_one_and_a_half_then_three_quarters", () => {
  assert.equal(nextSpeed(1), 1.5);
  assert.equal(nextSpeed(1.5), 0.75);
  assert.equal(nextSpeed(0.75), 1);
  assert.deepEqual([1, 1.5, 0.75].map(speedLabel), ["1×", "1.5×", "0.75×"]);
});

test("play_queues_every_chunk_in_the_article_language_at_the_speed", () => {
  const synth = fakeSynth();
  const r = new ReadAloud(synth, make, () => {});
  r.load(["Title", "One.", "Two."], "id");
  r.cycleSpeed();
  r.play();
  assert.equal(r.speaking, true);
  assert.deepEqual(synth.queue.map((u) => u.text), ["Title", "One.", "Two."]);
  assert.ok(synth.queue.every((u) => u.lang === "id" && u.rate === 1.5));
});

test("pause_then_play_starts_again_at_the_chunk_that_was_speaking", () => {
  const synth = fakeSynth();
  const r = new ReadAloud(synth, make, () => {});
  r.load(["Title", "One.", "Two."], "en");
  r.play();
  synth.queue[0].onend();
  synth.queue[1].onstart();
  r.pause();
  assert.equal(r.speaking, false);
  r.play();
  assert.deepEqual(synth.queue.map((u) => u.text), ["One.", "Two."]);
});

test("stop_goes_back_to_the_start_and_late_events_change_nothing", () => {
  const synth = fakeSynth();
  let changes = 0;
  const r = new ReadAloud(synth, make, () => changes++);
  r.load(["Title", "One."], "en");
  r.play();
  const old = synth.queue[1];
  r.stop();
  old.onstart();
  r.play();
  assert.deepEqual(synth.queue.map((u) => u.text), ["Title", "One."]);
  assert.ok(changes >= 3);
});

test("the_last_chunk_ending_stops_speaking", () => {
  const synth = fakeSynth();
  const r = new ReadAloud(synth, make, () => {});
  r.load(["Only."], "en");
  r.play();
  synth.queue[0].onend();
  assert.equal(r.speaking, false);
});

test("no_voices_or_no_api_means_no_control", () => {
  assert.equal(new ReadAloud(fakeSynth(0), make, () => {}).available, false);
  assert.equal(new ReadAloud(null, make, () => {}).available, false);
  assert.equal(new ReadAloud(fakeSynth(2), make, () => {}).available, true);
});
