// Reads the WAV files sj writes (PCM 16/24/32-bit or 32-bit float, plain or WAVE_FORMAT_EXTENSIBLE) and makes a
// small mono 16-bit preview for the panel's audio element, so a 3-minute song crosses IPC as about 8 MB, not 50.

export interface Pcm { rate: number; channels: number; frames: number; samples: Float32Array[] }

export function readWav(bytes: Uint8Array): Pcm {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (at: number) => String.fromCharCode(...bytes.subarray(at, at + 4));
  if (bytes.length < 12 || tag(0) !== "RIFF" || tag(8) !== "WAVE") throw new Error("Not a WAV file");
  let format = 0, channels = 0, rate = 0, bits = 0;
  let data: Uint8Array | undefined;
  for (let at = 12; at + 8 <= bytes.length;) {
    const id = tag(at);
    const size = view.getUint32(at + 4, true);
    const body = at + 8;
    if (id === "fmt ") {
      format = view.getUint16(body, true);
      channels = view.getUint16(body + 2, true);
      rate = view.getUint32(body + 4, true);
      bits = view.getUint16(body + 14, true);
      if (format === 0xfffe && size >= 26) format = view.getUint16(body + 24, true);
    } else if (id === "data") {
      data = bytes.subarray(body, Math.min(bytes.length, body + size));
    }
    at = body + size + (size & 1);
  }
  if (!data || !channels || !rate) throw new Error("WAV file has no audio");
  if (!(format === 1 && [16, 24, 32].includes(bits)) && !(format === 3 && bits === 32)) throw new Error(`Unsupported WAV format ${format}/${bits}`);
  const width = bits / 8;
  const frames = Math.floor(data.length / (width * channels));
  const samples = Array.from({ length: channels }, () => new Float32Array(frames));
  const dv = new DataView(data.buffer, data.byteOffset, data.byteLength);
  for (let f = 0; f < frames; f++) {
    for (let c = 0; c < channels; c++) {
      const at = (f * channels + c) * width;
      let v: number;
      if (format === 3) v = dv.getFloat32(at, true);
      else if (bits === 16) v = dv.getInt16(at, true) / 32768;
      else if (bits === 24) v = ((dv.getUint8(at) | (dv.getUint8(at + 1) << 8) | (dv.getInt8(at + 2) << 16))) / 8388608;
      else v = dv.getInt32(at, true) / 2147483648;
      samples[c][f] = v;
    }
  }
  return { rate, channels, frames, samples };
}

/** Mono, 16-bit, `rate` Hz (box-filtered then linearly resampled). */
export function previewWav(pcm: Pcm, rate = 22_050): Uint8Array {
  const mono = new Float32Array(pcm.frames);
  for (const channel of pcm.samples) for (let i = 0; i < pcm.frames; i++) mono[i] += channel[i] / pcm.channels;
  const ratio = pcm.rate / rate;
  const out = Math.max(0, Math.floor(pcm.frames / ratio));
  const bytes = new Uint8Array(44 + out * 2);
  const view = new DataView(bytes.buffer);
  const text = (at: number, value: string) => { for (let i = 0; i < 4; i++) bytes[at + i] = value.charCodeAt(i); };
  text(0, "RIFF"); view.setUint32(4, 36 + out * 2, true); text(8, "WAVE");
  text(12, "fmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, rate, true); view.setUint32(28, rate * 2, true); view.setUint16(32, 2, true); view.setUint16(34, 16, true);
  text(36, "data"); view.setUint32(40, out * 2, true);
  const half = Math.max(0, Math.floor(ratio / 2));
  for (let i = 0; i < out; i++) {
    const centre = i * ratio;
    const from = Math.max(0, Math.floor(centre) - half);
    const to = Math.min(pcm.frames - 1, Math.floor(centre) + half);
    let sum = 0;
    for (let j = from; j <= to; j++) sum += mono[j];
    const v = Math.max(-1, Math.min(1, sum / (to - from + 1)));
    view.setInt16(44 + i * 2, Math.round(v * 32767), true);
  }
  return bytes;
}
