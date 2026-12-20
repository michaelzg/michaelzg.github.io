import {sampleWind} from './wind-data.js';

// A small tangent-plane view of the same field and speed scale as the globe.
export function drawMiniature(canvas, grid, [lon, lat], palette, maxSpeed) {
  canvas.width = canvas.height = 144;
  const ctx = canvas.getContext('2d');
  ctx.translate(72, 72);
  const sky = ctx.createRadialGradient(0, 0, 0, 0, 0, 72);
  sky.addColorStop(0, '#0e3451');
  sky.addColorStop(1, '#09192c');
  ctx.fillStyle = sky;
  ctx.fillRect(-72, -72, 144, 144);
  ctx.lineCap = 'round';

  const interpolate = window.d3.piecewise(window.d3.interpolateRgb, palette);
  const colors = Array.from({length: 64}, (_, i) => interpolate(i / 63));
  const scale = Math.min(grid.level === 'jet' ? 18 : 7, 89 - Math.abs(lat)) / 72;
  const stretch = Math.cos(lat * Math.PI / 180);

  // Scatter heads with the golden angle so repeated draws keep the same pattern.
  for (let i = 1; i <= 320; i++) {
    const angle = i * 2.399963, radius = 90 * Math.sqrt(i / 320);
    let x = radius * Math.cos(angle), y = radius * Math.sin(angle);
    for (let j = 0; j < 14; j++) {
      const wind = sampleWind(grid, lon + x * scale / stretch, lat - y * scale);
      if (!wind || wind.speed < .3) break;
      const speed = Math.min(1, wind.speed / maxSpeed);
      const taper = 1 - j / 14;
      ctx.strokeStyle = colors[Math.round(63 * speed)];
      ctx.globalAlpha = taper;
      ctx.lineWidth = (.6 + 2.4 * taper) * (.7 + .5 * speed);
      ctx.beginPath();
      ctx.moveTo(x, y);
      // Backtrack from the bright head against the flow. Canvas y increases south.
      const step = (1.6 + 2.4 * Math.sqrt(speed)) / wind.speed;
      x -= wind.u * step;
      y += wind.v * step;
      ctx.lineTo(x, y);
      ctx.stroke();
    }
  }
}
