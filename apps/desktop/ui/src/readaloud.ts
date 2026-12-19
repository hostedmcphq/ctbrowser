// Read aloud in simplified view (Android ReadAloud, docs/superpowers/specs/2026-12-19-five-features-design.md §1):
// the system voices through the chrome's speechSynthesis read the core's chunks (`reader_speech`).

/** 1×, then 1.5×, then 0.75× (Android's order). */
export const SPEEDS = [1, 1.5, 0.75];

export function speedLabel(speed: number): string {
  return speed === 1 ? "1×" : speed === 1.5 ? "1.5×" : "0.75×";
}

export function nextSpeed(speed: number): number {
  const i = SPEEDS.indexOf(speed);
  return SPEEDS[(i + 1) % SPEEDS.length];
}

/** The part of `speechSynthesis` this uses. */
export interface Synth {
  speak(utterance: Utterance): void;
  cancel(): void;
  getVoices(): unknown[];
}

/** The part of `SpeechSynthesisUtterance` this uses. */
export interface Utterance {
  lang: string;
  rate: number;
  onstart: (() => void) | null;
  onend: (() => void) | null;
  onerror: ((event: { error?: string }) => void) | null;
}

export class ReadAloud {
  speaking = false;
  speed = 1;
  private chunks: string[] = [];
  private lang = "";
  /** The chunk speaking now, where the next play starts after a pause. */
  private index = 0;
  /** Each play's number: events of utterances a cancel took back count for nothing. */
  private run = 0;

  constructor(
    private readonly synth: Synth | null,
    private readonly make: (text: string) => Utterance,
    private readonly onChange: () => void,
  ) {}

  /** The chrome has the API and a voice. */
  get available(): boolean {
    return !!this.synth && this.synth.getVoices().length > 0;
  }

  get count(): number {
    return this.chunks.length;
  }

  /** The chunks to read, title first. */
  load(chunks: string[], lang: string): void {
    this.stop();
    this.chunks = chunks;
    this.lang = lang;
  }

  toggle(): void {
    if (this.speaking) this.pause();
    else this.play();
  }

  play(): void {
    if (!this.synth || this.chunks.length === 0) return;
    if (this.index >= this.chunks.length) this.index = 0;
    // The new number first: an engine may end the cancelled utterances before cancel returns.
    const run = ++this.run;
    this.synth.cancel();
    for (let i = this.index; i < this.chunks.length; i++) {
      const u = this.make(this.chunks[i]);
      u.lang = this.lang;
      u.rate = this.speed;
      u.onstart = () => {
        if (run === this.run) this.index = i;
      };
      u.onend = () => {
        if (run !== this.run) return;
        this.index = i + 1;
        if (this.index >= this.chunks.length) this.stop();
      };
      // A voice that fails stops the reading; the next play starts at the chunk that failed.
      u.onerror = () => {
        if (run !== this.run) return;
        this.pause();
      };
      this.synth.speak(u);
    }
    this.speaking = true;
    this.onChange();
  }

  /** Stops where it is; the next play starts again at the chunk that was speaking. */
  pause(): void {
    if (!this.speaking) return;
    this.run++;
    this.speaking = false;
    this.synth?.cancel();
    this.onChange();
  }

  /** Back to the start. */
  stop(): void {
    const was = this.speaking;
    this.run++;
    this.speaking = false;
    this.index = 0;
    if (was) this.synth?.cancel();
    if (was) this.onChange();
  }

  cycleSpeed(): void {
    this.speed = nextSpeed(this.speed);
    if (this.speaking) this.play();
    else this.onChange();
  }
}
