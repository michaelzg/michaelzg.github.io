import { setMusic } from './music.js';

const canvas = document.querySelector('canvas');
const ctx = canvas.getContext('2d', { alpha: false });
const stage = document.querySelector('main');
const motion = document.querySelector('#motion');
const music = document.querySelector('#music');
const open = document.querySelector('#open');
const note = document.querySelector('#note');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');

async function start() {
  const response = await fetch('card.wasm?v=4');
  if (!response.ok || !ctx) throw new Error('Unable to load the Christmas scene');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  const { memory, blood_alloc, frame, __wasm_call_ctors } = instance.exports;
  __wasm_call_ctors?.();

  const maxWidth = 560;
  const maxHeight = 540;
  const pointer = blood_alloc(maxWidth * maxHeight * 4, 16) >>> 0;
  if (!pointer) throw new Error('Unable to allocate the Christmas scene');

  let pixels;
  let clock = 0;
  let lastTime = performance.now();
  let openedAt = null;
  let timer;
  let paused = reduced.matches;
  const settled = 2400;
  const coverDescription = canvas.getAttribute('aria-label');
  let launchTick = 0;

  function draw() {
    const { width, height } = canvas;
    clearTimeout(timer);
    const now = performance.now();
    if (!paused && !document.hidden) clock += now - lastTime;
    lastTime = now;
    const tick = Math.floor(clock * 12 / 1000) % 1000000;
    const landing = openedAt === null ? 0 : Math.min(settled, 1 + Math.floor(now - openedAt));
    if (openedAt === null) launchTick = tick;
    const center = frame(pointer, width * height, width, height, tick, landing, launchTick);
    if (!pixels || pixels.data.buffer !== memory.buffer) {
      const bytes = new Uint8ClampedArray(memory.buffer, pointer, width * height * 4);
      pixels = new ImageData(bytes, width, height);
    }
    ctx.putImageData(pixels, 0, 0);
    if (center) stage.style.setProperty('--center', 100 * center / height + '%');
    note.hidden = !center;
    if (!paused && !document.hidden) {
      // Use finer steps for the short landing burn and switch travel.
      timer = setTimeout(draw, landing && landing < settled ? 30 : 1000 / 12);
    }
  }

  function resize() {
    if (!stage.clientWidth || !stage.clientHeight) return;
    // Expand the sky and foreground on tall screens, keeping the sprites square.
    const ratio = stage.clientWidth / stage.clientHeight;
    const width = Math.round(216 * ratio + Math.max(0, 1.48 - ratio) * 96);
    canvas.width = Math.min(maxWidth, Math.max(224, width));
    canvas.height = Math.min(maxHeight, Math.max(216, Math.round(canvas.width / ratio)));
    pixels = null;
    stage.style.setProperty('--unit', stage.clientWidth / canvas.width + 'px');
    draw();
  }

  function syncMotion() {
    lastTime = performance.now();
    if (paused && openedAt !== null) openedAt = lastTime - settled;
    motion.classList.toggle('active', !paused);
    const motionLabel = paused ? 'Play animation' : 'Pause animation';
    motion.setAttribute('aria-label', motionLabel);
    motion.title = motionLabel;
    draw();
  }

  function toggleCard() {
    const opened = openedAt === null;
    if (!opened) clock = 0;
    lastTime = performance.now();
    openedAt = opened ? performance.now() - (paused ? settled : 0) : null;
    draw();
    canvas.setAttribute('aria-label', opened
      ? 'Starship lands on a red button, lighting the Christmas tree. The snowman cheers and Santa tumbles headfirst down the chimney.'
      : coverDescription);
    open.setAttribute('aria-expanded', String(opened));
    open.querySelector('span').textContent = opened ? 'Close Card' : 'Open Card';
  }

  resize();
  canvas.hidden = false;
  document.querySelector('#still').hidden = true;
  document.querySelector('#controls').hidden = false;
  open.hidden = false;
  open.addEventListener('click', toggleCard);
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && openedAt !== null) toggleCard();
  });
  motion.addEventListener('click', () => {
    paused = !paused;
    syncMotion();
  });
  reduced.addEventListener('change', () => {
    paused = reduced.matches;
    syncMotion();
  });
  music.addEventListener('click', async () => {
    const enabled = music.classList.toggle('active');
    const musicLabel = enabled ? 'Mute music' : 'Play music';
    music.setAttribute('aria-label', musicLabel);
    music.title = musicLabel;
    try {
      await setMusic(enabled);
    } catch {
      music.classList.remove('active');
      music.setAttribute('aria-label', 'Music unavailable');
      music.title = 'Music unavailable';
    }
  });
  window.addEventListener('resize', resize);
  document.addEventListener('visibilitychange', syncMotion);
  syncMotion();
}

start().catch(error => console.error(error));
