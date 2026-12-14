// Voice search (P4 Task 16; macOS, on-device, src-tauri/src/voice.rs): the mic in the omnibox, on
// the new tab page and as the toolbar button. What is heard goes into the omnibox; Enter stays the
// person's.
import { call } from "./ipc.js";

/** The omnibox's text once `heard` arrives: what was heard replaces the typed text; nothing heard keeps it. */
export function voiceText(current: string, heard: string): string {
  return heard.trim() ? heard : current;
}

let available: Promise<boolean> | null = null;

/** Whether voice search works here, asked once. */
export function voiceAvailable(): Promise<boolean> {
  available ??= call<boolean>("voice_available").catch(() => false);
  return available;
}

let listening = false;

/** The `voice` events keep this in step: listening until one says done. */
export function setListening(on: boolean): void {
  listening = on;
}

/** The mic: starts listening, or stops it. */
export function toggleVoice(): void {
  void call(listening ? "voice_stop" : "voice_start").catch(() => setListening(false));
}
