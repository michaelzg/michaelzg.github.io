const {d3, topojson} = window;

// Reference names for a zoomed-in view: oceans and seas, a few landforms (several
// named in the Explore notes) and major cities, as [name, longitude, latitude, kind].
// Countries come from the map. A large ocean is named in more than one place.
const LANDMARKS = [
  ['Pacific Ocean', -140, 8], ['Pacific Ocean', 168, 24], ['Pacific Ocean', -115, -28], ['Pacific Ocean', -175, -32],
  ['Atlantic Ocean', -40, 30], ['Atlantic Ocean', -18, -22], ['Indian Ocean', 75, -18], ['Arctic Ocean', 10, 84],
  ['Southern Ocean', 0, -57], ['Southern Ocean', 120, -57], ['Southern Ocean', -110, -60],
].map(label => [...label, 'ocean']).concat([
  ['Gulf of Mexico', -90, 25.5], ['Caribbean Sea', -76, 14.5], ['Gulf of Alaska', -145, 56.5], ['Bering Sea', -178, 58],
  ['Sea of Okhotsk', 150, 55], ['Sea of Japan', 135, 40], ['East China Sea', 126, 29], ['South China Sea', 114, 13],
  ['Philippine Sea', 132, 18], ['Bay of Bengal', 88, 14], ['Arabian Sea', 64, 15], ['Red Sea', 38.5, 20.5],
  ['Mediterranean Sea', 18, 34.5], ['Black Sea', 34, 43.3], ['Caspian Sea', 51, 42], ['North Sea', 3, 56],
  ['Norwegian Sea', 2, 68], ['Baltic Sea', 19.5, 57.5], ['Labrador Sea', -55, 58], ['Hudson Bay', -85, 59.5],
  ['Greenland Sea', -5, 75], ['Barents Sea', 40, 73], ['Gulf of Guinea', 3, 1.5], ['Mozambique Channel', 41, -19],
  ['Tasman Sea', 160, -38], ['Coral Sea', 155, -17], ['Gulf of California', -111, 27], ['Gulf of Tehuantepec', -95, 14.3],
  ['Gulf of Papagayo', -86.3, 10.4], ['Gulf of Lion', 4.2, 42.7], ['Bay of Biscay', -5, 45.3], ['Drake Passage', -63, -58],
  ['Weddell Sea', -45, -71], ['Ross Sea', -175, -75],
].map(label => [...label, 'sea'])).concat([
  ['Sahara', 10, 23], ['Himalayas', 85, 28.6], ['Andes', -69, -21], ['Rocky Mountains', -110, 44], ['Alps', 10, 46.4],
  ['Amazon', -62, -4], ['Alaska', -152, 64.5], ['Siberia', 105, 63], ['Hawaii', -156, 19], ['Aleutian Islands', -175, 51.5], ['Cape Horn', -67.3, -56],
  ['Cape Farewell', -43.9, 59.8], ['Cape of Good Hope', 18.5, -34.4], ['Chivela Pass', -94.9, 16.8],
  ['Rhône valley', 4.8, 44.6], ['Cape Denison', 142.7, -67], ['Kamchatka', 159, 56.5],
].map(label => [...label, 'land'])).concat([
  ['Tokyo', 139.69, 35.69], ['Beijing', 116.4, 39.9], ['Shanghai', 121.47, 31.23], ['Hong Kong', 114.17, 22.32],
  ['Manila', 120.98, 14.6], ['Seoul', 126.98, 37.57], ['Delhi', 77.21, 28.61], ['Mumbai', 72.88, 19.08],
  ['Bangkok', 100.5, 13.75], ['Singapore', 103.82, 1.35], ['Jakarta', 106.85, -6.21], ['Sydney', 151.21, -33.87],
  ['Perth', 115.86, -31.95], ['Auckland', 174.76, -36.85], ['Honolulu', -157.86, 21.31], ['Anchorage', -149.9, 61.22],
  ['Vancouver', -123.12, 49.28], ['San Francisco', -122.42, 37.77], ['Los Angeles', -118.24, 34.05],
  ['Mexico City', -99.13, 19.43], ['Houston', -95.37, 29.76], ['Miami', -80.19, 25.76], ['New York', -74, 40.71],
  ['Chicago', -87.63, 41.88], ['Bogotá', -74.07, 4.71], ['Lima', -77.04, -12.05], ['São Paulo', -46.63, -23.55],
  ['Buenos Aires', -58.38, -34.6], ['Santiago', -70.67, -33.45], ['Reykjavík', -21.94, 64.15], ['London', -.13, 51.51],
  ['Paris', 2.35, 48.86], ['Marseille', 5.37, 43.3], ['Madrid', -3.7, 40.42], ['Rome', 12.5, 41.9], ['Berlin', 13.4, 52.52],
  ['Moscow', 37.62, 55.76], ['Istanbul', 28.98, 41.01], ['Cairo', 31.24, 30.04], ['Lagos', 3.38, 6.52],
  ['Nairobi', 36.82, -1.29], ['Johannesburg', 28.05, -26.2], ['Cape Town', 18.42, -33.92], ['Dubai', 55.27, 25.2],
].map(label => [...label, 'city']));

// The map's short names, spelled out; a few disputed or tiny areas go unlabeled.
const NAMES = {
  'United States of America': 'United States', 'W. Sahara': 'Western Sahara', 'Dem. Rep. Congo': 'Democratic Republic of the Congo',
  'Dominican Rep.': 'Dominican Republic', 'Falkland Is.': 'Falkland Islands', 'Central African Rep.': 'Central African Republic',
  'Eq. Guinea': 'Equatorial Guinea', 'Solomon Is.': 'Solomon Islands', 'Bosnia and Herz.': 'Bosnia and Herzegovina',
  'S. Sudan': 'South Sudan', 'eSwatini': 'Eswatini', 'Macedonia': 'North Macedonia', 'Côte d\'Ivoire': 'Côte d’Ivoire',
};
const UNLABELED = new Set(['Fr. S. Antarctic Lands', 'N. Cyprus', 'Somaliland']);
// Where the center of a country's largest part falls outside it.
const CENTERS = {Haiti: [-72.2, 19.1], Israel: [34.85, 30.9], Vietnam: [108, 14.5], Croatia: [16, 45.7]};
// Countries so wide that a view can hold much of one and miss its center.
const MORE = {Russia: [[45, 57], [150, 64]], Canada: [[-75, 53], [-122, 58]]};

// Kinds in order of priority, the zoom each appears at, and whether it is a point.
const KINDS = {ocean: [0, 1.3], country: [1, 1.3], sea: [2, 1.5], land: [3, 1.6], city: [4, 1.8, true]};
const PAD = 4; // CSS pixels kept clear around each label

const overlaps = (a, b) => a.left < b.right + PAD && b.left < a.right + PAD && a.top < b.bottom + PAD && b.top < a.bottom + PAD;

/** Names that help a reader tell where a zoomed-in view is, kept clear of each other and of the controls. */
export class MapLabels {
  constructor(layer) {
    this.layer = layer;
    this.items = LANDMARKS.map(([name, lon, lat, kind]) => this.add(name, [lon, lat], kind));
    this.invalidate();
  }

  add(name, at, kind, area = 0) {
    const element = Object.assign(document.createElement('span'), {className: `map-label ${kind}`, textContent: name});
    this.layer.append(element);
    return {element, at, kind, area, rank: KINDS[kind][0], zoom: KINDS[kind][1], point: KINDS[kind][2]};
  }

  setCountries(world) {
    if (this.countries || !world) return;
    this.countries = true;
    for (const {properties: {name}, geometry} of topojson.feature(world, world.objects.countries).features) {
      if (UNLABELED.has(name)) continue;
      // Label the largest part, so an overseas territory does not pull the name out to sea.
      const parts = geometry.type === 'Polygon' ? [geometry.coordinates] : geometry.coordinates;
      const largest = parts.map(coordinates => ({type: 'Polygon', coordinates}))
        .reduce((a, b) => d3.geoArea(b) > d3.geoArea(a) ? b : a);
      for (const at of [CENTERS[name] ?? d3.geoCentroid(largest), ...MORE[name] ?? []]) {
        this.items.push(this.add(NAMES[name] ?? name, at, 'country', d3.geoArea(largest)));
      }
    }
    this.items.sort((a, b) => a.rank - b.rank || b.area - a.area);
    this.measure();
  }

  measure() {
    for (const item of this.items) [item.width, item.height] = [item.element.offsetWidth, item.element.offsetHeight];
    this.invalidate();
  }

  invalidate() { this.key = ''; }

  /** Place the labels for the current view, around `obstacles` (rectangles in CSS pixels). */
  update(globe, obstacles) {
    const {view: {lon, lat, scale}, layout: {width, height}} = globe;
    const key = [lon, lat, scale, width, height].join();
    if (key === this.key) return;
    this.key = key;
    const fade = Math.min(1, Math.max(0, (scale - 1.25) / .3));
    this.layer.style.opacity = fade;
    if (!fade) return;
    const ppr = globe.pixelsPerRadian(), placed = [...obstacles], named = new Map();
    const near = Math.min(width, height) * .45; // a name repeats only when far from itself
    for (const item of this.items) {
      let box = null;
      // A country is named once its name fits roughly within it.
      if (scale >= item.zoom && (item.kind !== 'country' || Math.sqrt(item.area) * ppr > item.width * .75)) {
        const {x, y, facing} = globe.project(...item.at);
        const left = item.point ? x - 3 : x - item.width / 2, top = y - item.height / 2;
        box = {left, top, right: left + item.width, bottom: top + item.height};
        const twin = named.get(item.element.textContent);
        if (facing < .12 || box.left < 0 || box.top < 0 || box.right > width || box.bottom > height ||
            twin && Math.hypot(twin.x - x, twin.y - y) < near || placed.some(other => overlaps(box, other))) box = null;
        else placed.push(box), named.set(item.element.textContent, {x, y});
      }
      item.element.classList.toggle('on', Boolean(box));
      if (box) item.element.style.transform = `translate(${Math.round(box.left)}px, ${Math.round(box.top)}px)`;
    }
  }
}
