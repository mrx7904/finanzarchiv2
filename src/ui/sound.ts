// Two short sounds for Prüfen, made on the spot by the webview, so no file is loaded: the thud of the stamp and two
// notes when nothing waits any more. Off until the owner turns them on in Einstellungen › Darstellung, and kept on the
// computer.
import { readFlag, write } from "./layout";

const KEY = "sounds";

export function soundsOn(): boolean {
  return readFlag(KEY, false);
}

export function setSounds(on: boolean): void {
  write(KEY, on ? true : null);
}

let context: AudioContext | null = null;

/** The one audio context, or null while the sounds are off or the machine has none. */
function audio(): AudioContext | null {
  if (!soundsOn() || typeof AudioContext === "undefined") return null;
  context ??= new AudioContext();
  // A context made before the first click waits until it is woken.
  if (context.state === "suspended") void context.resume();
  return context;
}

type Tone = { from: number; to: number; at: number; seconds: number; loudness: number };

/** A sine that glides from one pitch (Hz) to another and dies away. */
function tone(out: AudioContext, { from, to, at, seconds, loudness }: Tone): void {
  const start = out.currentTime + at;
  const pitch = out.createOscillator();
  const volume = out.createGain();
  pitch.frequency.setValueAtTime(from, start);
  pitch.frequency.exponentialRampToValueAtTime(to, start + seconds);
  volume.gain.setValueAtTime(loudness, start);
  volume.gain.exponentialRampToValueAtTime(0.0001, start + seconds);
  pitch.connect(volume).connect(out.destination);
  pitch.start(start);
  pitch.stop(start + seconds);
}

const TAP_SECONDS = 0.04;
const TAP_LOWPASS_HZ = 1800;

/** The tap of rubber on paper: a breath of noise with its highs cut. */
function tap(out: AudioContext): void {
  const noise = out.createBuffer(1, Math.ceil(out.sampleRate * TAP_SECONDS), out.sampleRate);
  const samples = noise.getChannelData(0);
  for (let at = 0; at < samples.length; at += 1) samples[at] = (Math.random() * 2 - 1) * (1 - at / samples.length);
  const source = out.createBufferSource();
  const soft = out.createBiquadFilter();
  const volume = out.createGain();
  source.buffer = noise;
  soft.type = "lowpass";
  soft.frequency.value = TAP_LOWPASS_HZ;
  volume.gain.value = 0.18;
  source.connect(soft).connect(volume).connect(out.destination);
  source.start();
}

export function playStamp(): void {
  const out = audio();
  if (!out) return;
  tap(out);
  tone(out, { from: 150, to: 48, at: 0, seconds: 0.13, loudness: 0.4 });
}

export function playFinished(): void {
  const out = audio();
  if (!out) return;
  tone(out, { from: 523, to: 523, at: 0.12, seconds: 0.5, loudness: 0.12 });
  tone(out, { from: 784, to: 784, at: 0.24, seconds: 0.8, loudness: 0.12 });
}
