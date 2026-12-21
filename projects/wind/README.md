# Wind

The latest global wind forecast on a globe you can turn, near the surface and in the jet stream, with named storms labeled. Live at [michaelzg.com/projects/wind/](https://michaelzg.com/projects/wind/).

Drag to turn the globe, scroll or pinch to zoom, and click for a reading and the streamline through that point. Zoom in and countries, oceans, seas, cities and the landmarks the notes mention are named; the starting view stays unlabeled.

**Explore** lists up to two named storms and the well-known winds the active forecast shows: gap winds such as the Tehuantepec and Papagayo winds, the Mistral, the Santa Ana winds, the trade winds, the Pacific and Atlantic storm tracks, the Southern Ocean westerlies and the jet streams. Each stop opens a card with two or three sentences and a link to an official source (the National Ocean Service, the National Weather Service, the Earth Observatory, Météo-France, the India Meteorological Department and others). The catalog is fixed, but whether a place shows, where its marker lands and the speed on its card all come from the forecast in use; a storm shows its advisory peak. A place is listed only in its season, when its wind blows the right way and hard enough, and never on a tropical cyclone, named or not. Checked against 48 archived forecasts from 2026, the list changes with the seasons as expected. Click the unit beside **Wind speed** to cycle through km/h, m/s and knots.

The arrow keys turn it, plus and minus zoom, `0` returns to the starting view, Enter reads the center, Space pauses and Escape clears a reading. With reduced motion the wind starts paused.

## How it works

- **`wind-trails.js`** draws the wind. Each frame the processor moves one head per trail through the grid. The vertex shader then traces each tail back along the same steady field and draws it as a tapered ribbon. Trails keep no history, so they are smooth at any frame rate, sharp at any zoom and complete from the first frame. Motion eases off as wind strengthens, and a tail fades once it has curled about 115°, so a storm reads as a pinwheel.
- **`globe-renderer.js`** holds the scene, the camera control, picking and the frame loop. The camera lets the surface follow the pointer, flicks coast, and zoom and reset glide. The trail count follows the globe's on-screen radius and thins itself if frames run long. Color management is off, so every color is a display value, as in a style sheet.
- **`app.js`** handles the title, the key, the toolbar, readings and storm labels. Each unit has a round color scale that the trail colors follow, so the key always reads exactly. Readings use bilinear interpolation of the same grid.
- **`atmosphere.js`** draws the sky, map, graticule and atmospheric rim. The tint beneath the trails shares the wind and color textures with the ribbons.
- **`streamline.js`** integrates the wind direction in both directions from the chosen point, up to 4,200 km each way. It stops at calm air, a tight turn, an approaching loop or the polar cutoff. **`wind-path.js`** draws the line and moving lights.
- **`highlights.js`** holds the catalog of well-known winds, each with the boxes it blows in, its direction, the speed it must reach, its season, a short note and a source. Local winds claim their spot before broad ones, and places keep apart from each other and from storms, including tight tropical spin no advisory has named yet. **`miniature.js`** traces previews in a local tangent plane.
- **`labels.js`** names places once the view zooms in. Country names come from the map; oceans, seas, landforms and cities from a short list. Labels go in order of importance, skip any that would overlap a name already placed or the page's controls, and fade in with zoom. Coastlines and borders draw above the wind so land stays readable.
- **`wind-data.js`** loads fields and storms. **`globe-geometry.js`** draws lines on the sphere.

## Data

- Winds come from the Global Forecast System, the National Weather Service's worldwide model, regridded to 1° and hosted by [Earth / Nullschool](https://earth.nullschool.net/about.html). The surface layer is 10 m above ground; the jet stream layer is where air pressure is a quarter of that at sea level, about 10 km up. `_source/server.py` decodes the upstream packed files with the standard library only.
- Storms come from the tropical cyclone vitals that started the same forecast run, from the National Hurricane Center and the Joint Typhoon Warning Center. Tropical storms and stronger are labeled, with the National Hurricane Center's own classification taking precedence, so post-tropical storms go unlabeled. Each label sits on the model's spiral and carries the advisory's peak sustained wind. Labels show only beside a field from the same run.
- The page asks for `api/<name>.json`. On the site, the deploy workflow writes these files every three hours. If they are missing, the page keeps the last field it had, or else falls back to `data/`: genuine fields from the run of October 17, 2026 at 18:00 Greenwich time, labeled "Saved copy". A field more than nine hours from now is flagged as old.

## Local dev

```bash
python3 projects/wind/_source/server.py
```

Then open <http://127.0.0.1:8766/projects/wind/>. The server serves the repository and answers `api/<name>.json` with live data, cached for 30 minutes.

To test the streamline math with synthetic fields and the two saved forecasts, run `node --test projects/wind/_source/streamline.test.mjs` from the repository root with Node 22.18+.

## Vendored

`lib/`: three.js r180 (MIT, see `LICENSE.three`), D3 7.9.0 and topojson-client 3.1.0 (ISC). `data/`: Natural Earth 1:110m land and countries, via world-atlas. The shaded relief texture is [Natural Earth 1:50m Shaded Relief](https://www.naturalearthdata.com/downloads/50m-raster-data/50m-shaded-relief/), converted from SR_50M.tif with `cwebp -q 85 -resize 4096 2048 SR_50M.tif -o data/relief.webp`.
