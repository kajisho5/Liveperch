// The two sounds of issue #14, made here with the Web Audio API: no sound file, so no licence
// to check. "Look at this": two low tones. "Right now": three high tones. When to play is the
// core's (Monitor::chime); whether to play is the person's setting, checked by the app.
import type { Level } from "./types";

let context: AudioContext | null = null;

function audio(): AudioContext {
  context ??= new AudioContext();
  return context;
}

/** A system may hold sound back until the window has been clicked once. Any click lets it go. */
export function wakeSoundOnClick() {
  window.addEventListener("pointerdown", () => void audio().resume(), { capture: true });
}


const TONES: Record<Level, { hz: number; count: number; on: number; gap: number }> = {
  look_at_this: { hz: 440, count: 2, on: 0.18, gap: 0.12 },
  right_now: { hz: 880, count: 3, on: 0.14, gap: 0.09 },
};

/**
 * Plays the tones of `level`. Returns false, playing nothing, while the system holds the sound
 * back (the window has not been clicked since Liveperch started); a click lets it go.
 */
export function chime(level: Level): boolean {
  const ctx = audio();
  if (ctx.state !== "running") {
    void ctx.resume();
    return false;
  }
  const { hz, count, on, gap } = TONES[level];
  let t = ctx.currentTime + 0.02;
  for (let i = 0; i < count; i++) {
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = hz;
    // Short ramps in and out, so the tone starts and stops without a click.
    gain.gain.setValueAtTime(0, t);
    gain.gain.linearRampToValueAtTime(0.2, t + 0.01);
    gain.gain.setValueAtTime(0.2, t + on - 0.02);
    gain.gain.linearRampToValueAtTime(0, t + on);
    osc.connect(gain).connect(ctx.destination);
    osc.start(t);
    osc.stop(t + on);
    t += on + gap;
  }
  return true;
}
