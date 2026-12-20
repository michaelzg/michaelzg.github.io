import {sampleWind} from './wind-data.js';

const RAD = Math.PI / 180;
const STEP = .15; // degrees of arc, about 17 km
const MAX_STEPS = 252; // about 4,200 km each way
const wrap = lon => (lon + 540) % 360 - 180;
const aligned = (a, b) => a[0] * b[0] + a[1] * b[1] > .96;

// Walk by arc length. At high latitudes one degree east covers
// less ground than one degree north. Match the polar cutoff of the trails.
function direction(grid, [lon, lat]) {
  if (Math.abs(lat) >= 84) return null;
  const wind = sampleWind(grid, lon, lat);
  if (!wind || wind.speed < .3) return null;
  return [wind.u / wind.speed, wind.v / wind.speed];
}

function move([lon, lat], [east, north], step) {
  const dy = north * step;
  return [wrap(lon + east * step / Math.cos((lat + dy / 2) * RAD)), lat + dy];
}

/** Trace a streamline through a single forecast, ordered from upstream to downstream. */
export function traceWind(grid, point) {
  const line = [point];
  function extend(step) {
    const tip = step > 0 ? line.length - 1 : 0;
    const start = line[tip], a = direction(grid, start);
    if (!a) return false;
    // Midpoint integration follows bends. Stop before sharp reversals near a calm center.
    const mid = direction(grid, move(start, a, step / 2));
    if (!mid || !aligned(a, mid)) return false;
    const next = move(start, mid, step), b = direction(grid, next);
    if (!b || !aligned(mid, b)) return false;

    // Stop short of crossing either arm, including across the date line.
    const [lon, lat] = next, scale = Math.cos(lat * RAD);
    for (let i = 0; i < line.length; i++) {
      const dy = line[i][1] - lat;
      if (Math.abs(dy) > 2 * STEP || Math.abs(i - tip) < 2) continue;
      const dx = wrap(line[i][0] - lon) * scale;
      if (dx * dx + dy * dy < (2 * STEP) ** 2) return false;
    }
    if (step > 0) line.push(next);
    else line.unshift(next);
    return true;
  }

  // Grow both ends together so that a closed loop meets opposite the chosen point.
  let upstream = true, downstream = true;
  for (let i = 0; i < MAX_STEPS && (upstream || downstream); i++) {
    if (upstream) upstream = extend(-STEP);
    if (downstream) downstream = extend(STEP);
  }
  return line;
}
