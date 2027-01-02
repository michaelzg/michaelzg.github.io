# Bacon and Eggs

A fire spirit keeps a skillet of bacon and eggs sizzling over a log campfire. The food, iron and wood are inked and painted like an anime cel. The fire is real light, see-through and always moving. Every so often something happens on its own. A hiker tramps past and kicks a stone out of the ring, and the fire puts it back. A family of five raccoons comes for a rasher with a different scheme each time. Sometimes the fire wins it back in a tug of war, sometimes they get away with it, and sometimes he gives it to them. In *The Firefly’s Reply*, a firefly lands on a stone and teaches the spirit how to whisper with light. In *A Little More Firewood*, a young woman sees the spirit shivering and brings him a split log. He hugs it, then reaches out to warm her hands as she kneels beside him. In *Golden Brown*, the camper turns a thick slice of sourdough over the fire, checks the colour, and spreads a curl of butter across the toast. In *A Fireside Nap*, one to four cats and dogs settle beside the warm stones. In *A Little Shelter*, an owl named Pepper warms up by the fire and shields the spirit from a gust of wind or a leaky tarp. In *The Catch of the Day*, a fish drops out of the sky into the skillet, flings breakfast all over the ground and flounders off again while the fire gapes. Then the ants come for what it left. The bottom bar groups eight visitor buttons with the weather, daylight and sound controls. Drag to orbit, pinch or scroll to zoom, tap to toss the pan. Live at [michaelzg.com/projects/baconeggs/](https://michaelzg.com/projects/baconeggs/).

## Day and night

The clearing follows your device’s local clock. Daylight starts at 6 a.m. and night starts at 6 p.m. The light changes automatically while the page is open.

Use the sun or moon in the bottom bar to switch early. Tap again to return to local time. A manual choice lasts until the next 6 a.m. or 6 p.m. change and survives reloads when local storage is available. Switching keeps the camera, weather and visitors in place. With reduced motion, the light changes instantly.

## Under the Tarp

Use the cloud in the bottom bar to choose **Clear**, **Automatic** or **Continuous Rain**. The browser remembers the choice where local storage is available. Automatic starts with 85–150 seconds of clear weather, then waits for a quiet moment. Showers last three to eight minutes, with a dry interval between them. Reduced motion starts clear and pauses automatic showers. You can still choose continuous rain, with fewer, slower drops and no extra gestures.

Each shower builds over 24 seconds. The breeze carries the steam sideways, the first drops darken the stones and a camper draws a canvas shelter overhead. The spirit can follow a heavy drip, warm his hands or close his eyes and listen. The weather continues while visitors come by and breakfast cooks. If the camper is already pulling the tarp, the next visitor waits until she lets go and the camera returns. Choosing Clear lets the shower pass over 45 seconds. Individual drips linger and the ground dries over the next few minutes.

### A Little Shelter

Tap the owl to invite Pepper. He can also visit on his own, day or night, in any weather. His visit leaves the weather alone. Turn up Action to hear his hoot and the rustle of feathers.

## Listening

Use the speaker in the bottom bar to start or mute sound. The mixer beside it lets you adjust music, the campfire and pan, rain, and action sounds separately, even while muted. For just fire and cooking, set Music, Rain and Action to zero. The browser remembers those levels where local storage is available. Each page load starts silent.

Once enabled, the background loops play on the Web Audio clock, so changing tabs can pause drawing and guest events while the music and fire continue. Muting fades the mix and suspends the audio context. Mobile browsers can also suspend playback when the device locks.

Rain sounds load when weather and sound are both active. Forest rain, wind in the leaves, drips and crickets have separate loop lengths and slow changes in volume. The shelter brings a second, muffled layer of rain forward. Cue 28 plays a louder drop when water hits the ground. The music recedes slightly during a shower, and insects return while the stones dry.

## Architecture

```
_source/blender/*.py ──Blender──▶ _source/models/*.glb ──_source/pack.py──▶ models/*.bin ──┐
_source/rust/ ──cargo + wasm-bindgen──▶ pkg/ ─────────────────────────────────────────────┴──▶ index.html (one WebGL2 canvas)
```

- **Packed models (`models/*.bin`).** `pack.py` rounds the Blender exports to small whole numbers and stores each vertex as its step from the one before, which gzip shrinks to about a quarter. The grid is fine enough that frames look the same, and the parts of a mesh share one, so seams stay shut. The `.glb` files stay in `_source/models/`. The tests compare both, so they fail if a model is exported without being packed.
- **Models (`campfire.glb`).** `campfire.py` builds everything from code: skillet, three rashers, three eggs with yolks, the shell used for falling eggs, two split logs, coals, stones and ground. There are no textures. Material names pick the shader, and UVs carry its data (along and across a rasher, distance to an egg's edge). The fire spirit isn't a mesh.
- **Models (`visitors.glb`).** `visitors.py` builds whoever turns up: one hiking boot and a trouser leg, and the raccoon, whose parts are in `raccoon.py`. The renderer mirrors the boot, ear and hand for the other side. It extends the trouser legs to the hips, bends the raccoon’s arms and tail along curves, and draws the one raccoon five times over at different sizes, builds and shades for the family. The page loads this file after the fire is burning, and the scene works without it.
- **Models (`camper.glb`).** `camper.py` builds the kneeling figure. The hiker uses the same head, coat, arms and hands above the walking legs. If this file is unavailable the page hides the hiker, firewood and toast buttons and pitches the shelter without the camper. The hand has separate shape keys for releasing the wood and warming up by the fire. The renderer mirrors the hand for the second palm, turns each wrist with its forearm and bends the sleeves at the elbows to keep the arms the same length. `camper_head.py` sculpts the portrait, coordinates the smile and blink, and bakes the shadows between the white locks. Its input `camper_face.json` contains the cropped facial topology and eyelid and lip loops adapted from `GEO-body_female_stylized` in [Blender Studio’s Human Base Meshes 1.4.1](https://www.blender.org/download/demo-files/) (CC0). No external model download is needed to rebuild it.
- **Models (`toast.glb`).** `toast.py` gives the camper five poses to grip the fork, support the board, guide the knife, touch the crust and lift the toast. It models the crust and both cut surfaces separately, including the pockets the melted butter runs into. Its poses are independent of `camper.glb`.
- **Models (`pets.glb`).** `pets.py` sculpts the heads, ears, noses and whiskers. The eyes and markings follow each face as it turns. The renderer mirrors one ear of each animal and moves the pair independently.
- **Models (`owl.glb`).** `owl.py` sculpts the facial discs, brow tufts, beak, down, toes and a fan of overlapping flight feathers. One foot and one wing are mirrored in the renderer.
- **Renderer (Rust compiled to wasm).** It drives raw WebGL2 through `web-sys`, with no JS framework:
  - `lib.rs`: app state, loading, input and visitors. With `animate.rs`, this covers the orbit camera, the pan toss with per-item flips, sloshing yolks, flame arms that catch and feed food, chewing, and breakfast falling from above once the pan is empty. `App::frame` runs one step of both modules below.
  - `animate.rs`: one frame of movement, in the order `update` calls it: logs, head, body, eyes, moods, fire, pan, arms, food.
  - `render.rs`: one frame of drawing, with a method for each pass.
  - `guest.rs`: what all events have in common, and the list of them. See Events.
  - `hiker.rs` rolls each boot along the tread, lowers the hips to stay within reach of both ankles and solves the knees. One pose drives the walking figure, its ink and its shadow. The stone tumbles from the tip of the boot before the fire sets it back.
  - `thief.rs` directs the raccoons’ visit, which runs about 35 to 65 seconds, and remembers what they have tried and what they left behind. `thief/script.rs` is the screenplay: it puts a new one together for each visit from a roll of the dice. `thief/play.rs` is the acting, and works out where everyone is, what they hold and where they look at any moment. `thief/rig.rs` poses one raccoon of any size, `thief/heist.rs` is the mother’s reach into the pan and the tug of war, and `thief/swag.rs` with `swag.glsl` builds and paints what they bring, so there is nothing more to download. Eyes, coat, ink and shadow fade together as each one leaves the clearing.
  - `firefly.rs`: the 18-second visit, including the flight, the matching pairs of pulses and the distant replies.
  - `beetle.rs`: the firefly mesh, folding wings and glow shaders.
  - `firewood.rs` coordinates the camper, the moving split, both flame hands and the spirit’s acting over 24 seconds. It also keeps the coals and wood ageing between visits.
  - `charcoal.rs` cuts the two original log meshes into closed pieces at load time. Each piece keeps its bark, end grain and split face. Cracks heat before the unsupported sections tilt, drop and settle. Their contact frames drive the ash and charcoal sounds. The same transforms feed colour, ink and shadow passes.
  - `toast.rs` directs the camper’s 40-second visit. `toast.glsl` paints the bread, browning, three strokes of butter, wood and metal.
  - `pets.rs` choreographs the 60-second visit. `pets/lineup.rs` shuffles group sizes, coats and resting spots. `pets/coat.rs` builds the moving bodies around the spine, legs and tail. The shadow, ink and colour passes share the same pose. `pets.glsl` paints the coats, eyes and closing lids.
  - `camper.rs` loads the camper and shares the portrait, coat, sleeves and hand poses across the hike, firewood, toast and tarp sequences. Each grip sets a wrist position. The elbow joins it to the shoulder while the fingertips stay on the prop.
  - `owl.rs` stages the 40-second visit on a foreground stone. `owl.glsl` paints the facial discs, amber eyes and wet and dry feathers. The outer wing bends in the vertex shader for the shadow, ink and colour passes. Its contact point anchors the dip in the tarp, falling bead and splash in world space.
  - `fish.rs` stages the 30-second visit: one list of hops for the fish, one list of flying food, and the spirit’s moods, gaze and the camera, all functions of time. `fish/body.rs` builds seven species (trout, koi, bluegill, pufferfish, catfish, goldfish and clownfish) from a profile and fins in code, each on its first visit, so there is no model to download. `fish.glsl` paints the coats, scales, sear marks and eyes.
  - `ants.rs` holds the food on the ground and the ants that eat it. Each piece gets its own trail round the fire and a file of ants that walk in, line up along one edge, chew and carry crumbs home until it’s gone. `bitten` in `shaders.rs` cuts the bites out of the food and its ink line. The ants are one small mesh drawn with instancing, and their legs move in the vertex shader.
  - `weather.rs` tracks a shower on its own clock, including the drying period and the spirit’s idle gestures. Cooking and visitors take precedence over those gestures.
  - `tarp.rs` pitches the flysheet and animates its folds, rolled corner and tension lines. The same low hem guides the camper’s grip and the drops collecting there. The canvas becomes translucent while the camper is visible and cuts away as the orbit passes overhead.
  - `rain.rs` places the drops in world space and tests landings against the triangles of the stones. One instanced draw handles streaks, dark spots, crowns, drips and ripples. The existing ground and stone shaders handle the water, reflections and haze. `grove.rs` plants two rings of trees with flared roots and crowns about three to four times the height of the standing camper.
  - `dust.rs`: the dust that boots and stones kick up.
  - `face.rs`: the expressions. Each mood is one set of numbers for eyes, brows, mouth and marks. To add one, extend `Mood` and `Expr::of`.
  - `flame.rs`: the fire, from its noise texture to the pass that lays it over the scene and draws his face.
  - `light.rs` blends daylight and moonlight. Both use the same shadow maps (one for the camp, one that follows whoever is visiting) and a brush-stroke texture.
  - `shaders.rs`: the GLSL, one shader per thing (bacon, egg white, yolk, iron, grease, wood, ground, boots, fur, dust), the drawing of the face, plus ink, steam, particles and the film finish.
  - `gfx.rs`: WebGL helpers. Shaders all start compiling at once and are checked when first used, so the browser can build them in parallel. Also multisampling with a separate glow buffer, and depth that later passes can read.
  - `assets.rs`: reads the packed models.
  - `fx.rs`: CPU particles.
- **Fire.** One heat field makes everything that burns: his body, the tongues round the skillet, the small flames feeding on the logs, and his arms.
  - *Shape.* The field rides on noise that speeds up as it climbs, so flames stretch, pinch and tear loose. Tongues follow the creases of that noise, which run upward and end in points.
  - *Light.* Each ray adds up the light it passes through (`march_fs`), so thin fire is see-through and only its heart is solid. It stops at the scene's depth, so flames wrap the iron and the food.
  - *Cost.* It is marched at half size on dense screens, never more than about 700,000 pixels, with scattered starting depths. Each frame is mixed into the last, which hides the scatter and gives motion blur. The mix restarts when the camera moves more than a little.
  - *Face.* It is drawn at full size on a smooth form just inside the fire, so it never warps, and it turns to follow the camera.
  - *Arms.* They are rooted inside his body and share its heat field, so there is no seam. When he eats, the elbow swings out and the hand stops beside his mouth, clear of his face.
- **Flicker.** `gust` sets how high the fire reaches and `flicker` how bright it burns. The wood, ground and iron are lit by the same flicker.
- **Food.** On impact, each new egg white spreads for 550 ms. Its child yolk compensates for the parent scale and settles over 650 ms. Contact with the skillet controls each piece's foam, the grease beads on each rasher, and the intensity of the frying sound. Tall flips ease the camera up and back only if the arc needs room.
- **Audio.** `sound.js` loads compressed audio from `audio/` on the first speaker press. The original instrumental, fire and sizzle have crossfaded loop points and different lengths. `moments.mp3` holds one-second effects in the bit order of `mod sound` in `lib.rs`, followed by alternate boot, egg, bite and paw sounds. Each frame drains `App.take_sounds()`, even when muted, and `App.sizzle()` reports the pan's contact level. The recorded loops and samples were generated with OpenAI Sound and edited for the scene. The mixer synthesizes the firefly event’s puff and two glints on the Action channel. Their cue bits 14 and 15 are independent of the alternate sample slots. `firewood.mp3` holds seven 1.5-second cells from OpenAI Sound. Bits 16 through 21 trigger sleeve rustle, charcoal, wood contact, embers, ignition and sigh on the Action channel. The last cell is a second sleeve take. `toast.mp3` uses ten 1.5-second cells. Bits 22 through 27 trigger dry crackle, crumbs, board contact, knife strokes, setting down the knife and lifting the toast. The last four cells vary the crackle, crumbs and knife strokes. The mixer synthesizes Pepper’s hoot and feather rustle on the Action channel using bits 29 and 30, and the fish’s wet slap using bit 31. Bump the audio URL version in `sound.js` when replacing clips and its import version in `index.html` when changing the mixer.
- **Events.** With no button pressed they come by themselves in random order, though never the same one three times running. The first comes 11 to 26 seconds in, and each later one 18 to 60 seconds after the last has finished. None starts while he is eating, just after a toss, or while someone is dragging, and none start unasked under `prefers-reduced-motion`.
  - *Buttons.* Each event has an icon in the bottom bar of `index.html`, in the order `guest.rs` numbers them. Pressing one calls `App.send_for`. The event starts at once or waits for the current visitor to finish. The icon pulses while its event waits and glows while it plays. Normally the buttons appear when the `visitors` model arrives. With reduced motion they appear straight away and the visitor models load on the first press.
  - *Timeline.* Each `Visit` (hiker), `Raid` (raccoon), `Reply` (firefly), `Gift` (firewood), `Toast` (Golden Brown), `Nap` (pets) or `Shelter` (Pepper) works out every pose, hand, gaze and mood from the seconds since it began, so any moment can be drawn on its own.
  - *Cues.* Each step forward reports what just happened as a list of `Cue`s: footfalls, a kick, hot fat jumping. `App::step_visit` turns those into dust, grit, bootprints, sparks and a rattle of the pan.
  - *Raccoons.* Ma, Pa and three kits come for the first rasher left in the pan. They have four plans, and never try the same one twice running. In the tug of war everyone grabs the tail in front. In the decoy the smallest shows the fire a present while Ma goes round the other side. In the third Pa has made a fishing rod, and in the last they simply ask, and trade. They get the bacon about half the time: they steal it, or it goes wrong and the fire takes pity on them. They never go without three times in a row, or get it four. Who arrives first, what they bring and what they do with the bacon afterward vary too. Pa’s marshmallow may end up black. The fire uses up a pine cone or a strawberry, but a daisy, a spoon or a toadstool stays by the stones until the page is reloaded, in one of five places. A tap before anyone has the bacon scares them all off. If they are sent for when the bacon is gone, more falls from above first.
  - *Firefly.* The insect picks a foreground stone clear of the handle when the event starts. Its landing point comes from the top of the mesh. The fingers and oversized puff use the fire’s heat field. The green and gold lights reflect off the ring and skillet. Two dozen fireflies answer in staggered groups beyond the stones.
  - *Firewood.* The log nearer the viewer crumbles into its bed of coals. Its replacement stays in the same slot, slowly shrinking and charring for 210 seconds from ignition before the scheduler can offer wood again. A button press can bring the camper back sooner. Each bed reuses two sets of fragment transforms. The last coals can cool in place under the new split even on an immediate replay.
  - *Golden Brown.* The fork enters on the side clear of the handle. Both faces brown gradually, with extra heat over the flame fingers and a final pass at one corner. The toast settles on the board before the tines pull free. The knife movement, butter tracks and scrape cues follow the same three strokes. The supporting wrist dips with the weight of the toast and the pressure of the knife. The fingertips curl under the crust as it lifts. The other hand supports the board while the utensils rest on a tray. A missing `toast` model hides just this button.
  - *A Fireside Nap.* Press the paw to invite one to four pets. Each set of 14 visits includes every combination of cats and dogs, from a lone cat to four dogs. The group size changes every time. The 11 cat coats and 6 dog coats rotate independently, with no duplicates in a group. When several pets visit, the two in front touch noses. A third pet sits and nods off, and a fourth can curl up on the opposite side. They doze together for about 36 seconds, breathing gently and flicking an ear. The spirit falls asleep too. Each group picks a new spot and stays there as you orbit. With reduced motion the camera cuts to a still view for the visit. If the `pets` model fails to load, only the paw disappears.
  - *A Little Shelter.* Pepper waddles in, shakes dust or rain off his feathers and warms up beside a flame hand. In dry weather he braces one wing against a gust. In rain he catches a drop from the tarp. Then the pair close their eyes together. Reduced motion uses a still camera, gentler shivering and fewer droplets. A missing `owl` model hides just the owl and cancels any pending invitation.
  - *The Catch of the Day.* Species are dealt from a shuffled bag so none repeats until all have been, and the coat, size and the side it leaves by are random. The fish empties the pan. All six pieces end up on the ground outside the stones, one egg after riding along on its head, and the ants take it from there. They stay until the last piece is gone, which is some time after the fish and may overlap the next visitor. If he has eaten too much of it, a press of the button drops in fresh food first. When it has gone, a fresh breakfast falls in as it does after a meal. Taps are ignored during the visit because the pan is moving.
  - *Camera.* `frame_radius` fits the visitor and campfire to the current orbit and aspect ratio. The camera follows the hiker’s path through the crossing and moves closer again for the stone repair. For firewood and toast, reduced motion uses one still composition for the whole visit.
  - *Adding one.* Give it a file like `thief.rs`, a variant in `Guest`, a start in `next_guest`, and a button.
  - *Testing.* Once both the `visitors` and `camper` models have loaded, `App.debug_visit(1)` starts a hiker walking right, `debug_visit(-1)` left, and `debug_visit(0)` the raccoons. `App.debug_raid(plan, ending, luck)` picks their plan (0 tug of war, 1 decoy, 2 fishing, 3 trade) and how it ends (0 they win, 1 they lose, 2 he takes pity), and the third number varies the rest. Call `App.send_for(2)` to queue the firefly, `App.send_for(3)` for firewood, `App.send_for(4)` for Golden Brown, `App.send_for(5)` for A Fireside Nap `App.send_for(6)` for A Little Shelter or `App.send_for(7)` for The Catch of the Day. `App.debug_fish(n)` brings a particular species, in the order of `SPECIES`, at once. Orbit to the other side after the hug and request another log to check both beds.
- **Frame.** Shadow map, then opaque cels and their ink, then the MSAA resolve of colour, glow and depth, then the fire and face, then steam and particles, then bloom and the film finish (halation and a little grain). Every frame is drawn, and `index.html` holds fast screens to about 60 a second.
- **Page.** `index.html` loads `pkg/hearth.js`, the wasm and the model, all relative to this folder. It forwards pointer, wheel and resize events and calls `App.frame(dt)` from `requestAnimationFrame`. The `visitors`, `camper`, `toast`, `pets` and `owl` models load independently after the first frame or on demand with reduced motion. It has no external dependencies. Cloudflare and browsers keep scripts and images for four hours, so when `pkg/hearth.js`, a model or the thumbnail changes, raise the `?v=` in `index.html` or `_data/projects.yml`.

## Checking visitor motion

Run `cargo test --locked` from `_source/rust`. The tests sample full walks in both directions, compare contact against the exported soles and stones, check arm and leg connections, measure hand size and grip clearance against the exported meshes, and project visitors into portrait, square and landscape frames. For the raccoons, they play through 120 versions of the visit and check that nobody jumps, slides, floats or walks through the fire or each other, and that the bacon and the presents never hang in the air or vanish. The tree tests measure the actual strips sent to WebGL.

For a visual check, try Day mode and send the hiker past the fire. Watch the approach, the stumble and the exit, then orbit while the stone is being put back. Repeat in portrait and switch to night mid-stride. Check the camper’s grip during the log lift, toast turn and tarp pull. The head, sleeves, hands and boots should enter and leave together. For the animal visits, check the paws and tails from the side as they cross the edge of the clearing.

## Performance

In headless Chrome on one Mac, the median time to draw and read back a frame was 9 ms at 1280×800, 14 ms at the 3-megapixel cap `index.html` sets, and 7 ms at the 1.2-megapixel phone cap. Events add up to 2.5 ms, except the five raccoons, which add up to 4 ms at the 3-megapixel cap. Moving the camera makes no difference, because the fire is redrawn every frame anyway. Results are device-specific.

Rain uses a fixed budget of 2,100 active drops including their impacts. The rate drops on small screens, coarse pointers and devices with at most four logical CPUs, and adapts to slow frames. The weather shares the existing multisampled depth and colour targets.

For timing checks on an App instance, `set_weather(0)` selects Clear, `set_weather(1)` selects Automatic and `set_weather(2)` selects Continuous Rain. `debug_advance(seconds)` simulates up to ten minutes per call without intermediate drawing. Use `frame(dt)` to render the result. `rain_intensity()`, `rain_cover()` and `rain_wetness()` report the shower, canopy and retained water independently, each from zero to one. A heavy impact sets sound cue bit 28.

Particle uploads use a temporary view of wasm memory. The page fetches the model alongside wasm initialization.

## Local dev

Prerequisites:

- Rust, with `rustup target add wasm32-unknown-unknown`.
- `wasm-bindgen-cli` 0.2.100, which must match the crate: `cargo install wasm-bindgen-cli --version 0.2.100`.
- Python 3.
- Blender 4.2 or later, only if you change a model. On macOS the binary is `/Applications/Blender.app/Contents/MacOS/Blender`.

From this folder:

```bash
# check the food, visitor and render-size regressions without a browser
(cd _source/rust && cargo test --locked)

# rebuild the wasm after editing _source/rust
(cd _source/rust && cargo build --release --target wasm32-unknown-unknown)
wasm-bindgen --target web --no-typescript --out-dir pkg _source/rust/target/wasm32-unknown-unknown/release/hearth.wasm

# rebuild models after editing their scripts (camper.py, toast.py, pets.py and owl.py write only their .glb files)
blender -b --factory-startup --python _source/blender/campfire.py
blender -b --factory-startup --python _source/blender/visitors.py
blender -b --factory-startup --python _source/blender/camper.py
blender -b --factory-startup --python _source/blender/toast.py
blender -b --factory-startup --python _source/blender/pets.py
blender -b --factory-startup --python _source/blender/owl.py

# then pack them for the page
python3 _source/pack.py

# preview on its own at http://localhost:8000/
python3 -m http.server 8000
```

To preview it inside the blog, run `make serve` from the repo root and open http://localhost:4000/projects/baconeggs/.

Jekyll skips `_source/` because of the leading underscore. The page needs `index.html`, `sound.js`, `audio/`, `pkg/` and `models/`. On deploy, `.github/workflows/pages.yml` runs the tests and rebuilds `pkg/` from the Rust source before building the site. A failing test stops the deploy. CI has no Blender, so commit both the `.glb` and the packed `.bin` whenever you rebuild a model.
