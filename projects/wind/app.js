import {loadWind, loadStorms, sampleWind, REFRESH_INTERVAL} from './wind-data.js';
import {highlights, makeHighlight} from './highlights.js';
import {WindGlobe, PALETTE} from './globe-renderer.js';

const $ = id => document.getElementById(id);
const d3 = window.d3;
const RAD = Math.PI / 180;

// Trail motion is sped up for visibility and eases off above `ease` m/s, so storms
// stay legible; the jet stream is sped up less because it is faster. `key` is each
// unit's color scale, its top speed and tick spacing round in that unit; trail
// colors follow the scale shown, so the key always reads exactly.
const LEVELS = {
  surface: {dek: 'Near the surface, 10 meters up', speedScale: .0132, ease: 8, trail: 1.3,
    key: {'km/h': [100, 25], 'm/s': [25, 5], knots: [50, 10]}},
  jet: {dek: 'In the jet stream, about 10 kilometers up', speedScale: .0042, ease: 35, trail: 1.3,
    key: {'km/h': [300, 100], 'm/s': [80, 20], knots: [160, 40]}},
};
const UNITS = [
  {label: 'km/h', name: 'kilometers per hour', factor: 3.6, digits: 0},
  {label: 'm/s', name: 'meters per second', factor: 1, digits: 1},
  {label: 'knots', name: 'knots', factor: 1.943844, digits: 0},
];
const COMPASS = ['north', 'north-northeast', 'northeast', 'east-northeast', 'east', 'east-southeast', 'southeast',
  'south-southeast', 'south', 'south-southwest', 'southwest', 'west-southwest', 'west', 'west-northwest', 'northwest', 'north-northwest'];
const shortTime = new Intl.DateTimeFormat('en-US',
  {month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZoneName: 'short'});
const CLOCK = new Intl.DateTimeFormat('en-US',
  {month: 'long', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZoneName: 'longGeneric'});

const when = date => {
  const part = Object.fromEntries(CLOCK.formatToParts(new Date(date)).map(({type, value}) => [type, value]));
  return `${part.month} ${part.day}, ${part.hour}:${part.minute} ${part.timeZoneName}`;
};
const coordinates = ([lon, lat]) => [[lat, 'north', 'south'], [lon, 'east', 'west']]
  .map(([value, positive, negative]) => `${Math.abs(value).toFixed(1)}° ${value >= 0 ? positive : negative}`).join(', ');
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
const span = (className, textContent) => Object.assign(document.createElement('span'), {className, textContent});

/** Where the model draws a storm: the strongest cyclonic spin within 3° of its reported position. */
function vortexCenter(grid, lon, lat) {
  const spin = Math.sign(lat) || 1;
  let center = [lon, lat], strongest = 4; // m/s per degree; weaker spin keeps the reported position
  for (let dy = -3; dy <= 3; dy += .25) {
    for (let dx = -3; dx <= 3; dx += .25) {
      const y = lat + dy, stretch = Math.cos(y * RAD), x = lon + dx / stretch;
      const [east, west, north, south] = [[x + .5 / stretch, y], [x - .5 / stretch, y], [x, y + .5], [x, y - .5]]
        .map(point => sampleWind(grid, ...point));
      const vorticity = dx * dx + dy * dy <= 9 && east && west && north && south && spin * (east.v - west.v - north.u + south.u);
      if (vorticity > strongest) [strongest, center] = [vorticity, [x, y]];
    }
  }
  return center;
}

const state = {level: 'surface', unit: 0, grid: null, selected: null, storms: [], request: 0,
  paused: matchMedia('(prefers-reduced-motion: reduce)').matches};
const unit = () => UNITS[state.unit];
const keyTop = () => LEVELS[state.level].key[unit().label][0] / unit().factor;
const reading = $('reading'), stormLayer = $('storms'), dialog = $('about-dialog');
const explore = document.querySelector('.explore'), browse = $('browse');
const dateline = document.querySelector('.dateline');
const announce = text => { $('status').textContent = text; };
let globe, controller;

function setOpen(open) {
  explore.classList.toggle('open', open);
  browse.setAttribute('aria-expanded', open);
}

function markHighlight(current = state.selected) {
  state.places?.forEach(({at}, i) => {
    const item = $('highlights').children[i];
    if (at === current) item.setAttribute('aria-current', 'location');
    else item.removeAttribute('aria-current');
  });
}

function showHighlights(places) {
  state.places = places;
  explore.hidden = !places.length;
  $('highlights').replaceChildren(...places.map(place =>
    makeHighlight(place, state.grid, PALETTE, keyTop(), unit(), visit)));
  markHighlight();
}

function visit({at, storm, title}) {
  setOpen(false);
  // At a storm's eye the grid can be calm. Keep the advisory alone until
  // the viewer asks for a point reading.
  select(storm ? null : at);
  if (storm) {
    markHighlight(at);
    announce(`${title} near ${coordinates(at)}.`);
  }
  globe.visit(at, storm ? 2.8 : 1.85);
  $('stage').focus({preventScroll: true});
}

function select(point) {
  globe.stopFlight();
  state.selected = point && state.grid ? point : null;
  globe.setSelection(state.selected);
  markHighlight();
  updateReading();
  announceReading();
}

function announceReading() {
  if (!state.selected || reading.hidden) return;
  const direction = $('reading-from').textContent.toLowerCase();
  announce(`${$('reading-speed').textContent} ${unit().name}, ${direction}, at ${$('reading-place').textContent}.`);
}

function updateReading() {
  const wind = state.selected && state.grid && sampleWind(state.grid, ...state.selected);
  reading.hidden = !wind;
  if (!wind) return;
  const {label, factor, digits} = unit(), calm = wind.speed < .3;
  // Meteorological direction: where the wind comes from, clockwise from north.
  const bearing = (Math.atan2(-wind.u, -wind.v) / RAD + 360) % 360;
  $('reading-speed').textContent = (wind.speed * factor).toFixed(digits);
  $('reading-unit').textContent = label;
  $('reading-from').textContent = calm ? 'Calm' : `From the ${COMPASS[Math.round(bearing / 22.5) % 16]}`;
  $('reading-place').textContent = coordinates(state.selected);
  reading.dataset.bearing = calm ? '' : bearing;
  const follow = $('follow');
  follow.hidden = !globe.following && !globe.canFollow;
  if (follow.classList.contains('active') !== globe.following) {
    follow.classList.toggle('active', globe.following);
    follow.querySelector('span').textContent = globe.following ? 'Stop following' : 'Follow wind';
  }
  if (!globe.following) placeReading();
}

// The reading sits beside its marker, or above or below it where the sides are
// too narrow, and follows it as the globe turns.
function placeReading() {
  if (reading.hidden) return;
  const [lon, lat] = state.selected, {x, y, facing} = globe.project(lon, lat), {width, height} = globe.layout;
  const w = reading.offsetWidth, h = reading.offsetHeight;
  const left = width < 650 ? x - w / 2 : x + 16 + w <= width - 8 ? x + 16 : x - 16 - w;
  const below = y + 24 + h < height - (width <= 820 ? 155 : 85);
  const top = below ? y + 24 : y - 24 - h;
  reading.classList.toggle('is-behind', facing < .02 || x < 0 || x > width || y < 0 || y > height);
  reading.style.transform = `translate(${Math.round(clamp(left, 8, width - w - 8))}px, ${Math.round(clamp(top, 8, height - h - 8))}px)`;
  const bearing = reading.dataset.bearing, arrow = $('reading-arrow');
  arrow.style.visibility = bearing ? 'visible' : 'hidden';
  if (bearing) arrow.style.transform = `rotate(${globe.screenAngle(lon, lat, (+bearing + 180) % 360)}deg)`;
}

// Each storm is named with the advisory's peak sustained wind: the 1° field
// smooths a storm's core, so a reading at the eye shows less.
function showStorms(storms) {
  state.storms = storms;
  const {label, factor, digits} = unit();
  stormLayer.replaceChildren(...storms.map(storm => {
    const item = Object.assign(document.createElement('p'), {className: 'storm'});
    item.setAttribute('role', 'listitem');
    item.append(span('storm-kind', storm.kind), ' ', span('storm-name', storm.name), ' ',
      span('storm-wind', `· ${(storm.maxWind * factor).toFixed(digits)} ${label} peak`));
    return item;
  }));
  placeStorms();
}

// A name sits clear of its storm's bright core, about 3° out, on a leader from the eye.
function placeStorms() {
  const narrow = globe.layout.width < 650;
  const leader = Math.round(clamp(globe.pixelsPerRadian() * 3 * RAD, 30, narrow ? 55 : 110));
  state.storms.forEach((storm, i) => {
    const item = stormLayer.children[i], {x, y, facing} = globe.project(...storm.at);
    item.style.setProperty('--leader', `${leader}px`);
    const left = !narrow && x + 6 + item.offsetWidth > globe.layout.width - 8;
    item.classList.toggle('is-left', left);
    item.classList.toggle('is-behind', facing < .05 || x < 0 || x > globe.layout.width);
    const tx = narrow ? clamp(x - item.offsetWidth / 2, 6, globe.layout.width - item.offsetWidth - 6)
      : left ? x - 6 - item.offsetWidth : x + 6;
    const ty = narrow ? y - leader - item.offsetHeight - 8 : y - item.offsetHeight / 2;
    if (narrow) item.style.setProperty('--eye', (x - tx) + 'px');
    item.style.transform = `translate(${Math.round(tx)}px, ${Math.round(ty)}px)`;
  });
}

function updateKey() {
  const {label, name} = unit(), [top, step] = LEVELS[state.level].key[label];
  $('unit-label').textContent = label;
  $('units').setAttribute('aria-label', `${label}, ${name}. Change units`);
  $('legend-ticks').replaceChildren(...d3.range(0, top + step / 2, step)
    .map(value => Object.assign(span('', value === top ? `${value}+` : value), {style: `left: ${value / top * 100}%`})));
  globe.setColorScale(keyTop());
  showStorms(state.storms);
  if (state.grid && state.places) showHighlights(state.places);
  updateReading();
}

function updateLabels(grid) {
  $('time').textContent = shortTime.format(new Date(grid.validTime));
  dateline.classList.toggle('current', !grid.stale);
  $('valid-time').textContent = when(grid.validTime);
  $('model-run').textContent = when(grid.runTime);
  $('checked').textContent = when(grid.fetchedAt);
  const notice = grid.snapshot ? 'Saved copy · Forecast offline'
    : grid.offline ? 'Couldn’t refresh forecast'
    : grid.stale ? 'Forecast over 9 hours old' : '';
  $('notice-text').textContent = notice;
  $('notice').hidden = !notice;
}

function clearLayer() {
  state.grid = null;
  globe.stopFlight();
  globe.clearData();
  setOpen(false);
  showStorms([]);
  showHighlights([]);
  dateline.classList.remove('current');
  reading.hidden = $('notice').hidden = true;
}

async function changeLayer(level, force = false) {
  const request = ++state.request;
  const countries = globe.loadMap();
  controller?.abort();
  controller = new AbortController();
  // Another layer's trails, reading and storms never sit under this layer's labels;
  // a refresh of the same layer keeps showing it until the new one lands.
  if (state.grid?.level !== level) {
    clearLayer();
    $('time').textContent = 'Loading the latest forecast…';
  }
  state.level = level;
  $('error').hidden = true;
  for (const button of document.querySelectorAll('[data-level]')) button.setAttribute('aria-pressed', button.dataset.level === level);
  updateKey();
  try {
    const grid = await loadWind(level, controller.signal, force);
    if (request !== state.request) return;
    state.grid = grid;
    globe.setData(grid, {...LEVELS[level], maxSpeed: keyTop()});
    globe.setSelection(state.selected);
    updateLabels(grid);
    updateReading();
    if (state.selected) announceReading();
    else announce(`${LEVELS[level].dek}. Forecast for ${when(grid.validTime)}.`);
    // Named storms are surface features.
    const storms = level === 'surface' ? await loadStorms(grid, controller.signal) : [];
    const world = await countries;
    if (request !== state.request) return;
    showStorms(storms.map(storm => ({...storm, at: vortexCenter(grid, storm.lon, storm.lat)})));
    showHighlights(highlights(grid, state.storms, world));
  } catch (error) {
    if (request !== state.request) return;
    clearLayer();
    $('time').textContent = 'Forecast unavailable';
    $('error-text').textContent = error.message;
    $('error').hidden = false;
  }
}

// Reserve the margins for the title and key on phones. In wide views the
// disc gets the full height between the sky at the top and the layer controls.
function layout() {
  const width = innerWidth, height = innerHeight;
  const compact = width <= 820 || height <= 520;
  const landscape = height <= 650 && width >= height * 1.2;
  const rail = !compact && width > 1050 && height > 650;
  const bottom = document.querySelector(compact && !landscape ? '.key' : '.toolbar').getBoundingClientRect().top;
  const top = compact && !landscape ? document.querySelector('.masthead').getBoundingClientRect().bottom + 50 : height * .034;
  const y = (top + bottom - 12) / 2;
  const radius = Math.max(55, Math.min((bottom - 12 - top) / 2, width * .474, rail ? (width - 356) / 2 : width));
  const x = rail ? Math.max(width / 2, radius + 262) : width / 2;
  globe.setLayout({x, y, radius, homeScale: 1});
}

function updatePause() {
  globe.paused = state.paused;
  $('pause').title = state.paused ? 'Resume' : 'Pause';
  $('pause').setAttribute('aria-label', $('pause').title);
}

function togglePause() {
  state.paused = !state.paused;
  updatePause();
  if (globe.following && state.paused) announceReading();
}

function reset() {
  select(null);
  globe.resetView();
}

try {
  globe = new WindGlobe($('globe'), {
    reducedMotion: state.paused,
    onPick: select,
    onTravel: point => {
      state.selected = point;
      updateReading();
      if (!globe.following) announceReading();
    },
    onFrame: () => { placeReading(); placeStorms(); },
  });
} catch {
  $('time').textContent = 'Globe unavailable';
  $('error-text').textContent = 'This globe needs a browser with 3D graphics turned on.';
  $('error').hidden = false;
  $('reload').hidden = true;
}

if (globe) {
  updatePause();
  $('legend-bar').style.background = `linear-gradient(90deg, ${PALETTE.join(', ')})`;
  $('pause').addEventListener('click', togglePause);
  $('units').addEventListener('click', () => {
    state.unit = (state.unit + 1) % UNITS.length;
    updateKey();
    announceReading();
  });
  $('reset').addEventListener('click', reset);
  $('zoom-in').addEventListener('click', () => globe.zoomBy(1.3));
  $('zoom-out').addEventListener('click', () => globe.zoomBy(1 / 1.3));
  $('follow').addEventListener('click', () => {
    if (globe.following) return globe.stopFlight();
    if (state.paused) togglePause();
    markHighlight(null);
    globe.follow();
    updateReading();
    $('stage').focus({preventScroll: true});
  });
  $('clear').addEventListener('click', () => {
    select(null);
    $('stage').focus();
  });
  browse.addEventListener('click', () => setOpen(!explore.classList.contains('open')));
  document.addEventListener('pointerdown', event => {
    if (!explore.contains(event.target)) setOpen(false);
  });
  document.addEventListener('focusin', event => {
    if (!explore.contains(event.target)) setOpen(false);
  });
  const full = $('fullscreen');
  full.hidden = !document.fullscreenEnabled;
  full.addEventListener('click', async () => {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await document.documentElement.requestFullscreen();
    } catch {
      announce('Full screen unavailable.');
    }
  });
  document.addEventListener('fullscreenchange', () => {
    full.title = document.fullscreenElement ? 'Exit full screen' : 'Full screen';
    full.setAttribute('aria-label', full.title);
  });
  for (const button of document.querySelectorAll('[data-level]')) {
    button.addEventListener('click', () => button.dataset.level === state.level && state.grid || changeLayer(button.dataset.level));
  }
  for (const id of ['retry', 'reload']) $(id).addEventListener('click', () => changeLayer(state.level, true));
  $('about').addEventListener('click', () => dialog.showModal());
  $('close-about').addEventListener('click', () => dialog.close());
  // Clicks on the dialog's own padding also target it; only the backdrop closes it.
  dialog.addEventListener('click', ({clientX: x, clientY: y}) => {
    const box = dialog.getBoundingClientRect();
    if (x < box.left || x > box.right || y < box.top || y > box.bottom) dialog.close();
  });
  document.addEventListener('keydown', event => {
    if (dialog.open || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === 'Escape') {
      if (!explore.classList.contains('open')) return select(null);
      setOpen(false);
      return browse.focus();
    }
    if (event.target.closest('button, a')) return;
    const turn = {ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, 8], ArrowDown: [0, -8]}[event.key];
    if (turn) globe.turnBy(...turn);
    else if (event.key === ' ') togglePause();
    else if (event.key === '+' || event.key === '=') globe.zoomBy(1.25);
    else if (event.key === '-' || event.key === '_') globe.zoomBy(.8);
    else if (event.key === '0' || event.key === 'Home') reset();
    else if (event.key === 'Enter' && event.target === $('stage')) select(globe.center());
    else return;
    event.preventDefault();
  });
  const observer = new ResizeObserver(layout);
  for (const element of document.querySelectorAll('html, .masthead, .toolbar, .key')) observer.observe(element);
  setInterval(() => document.hidden || changeLayer(state.level, true), REFRESH_INTERVAL);
  changeLayer('surface');
}
