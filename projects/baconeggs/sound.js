// Sound is opt-in on every visit. Only the three fader positions persist.
const levels = ['music', 'camp', 'action'];
const files = ['night', 'fire', 'skillet', 'moments', 'firewood'];

// One-second cells in moments.mp3, in the bit order of Rust's sound module.
// Launch, pan, catch, bite, gulp, egg, bacon, boot, kick, stone, paws, tug,
// flare, landing. The last four cells alternate with their first takes.
// Firewood uses 1.5-second cells in its own file, starting at cue bit 16.
// Sleeve, charcoal, wood, embers, ignition, sigh and a second sleeve rustle.
const FIREWOOD = 16;
const alternate = { 7: 14, 5: 15, 3: 16, 10: 17, [FIREWOOD]: 6 };

// These are cue bits, separate from the alternate takes in moments.mp3.
const PUFF = 14, PULSE = 15;

// Soft air through two low-pass filters, or a tiny glassy ping with an airy attack.
function replySound(context, puff) {
  const rate = context.sampleRate;
  const buffer = context.createBuffer(1, Math.round(rate * 0.8), rate);
  const samples = buffer.getChannelData(0);
  let air = 0, breath = 0;
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate;
    const cutoff = puff ? 0.045 + 0.18 * Math.exp(-10 * t) : 0.45;
    air += (Math.random() * 2 - 1 - air) * cutoff;
    breath += (air - breath) * cutoff;
    if (puff) {
      samples[i] = 0.42 * breath * (1 - Math.exp(-32 * t)) * Math.exp(-6.5 * t);
    } else {
      const phase = 2 * Math.PI * (1390 * t + 2.8 * Math.exp(-96 * t));
      const glint = Math.sin(phase) + 0.25 * Math.sin(2.33 * phase) * Math.exp(-16 * t);
      samples[i] = 0.024 * (glint + 0.6 * breath) * (1 - Math.exp(-150 * t)) * Math.exp(-8 * t);
    }
  }
  return buffer;
}

function bus(context, output, volume) {
  const node = context.createGain();
  node.gain.value = volume;
  node.connect(output);
  return node;
}

function fade(node, volume, seconds) {
  const now = node.context.currentTime;
  node.gain.cancelScheduledValues(now);
  node.gain.setTargetAtTime(volume, now, seconds);
}

function createMixer() {
  const context = new AudioContext({ sampleRate: 32000 });
  const master = bus(context, context.destination, 0);
  const channels = Object.fromEntries(levels.map(id => [id, bus(context, master, 0)]));
  const skillet = bus(context, channels.camp, 0);
  const outputs = { night: channels.music, fire: channels.camp, skillet };
  const loading = new Map();
  const previous = new Map();
  const voices = new Set();
  const reply = {};
  const effects = {};
  let heat, sleep, active;

  async function load(name) {
    const response = await fetch(new URL('./audio/' + name + '.mp3?v=1', import.meta.url));
    if (!response.ok) throw Error(name + ' ' + response.status);
    const buffer = await context.decodeAudioData(await response.arrayBuffer());
    if (name === 'moments' || name === 'firewood') {
      effects[name] = buffer;
      return;
    }
    // The loops are crossfaded in the files. The audio clock keeps running
    // in a background tab, independently of the paused animation.
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.loop = true;
    const output = bus(context, outputs[name], 0);
    source.connect(output);
    source.start();
    fade(output, 1, 0.55);
  }

  function play(index) {
    const soft = index === PUFF || index === PULSE;
    const wood = index >= FIREWOOD;
    const buffer = soft ? (reply[index] ??= replySound(context, index === PUFF))
                        : wood ? effects.firewood : effects.moments;
    if (!buffer) return;
    const last = previous.get(index);
    // Multiple sparks or paws can land in very quick succession.
    if (last && context.currentTime - last.time < 0.12) return;
    const first = wood ? index - FIREWOOD : index;
    const slot = last?.slot === first ? alternate[index] ?? first : first;
    previous.set(index, { slot, time: context.currentTime });
    const source = context.createBufferSource();
    source.buffer = buffer;
    if (!soft) source.playbackRate.value = 0.94 + Math.random() * 0.12;
    source.connect(channels.action);
    voices.add(source);
    source.onended = () => voices.delete(source);
    if (soft) source.start();
    else if (wood) source.start(0, 1.5 * slot, 1.46);
    else source.start(0, slot, 0.96);
  }

  return {
    async start() {
      clearTimeout(sleep);
      active = true;
      await context.resume();
      if (!active) return 0;
      fade(master, 0.85, 0.15);
      // Load in parallel. A missing clip leaves the others usable, and
      // toggling sound back on retries only the failed requests.
      for (const name of files) {
        if (!loading.has(name)) loading.set(name, load(name).catch(error => {
          loading.delete(name);
          throw error;
        }));
      }
      const results = await Promise.allSettled(loading.values());
      return results.filter(result => result.status === 'fulfilled').length;
    },
    stop() {
      active = false;
      fade(master, 0, 0.023);
      // Only the continuous beds should resume after a long mute.
      for (const voice of voices) voice.stop(context.currentTime + 0.14);
      sleep = setTimeout(() => context.suspend(), 180);
    },
    setLevel(id, value) { fade(channels[id], value / 100, 0.025); },
    frame(cues, contact) {
      if (heat !== contact) {
        heat = contact;
        fade(skillet, 0.78 * heat, 0.06);
      }
      if (!cues || context.state !== 'running') return;
      for (let bit = 0; cues; bit++, cues >>>= 1) {
        if (cues & 1) play(bit);
      }
    },
  };
}

export function setupSound() {
  const panel = document.getElementById('sound');
  const toggle = document.getElementById('listen');
  const settings = document.getElementById('settings');
  const mix = document.getElementById('mix');
  const notice = document.getElementById('notice');
  let mixer, enabled = false, attempt = 0;

  function expand(open) {
    mix.hidden = !open;
    settings.setAttribute('aria-expanded', open);
  }

  function switchSound(on) {
    enabled = on;
    toggle.setAttribute('aria-pressed', on);
    toggle.title = on ? 'Mute sound' : 'Turn sound on';
    settings.hidden = !on;
    notice.textContent = '';
    if (!on) {
      expand(false);
      mixer?.stop();
    }
  }

  for (const id of levels) {
    const slider = document.getElementById(id);
    const key = 'hearth.volume.' + id;
    try { slider.value = localStorage.getItem(key) ?? slider.value; } catch {}
    slider.addEventListener('input', () => {
      mixer.setLevel(id, slider.valueAsNumber);
      try { localStorage.setItem(key, slider.value); } catch {}
    });
  }

  toggle.addEventListener('click', async () => {
    const request = ++attempt;
    if (enabled) return switchSound(false);
    try {
      mixer ??= createMixer();
      for (const id of levels) mixer.setLevel(id, document.getElementById(id).valueAsNumber);
      switchSound(true);
      const ready = await mixer.start();
      if (request !== attempt) return;
      if (!ready) throw Error('No sound files loaded');
      if (ready < files.length) notice.textContent = 'Some sounds are unavailable.';
    } catch (error) {
      if (request !== attempt) return;
      switchSound(false);
      notice.textContent = 'Sound unavailable. Tap to retry.';
      console.warn('Sound unavailable.', error);
    }
  });
  settings.addEventListener('click', () => expand(mix.hidden));
  document.addEventListener('pointerdown', event => {
    if (!mix.hidden && !panel.contains(event.target)) expand(false);
  });
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && !mix.hidden) {
      expand(false);
      settings.focus();
    }
  });
  panel.hidden = false;
  return (cues, contact) => {
    if (enabled) mixer.frame(cues, contact);
  };
}
