// Sound is opt-in on every visit. Only the fader positions persist.
const levels = ['music', 'camp', 'action', 'rainVolume'];
const files = ['night', 'fire', 'skillet', 'moments', 'firewood', 'toast'];

// One-second cells in moments.mp3, in the bit order of Rust's sound module.
// Launch, pan, catch, bite, gulp, egg, bacon, boot, kick, stone, paws, tug,
// flare, landing. The last four cells alternate with their first takes.
// Firewood uses 1.5-second cells in its own file, starting at cue bit 16.
// Sleeve, charcoal, wood, embers, ignition, sigh and a second sleeve rustle.
// Toast uses the same cell width for crackle, crumb, board, knife stroke,
// knife down and lifting the bread, followed by four alternate takes.
const FIREWOOD = 16, TOAST = 22;
const takes = {
  3: [16], 5: [15], 7: [14], 10: [17], [FIREWOOD]: [6],
  [TOAST]: [6], [TOAST + 1]: [7], [TOAST + 3]: [8, 9],
};

// These are cue bits, separate from the alternate takes in moments.mp3.
const PUFF = 14, PULSE = 15, HOOT = 29, RUFFLE = 30, SLAP = 31;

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

// A breathy hoot that falls away in pitch, or three overlapping
// brushes of feathers. Cache each sound at the mixer's sample rate.
function owlSound(context, hoot) {
  const rate = context.sampleRate;
  const buffer = context.createBuffer(1, Math.round(rate * (hoot ? 0.72 : 0.52)), rate);
  const samples = buffer.getChannelData(0);
  const brush = u => u > 0 ? u * Math.exp(1 - u) : 0;
  let air = 0, down = 0, phase = 0;
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate;
    air += 0.28 * (Math.random() * 2 - 1 - air);
    down += 0.06 * (air - down);
    if (hoot) {
      const hz = 380 - 81 * t - 56 * Math.exp(-27 * t) + 3 * Math.sin(37 * t);
      phase += 2 * Math.PI * hz / rate;
      const call = Math.sin(phase) + 0.13 * Math.sin(2 * phase) + 0.35 * down;
      samples[i] = 0.11 * call * (1 - Math.exp(-24 * t)) * Math.exp(-14 * t * t);
    } else {
      const flutter = brush(28 * t) + 0.78 * brush(30 * (t - 0.14)) + 0.5 * brush(36 * (t - 0.25));
      samples[i] = 0.37 * (air - down) * flutter;
    }
  }
  return buffer;
}

// A wet fish meeting something hard: a sharp slap, the thud of its weight and
// a squelch that squeezes shut a moment later.
function slapSound(context) {
  const rate = context.sampleRate;
  const buffer = context.createBuffer(1, Math.round(rate * 0.34), rate);
  const samples = buffer.getChannelData(0);
  let air = 0, low = 0, high = 0, thud = 0;
  for (let i = 0; i < samples.length; i++) {
    const t = i / rate, late = Math.max(0, t - 0.055);
    const noise = Math.random() * 2 - 1;
    air += 0.5 * (noise - air);
    // a resonance sliding down through the squelch
    const hz = 420 + 1500 * Math.exp(-17 * late), f = 2 * Math.sin(Math.PI * hz / rate);
    low += f * high;
    high += f * (noise - low - 0.28 * high);
    thud += 2 * Math.PI * (68 + 130 * Math.exp(-42 * t)) / rate;
    samples[i] = 0.34 * air * Math.exp(-62 * t)
      + 0.3 * Math.sin(thud) * Math.exp(-20 * t) * (1 - Math.exp(-900 * t))
      + 0.1 * high * 26 * late * Math.exp(1 - 26 * late);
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

// The same shower sounds different from under the tarp. Run a second,
// slower part of the rain through a broad canvas resonance as the edge
// comes over the fire. The dry campsite needs no weather downloads.
const weatherFiles = ['rain', 'leaves', 'drips', 'crickets'];
const DROP = 28;

function weatherMix(context, channel, music) {
  const floor = bus(context, channel, 0);
  const roof = bus(context, channel, 0);
  const wind = bus(context, channel, 0);
  const stones = bus(context, channel, 0);
  const crickets = bus(context, channel, 0);
  let drops, dropIndex = 0, lastMix = -1;
  let lastRain = 0, lastWet = 0, lastCover = 0, lastVolume;

  // The audio clock keeps these independent swells going in a hidden tab.
  function bed(buffer, output, period, depth, rate = 1, offset = 0) {
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.loop = true;
    source.playbackRate.value = rate;
    const swell = bus(context, output, 1 - depth);
    const lfo = context.createOscillator();
    lfo.frequency.value = 1 / period;
    lfo.connect(bus(context, swell.gain, depth));
    lfo.start();
    const onset = bus(context, swell, 0);
    source.connect(onset);
    fade(onset, 1, 0.45);
    source.start(0, offset);
  }

  function add(name, buffer) {
    if (name === 'rain') {
      bed(buffer, floor, 57, 0.09);
      const canvas = context.createBiquadFilter();
      canvas.type = 'lowpass';
      canvas.frequency.value = 1180;
      canvas.Q.value = 4;
      canvas.connect(roof);
      bed(buffer, canvas, 23, 0.12, 0.83, 17);
    } else if (name === 'leaves') {
      bed(buffer, wind, 37, 0.38);
    } else if (name === 'drips') {
      drops = buffer;
      bed(buffer, stones, 29, 0.28);
      // Softer, faster taps above accompany the lower wash on the fabric.
      const taps = context.createBiquadFilter();
      taps.type = 'bandpass';
      taps.frequency.value = 780;
      taps.Q.value = 0.8;
      taps.connect(bus(context, roof, 0.42));
      bed(buffer, taps, 17, 0.33, 1.31, 8);
    } else if (name === 'crickets') {
      bed(buffer, crickets, 47, 0.49);
    }
  }

  // The louder leaf and canvas drops belong to their visible impacts.
  function impact() {
    if (!drops) return;
    const offsets = [0.119, 5.057, 10.745, 2.172, 9.376];
    const source = context.createBufferSource();
    source.buffer = drops;
    source.playbackRate.value = 0.76 + Math.random() * 0.24;
    const pan = context.createStereoPanner();
    pan.pan.value = Math.random() * 1.1 - 0.55;
    const amp = bus(context, channel, 0);
    const now = context.currentTime;
    amp.gain.linearRampToValueAtTime(0.36, now + 0.012);
    amp.gain.setTargetAtTime(0, now + 0.17, 0.042);
    source.connect(pan).connect(amp);
    source.start(now, offsets[dropIndex++ % offsets.length], 0.38);
    return source;
  }

  function update(app, volume) {
    const now = context.currentTime;
    if (now - lastMix < 0.125) return false;
    lastMix = now;
    const rain = app.rain_intensity(), wet = app.rain_wetness(), cover = app.rain_cover();
    const audible = volume > 0 && (rain > 0 || wet > 0 || cover > 0);
    if (rain === lastRain && wet === lastWet && cover === lastCover && volume === lastVolume) return audible;
    lastRain = rain;
    lastWet = wet;
    lastCover = cover;
    lastVolume = volume;
    const breeze = Math.sqrt(rain);
    fade(floor, 0.81 * breeze, 0.52);
    fade(roof, 0.73 * cover * breeze, 0.75);
    fade(wind, 0.68 * breeze + 0.14 * wet, 1.2);
    fade(stones, 0.38 * rain + 0.29 * wet, 0.8);
    fade(crickets, 0.34 * wet * Math.max(0, 1 - 4 * rain), 1.7);
    fade(music, 1 - 0.4 * rain * Math.min(1, volume / 55), 1.4);
    return audible;
  }

  return { add, impact, update };
}

function createMixer(app, partial) {
  const context = new AudioContext({ sampleRate: 32000 });
  const master = bus(context, context.destination, 0);
  const channels = Object.fromEntries(levels.map(id => [id, bus(context, master, 0)]));
  const skillet = bus(context, channels.camp, 0);
  const music = bus(context, channels.music, 1);
  const weather = weatherMix(context, channels.rainVolume, music);
  const outputs = { night: music, fire: channels.camp, skillet };
  const loading = new Map();
  const previous = new Map();
  const voices = new Set();
  const synth = {
    [PUFF]: () => replySound(context, true),
    [PULSE]: () => replySound(context, false),
    [HOOT]: () => owlSound(context, true),
    [RUFFLE]: () => owlSound(context, false),
    [SLAP]: () => slapSound(context),
  };
  const effects = {};
  let heat, sleep, active, requestedWeather, rainLevel;

  async function load(name) {
    const response = await fetch(new URL('./audio/' + name + '.mp3?v=1', import.meta.url));
    if (!response.ok) throw Error(name + ' ' + response.status);
    const buffer = await context.decodeAudioData(await response.arrayBuffer());
    if (weatherFiles.includes(name)) return weather.add(name, buffer);
    if (name === 'moments' || name === 'firewood' || name === 'toast') {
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

  // A missing clip leaves the others usable. Unmuting retries only failures.
  async function loadSet(names) {
    for (const name of names) {
      if (!loading.has(name)) loading.set(name, load(name).catch(error => {
        loading.delete(name);
        throw error;
      }));
    }
    const results = await Promise.allSettled(names.map(name => loading.get(name)));
    const count = results.filter(result => result.status === 'fulfilled').length;
    if (active && count < names.length) partial();
    return count;
  }

  function track(source) {
    if (!source) return;
    voices.add(source);
    source.onended = () => voices.delete(source);
  }

  function play(index) {
    if (index === DROP) return track(weather.impact());
    const generate = synth[index];
    const start = index >= TOAST ? TOAST : index >= FIREWOOD ? FIREWOOD : 0;
    const buffer = generate ? (effects[index] ??= generate())
                            : start === TOAST ? effects.toast : start === FIREWOOD ? effects.firewood : effects.moments;
    if (!buffer) return;
    const last = previous.get(index);
    // Multiple sparks or paws can land in very quick succession.
    if (last && context.currentTime - last.time < 0.12) return;
    const first = index - start;
    const options = takes[index];
    const take = ((last?.take ?? -1) + 1) % (1 + (options?.length ?? 0));
    const slot = take ? options[take - 1] : first;
    previous.set(index, { take, time: context.currentTime });
    const source = context.createBufferSource();
    source.buffer = buffer;
    if (index !== PUFF && index !== PULSE) source.playbackRate.value = 0.94 + Math.random() * 0.12;
    source.connect(channels.action);
    track(source);
    if (generate) source.start();
    else if (start) source.start(0, 1.5 * slot, 1.46);
    else source.start(0, slot, 0.96);
  }

  return {
    async start() {
      clearTimeout(sleep);
      active = true;
      await context.resume();
      if (!active) return 0;
      fade(master, 0.85, 0.15);
      requestedWeather = false;
      return loadSet(files);
    },
    stop() {
      active = false;
      fade(master, 0, 0.023);
      // Only the continuous beds should resume after a long mute.
      for (const voice of voices) voice.stop(context.currentTime + 0.14);
      sleep = setTimeout(() => context.suspend(), 180);
    },
    setLevel(id, value) {
      if (id === 'rainVolume') rainLevel = value;
      fade(channels[id], value / 100, 0.025);
    },
    frame(cues, contact) {
      if (weather.update(app, rainLevel) && !requestedWeather) {
        requestedWeather = true;
        loadSet(weatherFiles);
      }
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

export function setupSound(app) {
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
      mixer?.setLevel(id, slider.valueAsNumber);
      try { localStorage.setItem(key, slider.value); } catch {}
    });
  }

  toggle.addEventListener('click', async () => {
    const request = ++attempt;
    if (enabled) return switchSound(false);
    try {
      mixer ??= createMixer(app, () => { notice.textContent = 'Some sounds are unavailable.'; });
      for (const id of levels) mixer.setLevel(id, document.getElementById(id).valueAsNumber);
      switchSound(true);
      const ready = await mixer.start();
      if (request !== attempt) return;
      if (!ready) throw Error('No sound files loaded');
    } catch (error) {
      if (request !== attempt) return;
      switchSound(false);
      notice.textContent = 'Sound unavailable. Tap to retry.';
      console.warn('Sound unavailable.', error);
    }
  });
  settings.addEventListener('click', () => expand(mix.hidden));
  function dismissOutside(event) {
    if (!mix.hidden && !panel.contains(event.target)) expand(false);
  }
  document.addEventListener('pointerdown', dismissOutside);
  document.addEventListener('focusin', dismissOutside);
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
