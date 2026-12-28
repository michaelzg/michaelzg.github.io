# Bacon and Eggs

A fire spirit keeps a skillet of bacon and eggs sizzling over a log campfire. The food, iron and wood are inked and painted like an anime cel; the fire is real light, see-through and always moving. Every so often something happens on its own: a hiker tramps past, kicks a stone out of the ring, and the fire puts it back. Drag to orbit, pinch or scroll to zoom, tap to toss the pan. Live at [michaelzg.com/projects/baconeggs/](https://michaelzg.com/projects/baconeggs/).

## Architecture

```
_source/blender/campfire.py ──▶ campfire.blend, campfire.glb ───┐
_source/blender/visitors.py ──▶ visitors.blend, visitors.glb ───┤
_source/rust/ ──cargo + wasm-bindgen──▶ pkg/ ───────────────────┴──▶ index.html (one WebGL2 canvas)
```

- **Models (`campfire.glb`).** `campfire.py` builds everything from code: skillet, three rashers, three eggs with yolks, the shell used for falling eggs, two split logs, coals, stones and ground. There are no textures. Material names pick the shader, and UVs carry its data (along and across a rasher, distance to an egg's edge). The fire spirit isn't a mesh.
- **Models (`visitors.glb`).** `visitors.py` builds whoever passes by, so far one hiking boot and a trouser leg; the renderer mirrors the boot for the other foot. The page loads this file after the fire is burning, and the scene works without it.
- **Renderer (Rust compiled to wasm).** It drives raw WebGL2 through `web-sys`, with no JS framework:
  - `lib.rs`: app state and animation. This covers the orbit camera, the pan toss with per-item flips, sloshing yolks, flame arms that catch and feed food, chewing, and breakfast falling from above once the pan is empty. It also holds the render loop.
  - `hiker.rs`: the passing hiker, from footfalls to the fire setting the stone back. See Events.
  - `dust.rs`: the dust that boots and stones kick up.
  - `face.rs`: the expressions. Each mood is one set of numbers for eyes, brows, mouth and marks. To add one, extend `Mood` and `Expr::of`.
  - `flame.rs`: the fire, from its noise texture to the pass that lays it over the scene and draws his face.
  - `light.rs`: the moonlight's shadow maps (one for the camp, one that follows the hiker) and a brush-stroke texture.
  - `shaders.rs`: the GLSL, one shader per thing (bacon, egg white, yolk, iron, grease, wood, ground, boots, dust), the drawing of the face, plus ink, steam, particles and the film finish.
  - `gfx.rs`: WebGL helpers, including multisampling with a separate glow buffer, and depth that later passes can read.
  - `assets.rs`: the GLB loader.
  - `fx.rs`: CPU particles.
- **Fire.** One heat field makes everything that burns: his body, the tongues round the skillet, the small flames feeding on the logs, and his arms.
  - *Shape.* The field rides on noise that speeds up as it climbs, so flames stretch, pinch and tear loose. Tongues follow the creases of that noise, which run upward and end in points.
  - *Light.* Each ray adds up the light it passes through (`march_fs`), so thin fire is see-through and only its heart is solid. It stops at the scene's depth, so flames wrap the iron and the food.
  - *Cost.* It is marched at half size on dense screens, never more than about 700,000 pixels, with scattered starting depths. Each frame is mixed into the last, which hides the scatter and gives motion blur. The mix restarts when the camera moves more than a little.
  - *Face.* It is drawn at full size on a smooth form just inside the fire, so it never warps, and it turns to follow the camera.
  - *Arms.* They are rooted inside his body and share its heat field, so there is no seam. When he eats, the elbow swings out and the hand stops beside his mouth, clear of his face.
- **Flicker.** `gust` sets how high the fire reaches and `flicker` how bright it burns. The wood, ground and iron are lit by the same flicker.
- **Events.** The first hiker comes 14 seconds in, or 6 seconds after `visitors.glb` arrives if that is later. After that one comes 38 to 70 seconds after the last has finished, alternating direction. One never starts while he is eating, just after a toss, or while someone is dragging, and none start under `prefers-reduced-motion`.
  - *Timeline.* A `Visit` works out feet, stone, hand, gaze and mood from the seconds since it began, so any moment can be drawn on its own. Times are counted from the kick.
  - *Cues.* `Visit::step` reports each footfall, push-off, kick and knock as a `Cue`. `lib.rs` turns those into dust, grit, bootprints, sparks and a rattle of the pan.
  - *Camera.* It eases back and toward the stone while the hiker is about, further on tall screens (`framing`).
  - *Testing.* `App.debug_visit(1)` starts one walking right, `debug_visit(-1)` left.
- **Frame.** Shadow map, then opaque cels and their ink, then the MSAA resolve of colour, glow and depth, then the fire and face, then steam and particles, then bloom and the film finish (halation and a little grain). Every frame is drawn, and `index.html` holds fast screens to about 60 a second.
- **Page.** `index.html` loads `pkg/hearth.js`, the wasm and the model, all relative to this folder. It forwards pointer, wheel and resize events and calls `App.frame(dt)` from `requestAnimationFrame`. `visitors.glb` follows once the first frame is up. It has no external dependencies. Cloudflare and browsers keep scripts and images for four hours, so when `pkg/hearth.js` or the thumbnail changes, raise the `?v=` in `index.html` or `_data/projects.yml`.

## Performance

In headless Chrome on one Mac, the median time to draw and read back a frame was 10 ms at 1280×800, 15 ms at the 3-megapixel cap `index.html` sets, and 7 ms at the 1.2-megapixel phone cap. A passing hiker adds 1 to 2.5 ms. Moving the camera makes no difference, because the fire is redrawn every frame anyway. Results are device-specific.

Particle uploads use a temporary view of wasm memory. The page fetches the model alongside wasm initialization.

## Local dev

Prerequisites:

- Rust, with `rustup target add wasm32-unknown-unknown`.
- `wasm-bindgen-cli` 0.2.100, which must match the crate: `cargo install wasm-bindgen-cli --version 0.2.100`.
- Python 3.
- Blender 4.2 or later, only if you change the model. On macOS the binary is `/Applications/Blender.app/Contents/MacOS/Blender`.

From this folder:

```bash
# rebuild the wasm after editing _source/rust
(cd _source/rust && cargo build --release --target wasm32-unknown-unknown)
wasm-bindgen --target web --no-typescript --out-dir pkg _source/rust/target/wasm32-unknown-unknown/release/hearth.wasm

# rebuild the models after editing a script (each overwrites its own .blend and .glb)
blender -b --factory-startup --python _source/blender/campfire.py
blender -b --factory-startup --python _source/blender/visitors.py

# preview on its own at http://localhost:8000/
python3 -m http.server 8000
```

To preview it inside the blog, run `make serve` from the repo root and open http://localhost:4000/projects/baconeggs/.

Jekyll skips `_source/` because of the leading underscore, so only `index.html`, `pkg/` and the `.glb` files are published. On deploy, `.github/workflows/pages.yml` rebuilds `pkg/` from the Rust source before building the site. CI has no Blender, so commit `campfire.glb` and `visitors.glb` whenever you rebuild them.
