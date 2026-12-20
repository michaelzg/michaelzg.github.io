import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import test from 'node:test';
import {traceWind} from '../streamline.js';
import {sampleWind} from '../wind-data.js';

const grid = (east, north) => ({
  lon0: 0, lat0: 90, dx: 1, dy: -1, width: 360, height: 181,
  u: new Float32Array(360 * 181).fill(east), v: new Float32Array(360 * 181).fill(north),
});
const delta = (a, b) => (a - b + 540) % 360 - 180;

test('an easterly flow crosses the date line going west, at constant latitude', () => {
  const start = [-179, 60];
  const path = traceWind(grid(-10, 0), start);
  assert.ok(path.indexOf(start) > 0);
  assert.ok(path.at(-1)[0] > 0);
  for (const [i, [lon, lat]] of path.entries()) {
    assert.equal(lat, 60);
    if (i) assert.ok(Math.abs(delta(lon, path[i - 1][0]) + .3) < 1e-6);
  }
});

test('stop before the polar cutoff and in calm air', () => {
  const path = traceWind(grid(0, 5), [14, 83]);
  assert.ok(path.at(-1)[1] > 83.8 && path.at(-1)[1] < 84);
  assert.deepEqual(traceWind(grid(0, 0), [0, 0]), [[0, 0]]);
  assert.deepEqual(traceWind(grid(0, 10), [0, -90]), [[0, -90]]);
});

test('a closed vortex is traced once, in flow order', () => {
  const field = grid(0, 0);
  // A counterclockwise vortex centered on the equator at longitude 180.
  for (let i = 0; i < field.u.length; ++i) {
    field.u[i] = Math.floor(i / 360) - 90;
    field.v[i] = i % 360 - 180;
  }
  const point = [-177, 0];
  const path = traceWind(field, point);
  const start = path.indexOf(point);
  assert.ok(path[start - 1][1] < 0 && path[start + 1][1] > 0);
  const arc = (path.length - 1) * .15;
  assert.ok(arc > 18 && arc < Math.PI * 6);
});

for (const layer of ['surface', 'jet']) {
  test(layer + ' traces agree with the saved forecast across hemispheres', () => {
    const field = JSON.parse(readFileSync(new URL('../data/' + layer + '.json', import.meta.url)));
    for (const point of [[-35, 28], [179.9, -40], [0, -64], [72, 16]]) {
      const path = traceWind(field, point);
      assert.equal(path.filter(p => p === point).length, 1);
      assert.ok(path.length > 2);
      for (let i = 1; i < path.length; ++i) {
        const [x, y] = path[i - 1], [lon, lat] = path[i];
        const {u, v} = sampleWind(field, x, y);
        assert.ok(delta(lon, x) * Math.cos(y * Math.PI / 180) * u + (lat - y) * v > 0);
      }
    }
  });
}
