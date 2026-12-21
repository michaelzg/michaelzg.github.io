import {drawMiniature} from './miniature.js';

const {d3} = window;
const RAD = Math.PI / 180;

// Well-known winds, in the order Explore lists them: local winds that blow only at
// times, then the broad ones, so a broad wind's fastest point never claims a local
// one. A place is listed only when the current forecast shows it: somewhere in one
// of its boxes ([west, south, east, north], in degrees) the wind reaches `min` m/s,
// blowing within `spread` degrees of `toward` (clockwise from north) when a
// direction is given, below `max` if one is given, and within its `season` (first
// and last month) if it has one. Explore visits the fastest such point. The notes
// describe each wind in general, so they hold whatever the forecast shows.
const PLACES = [
  {level: 'surface', title: 'Tehuantepec wind', boxes: [[-96.5, 13, -94, 16.5]], toward: 180, spread: 50, min: 12, season: [10, 4],
    note: 'Cold air from North America pours south over the Gulf of Mexico and squeezes through Chivela Pass, a gap in Mexico’s mountains, out over the Pacific. It pushes warm surface water aside so cold water wells up, and the sea can cool by 10 degrees Celsius in a single day.',
    source: ['the Earth Observatory', 'https://science.nasa.gov/earth/earth-observatory/tehuano-wind-colors-the-ocean-4145/']},
  {level: 'surface', title: 'Papagayo wind', boxes: [[-89, 9.5, -85.5, 12.5]], toward: 250, spread: 50, min: 12,
    note: 'Wind from the Caribbean crosses the lakes of Nicaragua and pushes far out over the Gulf of Papagayo. It often follows a Tehuantepec wind by a few days, as the same high-pressure air moves south.',
    source: ['the Earth Observatory', 'https://science.nasa.gov/earth/earth-observatory/tehuano-wind-colors-the-ocean-4145/']},
  {level: 'surface', title: 'Mistral', boxes: [[4.5, 41.5, 7.5, 44.5]], toward: 160, spread: 50, min: 12,
    note: 'A cold, dry wind from the north that speeds up in the narrow Rhône valley on its way to the Mediterranean, often helped along by a low that forms over the Gulf of Genoa. It clears the sky and can blow for days.',
    source: ['Météo-France', 'https://meteofrance.com/meteo-a-z/le-mistral-vent-regional']},
  {level: 'surface', title: 'Santa Ana winds', boxes: [[-119.5, 32.5, -116.5, 34.6]], toward: 225, spread: 55, min: 9, season: [9, 5],
    note: 'Dry air from high pressure over the desert Southwest rushes west through Southern California’s mountain passes toward lower pressure off the coast. It warms as it descends, and its heat and dryness raise the risk of wildfire. These winds are most common from September through May.',
    source: ['the National Weather Service', 'https://www.weather.gov/safety/wind-mountain-valley']},
  {level: 'surface', title: 'Greenland tip jet', boxes: [[-46, 56, -38, 61]], toward: 90, spread: 70, min: 18,
    note: 'Greenland’s steep coast forces the wind around its southern tip, Cape Farewell, instead of over it, and the air speeds up. Researchers call it the windiest place on the world’s oceans. The cold gales strip heat from the sea until surface water grows dense enough to sink.',
    source: ['the University of Toronto', 'https://www.utoronto.ca/news/high-winds-stir-ocean-currents-north-atlantic']},
  {level: 'surface', title: 'Northeast monsoon', boxes: [[105, 5, 122, 22]], toward: 225, spread: 45, min: 12, season: [10, 3],
    note: 'In winter, strong high pressure over Siberia reverses the summer monsoon, and northeasterly winds sweep across the seas of southern Asia. They set in over the South China Sea about a month before they reach the Bay of Bengal.',
    source: ['the India Meteorological Department', 'https://mausam.imd.gov.in/responsive/pdf_viewer_css/met1/Chapter-1%20page%205-9/Chapter-1%20page%205-9.pdf']},
  {level: 'surface', title: 'Somali jet', boxes: [[45, 3, 65, 15]], toward: 45, spread: 35, min: 14, season: [6, 9],
    note: 'Each summer a low-level jet sets out from near Madagascar, crosses the equator along the coasts of Kenya and Somalia, and turns east across the Arabian Sea. It reaches India’s west coast in June, strengthening the monsoon, and is strongest in July.',
    source: ['the India Meteorological Department', 'https://mausam.imd.gov.in/imd_latest/monsoonfaq.pdf']},
  {level: 'surface', title: 'Antarctic katabatic wind', boxes: [[135, -68, 150, -65.5]], toward: 0, spread: 60, min: 15,
    note: 'Air chilled over the Antarctic ice sheet grows heavy and drains downhill to the coast. Nearby Cape Denison, where it blows always from the south, averages a daily peak of 71 kilometers per hour, the windiest place on Earth at sea level.',
    source: ['the Australian Antarctic Division', 'https://mawsonshuts.antarctica.gov.au/national-heritage/the-physical-remains/cape-denison-landscape/']},
  {level: 'surface', title: 'North Pacific storms', boxes: [[135, 30, -120, 65]], min: 17, season: [10, 4],
    note: 'Passing storms often reach their peak here, in the Aleutian Low, a semi-permanent area of low pressure near the Aleutian Islands. It is most active from late fall to late spring. In summer it nearly vanishes and the North Pacific High takes over.',
    source: ['the National Weather Service', 'https://forecast.weather.gov/glossary.php?word=aleutian+low']},
  {level: 'surface', title: 'North Atlantic storms', boxes: [[-75, 35, 0, 70]], min: 17, season: [10, 4],
    note: 'Storms crossing the Atlantic tend to slow down and deepen in the Icelandic Low, a semi-permanent area of low pressure over Iceland and southern Greenland. It is strongest in winter and early spring, and weakens in summer, when the Azores High takes over.',
    source: ['the National Weather Service', 'https://forecast.weather.gov/glossary.php?word=icelandic+low']},
  {level: 'surface', title: 'Trade winds', toward: 270, spread: 75, min: 8, max: 17,
    boxes: [[-180, 5, -100, 25], [-85, 5, -15, 25], [140, 5, 180, 25], [-180, -25, 180, -5]],
    note: 'Between about 30 degrees north and south of the equator, Earth’s rotation bends air flowing toward the equator into steady easterly winds. Sailing ships rode them from Europe and Africa to the Americas, and cargo ships still use them today.',
    source: ['the National Ocean Service', 'https://oceanservice.noaa.gov/facts/tradewinds.html']},
  {level: 'surface', title: 'Southern Ocean westerlies', boxes: [[-180, -66, 180, -38]], toward: 90, spread: 70, min: 18,
    note: 'With little land to slow them, strong westerly winds circle Antarctica. Sailors named them by latitude: the Roaring Forties, the Furious Fifties and the Screaming Sixties. Sailing west against them around Cape Horn could take weeks.',
    source: ['the National Ocean Service', 'https://oceanservice.noaa.gov/facts/roaring-forties.html']},
  {level: 'jet', title: 'Pacific jet stream', boxes: [[110, 20, -170, 60]], toward: 90, spread: 70, min: 50,
    note: 'The jet stream reaches across the Pacific toward North America and is strongest over Japan. It flows near the height where airliners cruise, so eastbound flights ride it to save fuel and westbound flights steer around it.',
    source: ['Climate.gov', 'https://www.climate.gov/news-features/blogs/enso/what-jet-stream']},
  {level: 'jet', title: 'Atlantic jet stream', boxes: [[-90, 25, 0, 70]], toward: 90, spread: 70, min: 45,
    note: 'The jet stream runs along the boundary between cold polar air and warmer air to the south, and it helps steer and strengthen storms. Transatlantic flights cruise at about its height, so riding it saves time and fuel.',
    source: ['the Met Office', 'https://weather.metoffice.gov.uk/learn-about/weather/types-of-weather/wind/what-is-the-jet-stream']},
  {level: 'jet', title: 'Subtropical jet stream', boxes: [[-130, 15, 100, 35], [-180, -35, 180, -15]], toward: 90, spread: 60, min: 40,
    note: 'A second jet stream circles the globe near 30 degrees latitude, at the edge of the tropics. Like the polar jet stream, it blows from west to east and is strongest in winter.',
    source: ['the National Weather Service', 'https://www.noaa.gov/jetstream/global/jet-stream']},
  {level: 'jet', title: 'Southern jet stream', boxes: [[-180, -70, 180, -40]], toward: 90, spread: 70, min: 40,
    note: 'The Southern Hemisphere has its own polar jet stream, between 50 and 60 degrees south and about 9 kilometers up. Like the northern one, it follows the boundary between cold and warm air and is strongest in winter.',
    source: ['the National Weather Service', 'https://www.noaa.gov/jetstream/global/jet-stream']},
];
const STORM = {
  note: 'Hurricanes, typhoons and tropical cyclones are the same kind of storm, named for the ocean where it forms. A tropical storm takes one of those names once its sustained winds reach 119 kilometers per hour. Winds spiral in counterclockwise north of the equator and clockwise south of it.',
  source: ['the National Ocean Service', 'https://oceanservice.noaa.gov/facts/cyclone.html'],
};
const LIMIT = 6;
// Listed places keep apart, and farther from a storm, whose winds reach far out.
const APART = 6 * RAD, STORM_APART = 12 * RAD;

const inside = ([west, south, east, north], lon, lat) => lat >= south && lat <= north &&
  (west <= east ? lon >= west && lon <= east : lon >= west || lon <= east);
const apart = (at, places) => places.every(place => d3.geoDistance(at, place.at) >= (place.storm ? STORM_APART : APART));

// A tropical cyclone spins hard even before an advisory names it. Find the tight
// cyclonic spin (relative vorticity above 2e-4 per second, on this 1° grid) within
// 35° of the equator, so tropical places keep clear of it as all places do of named
// storms. Winter storms farther from the equator are what the storm places are for.
function spinning(grid) {
  const {width, height, lon0, lat0, dx, dy, u, v} = grid, meters = 111195, found = [];
  for (let y = 1; y < height - 1; y++) {
    const lat = lat0 + y * dy;
    if (Math.abs(lat) < 3 || Math.abs(lat) > 35) continue;
    for (let x = 0; x < width; x++) {
      const i = y * width + x, east = i - x + (x + 1) % width, west = i - x + (x - 1 + width) % width;
      const vorticity = (v[east] - v[west]) / (2 * meters * dx * Math.cos(lat * RAD))
        - (u[i - width] - u[i + width]) / (2 * meters * Math.abs(dy));
      const at = [(lon0 + x * dx + 540) % 360 - 180, lat];
      if (Math.sign(lat) * vorticity > 2e-4 && apart(at, found)) found.push({at, storm: true});
    }
  }
  return found;
}

/** Named storms first, then each well-known wind the forecast shows, up to LIMIT. */
export function highlights(grid, storms) {
  const places = storms.slice().sort((a, b) => b.maxWind - a.maxWind).slice(0, 2)
    .map(({at, maxWind, name, kind}) => ({...STORM, at, speed: maxWind, title: `${kind} ${name}`, storm: true}));
  const named = storms.map(({at}) => ({at, storm: true})), spins = spinning(grid);
  const {width, lon0, lat0, dx, dy, u, v} = grid;
  const month = new Date(grid.validTime).getUTCMonth() + 1;
  const inSeason = ([first, last]) => first <= last ? month >= first && month <= last : month >= first || month <= last;
  for (const place of PLACES) {
    if (places.length === LIMIT) break;
    if (place.level !== grid.level || place.season && !inSeason(place.season)) continue;
    let best = null;
    for (let i = 0; i < u.length; i++) {
      const speed = Math.hypot(u[i], v[i]);
      if (speed < place.min || speed > place.max || speed <= best?.speed) continue;
      const at = [(lon0 + i % width * dx + 540) % 360 - 180, lat0 + Math.floor(i / width) * dy];
      if (!place.boxes.some(box => inside(box, ...at))) continue;
      const heading = Math.atan2(u[i], v[i]) / RAD;
      if (place.toward !== undefined && Math.abs((heading - place.toward + 540) % 360 - 180) > place.spread) continue;
      if (apart(at, places) && apart(at, named) && (Math.abs(at[1]) > 30 || apart(at, spins))) best = {...place, at, speed};
    }
    if (best) places.push(best);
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
