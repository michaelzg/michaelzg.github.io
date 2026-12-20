import {sampleWind} from './wind-data.js';
import {drawMiniature} from './miniature.js';

const {d3, topojson} = window;

function region([lon, lat], land) {
  const country = land.find(feature => d3.geoContains(feature, [lon, lat]));
  if (country) return country.properties.name;
  if (lat > 68) return 'Arctic Ocean';
  if (lat < -60) return 'Southern Ocean';
  if (lat > 30 && lat < 47 && lon > -6 && lon < 37) return 'Mediterranean';
  if (lat > 0 && lat < 25 && lon > -88 && lon < -60) return 'Caribbean Sea';
  if (lon >= 20 && lon < (lat < -10 ? 146 : 104)) return 'Indian Ocean';
  const atlantic = lon >= (lat >= 8 ? -97 : lat >= -20 ? -49 : -68) && lon < 20;
  return (lat >= 0 ? 'North ' : 'South ') + (atlantic ? 'Atlantic' : 'Pacific');
}

// Take the strongest cell in each of several widely separated areas. Exclude
// the neighborhood of a named storm if it already has a dedicated stop.
export function highlights(grid, storms, world) {
  const places = storms.slice().sort((a, b) => b.maxWind - a.maxWind).slice(0, 2)
    .map(({at, maxWind, name, kind}) => ({at, speed: maxWind, title: kind + ' ' + name, storm: true}));
  const land = world ? topojson.feature(world, world.objects.countries).features : [];
  const {width, lon0, lat0, dx, dy, u, v} = grid;
  const peaks = [];
  const magnitude = i => u[i] ** 2 + v[i] ** 2;
  for (let i = width; i < u.length - width; i++) {
    const speed = magnitude(i);
    if (!speed || Math.abs(lat0 + Math.floor(i / width) * dy) >= 84) continue;
    const west = i % width ? i - 1 : i + width - 1;
    const east = (i + 1) % width ? i + 1 : i - width + 1;
    if (speed < Math.max(magnitude(west), magnitude(east), magnitude(i - width), magnitude(i + width))) continue;
    peaks.push({i, speed});
  }
  peaks.sort((a, b) => b.speed - a.speed);
  for (const {i} of peaks) {
    const at = [(lon0 + i % width * dx + 540) % 360 - 180, lat0 + Math.floor(i / width) * dy];
    if (places.some(p => d3.geoDistance(at, p.at) < .51)) continue;
    const title = region(at, land);
    if (places.some(p => p.title === title)) continue;
    places.push({at, title, speed: sampleWind(grid, ...at).speed});
    if (places.length === 3) break;
  }
  return places;
}

export function makeHighlight(place, grid, palette, maxSpeed, unit, visit) {
  const {at, title, speed, storm} = place;
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'spot';
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  drawMiniature(canvas, grid, at, palette, maxSpeed);
  const label = document.createElement('span');
  const name = document.createElement('strong'), value = document.createElement('small');
  name.textContent = title;
  value.textContent = `${(speed * unit.factor).toFixed(unit.digits)} ${unit.label}${storm ? ' peak' : ''}`;
  label.append(name, value);
  button.append(canvas, label);
  button.addEventListener('click', () => visit(place));
  return button;
}
