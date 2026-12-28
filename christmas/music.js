// We Wish You a Merry Christmas, in 3/4. Each column is an eighth note.
// Lowercase notes are one octave higher. A dash sustains the previous note.
const melody = { G: 67, A: 69, B: 71, c: 72, d: 74, e: 76, f: 77, g: 79 };
const C = [48, 55, 60, 64], F = [41, 53, 57, 60], G7 = [43, 53, 59, 62];
const D7 = [50, 57, 60, 66], E7 = [40, 52, 56, 62], Am = [45, 52, 60, 64];
const bars = [
  [C, 'c-cdcB'], [F, 'A-A-A-'], [D7, 'd-dedc'], [G7, 'B-G-G-'],
  [E7, 'e-efed'], [Am, 'c-A-GG'], [G7, 'A-d-B-'], [C, 'c---G-'],
  [C, 'c-c-c-'], [G7, 'B---B-'], [F, 'c-B-A-'], [G7, 'G---G-'],
  [C, 'e-d-c-'], [C, 'g-G-GG'], [G7, 'A-d-B-'], [C, 'c---G-'],
];

// Render once into a seamless loop so timer throttling can't disturb the beat.
function playLoop(context) {
  const rate = 22050;
  const step = Math.round(rate * 30 / 124);
  const buffer = context.createBuffer(1, bars.length * 6 * step, rate);
  const samples = buffer.getChannelData(0);

  const decay = Math.exp(-1 / (rate * 0.42));
  function note(start, pitch, length, volume, lead = false) {
    const increment = 440 * 2 ** ((pitch - 69) / 12) / rate;
    const end = Math.floor(length * step * 0.94);
    let phase = 0;
    for (let i = 0; i < end; i++) {
      const triangle = 1 - 4 * Math.abs(phase - 0.5);
      const wave = lead ? Math.max(-1, Math.min(1, triangle * 3)) : triangle;
      const envelope = Math.min(1, i / 150, (end - i) / 700);
      samples[start * step + i] += volume * envelope * wave;
      volume *= decay;
      phase += increment;
      if (phase >= 1) phase -= 1;
    }
  }

  bars.forEach(([[bass, low, mid, high], phrase], bar) => {
    const start = bar * 6;
    note(start, bass, 4, 0.10);
    [low, mid, high, mid].forEach((pitch, i) => note(start + 2 + i, pitch, 1, 0.044));
    for (let i = 0; i < phrase.length;) {
      let next = i + 1;
      while (phrase[next] === '-') next++;
      note(start + i, melody[phrase[i]], next - i, 0.085, true);
      i = next;
    }
  });

  const source = context.createBufferSource();
  source.buffer = buffer;
  source.loop = true;
  source.connect(context.destination);
  source.start(0, buffer.duration - 2 * step / rate); // Start on the pickup.
}

let audio;
let playing = false;

function syncPlayback() {
  if (audio) return playing && !document.hidden ? audio.resume() : audio.suspend();
}

document.addEventListener('visibilitychange', () => {
  const result = syncPlayback();
  if (result && typeof result.catch === 'function') result.catch(() => {});
});

export async function setMusic(enabled) {
  if (enabled && !audio) {
    audio = new AudioContext();
    playLoop(audio);
  }
  const prev = playing;
  playing = enabled;
  try {
    await syncPlayback();
  } catch (err) {
    playing = prev;
    throw err;
  }
}
