# A Christmas Delivery · Source

[Open the Christmas card](https://michaelzg.com/christmas/)

[![A sleigh flies past the moon. Santa dives into the chimney as Starship lights the Christmas tree.](./Starship-preview.gif)](https://michaelzg.com/christmas/)

## How it works

The website serves the files in `christmas/` at `/christmas/`. Jekyll skips
this source folder. From the repository root, run
`python3 -m http.server 4087 --bind 127.0.0.1` and visit
[the card](http://127.0.0.1:4087/christmas/).

Blood draws the cover, sleigh, Starship landing and greeting in an RGBA8 buffer.
The opening pays tribute to the [Flight 16 catch](https://www.spacex.com/launches/starship-flight-16/).
`starship.blood` defines the touchdown, power and message timing in milliseconds.
`sleigh.blood` tracks the sleigh from the moment you open the card through
Santa’s flip and final kick. `scene.blood` combines both sequences.
Close and reopen to replay. Paused and reduced-motion modes skip to the final scene.

The browser displays the pixels, plays the optional chiptune and supplies
accessible text and controls. Edit the message in `christmas/index.html`.

## Property tests

[Five properties](./property_tests.blood) use only Blood’s standard library.

- Custom `std.Draw` viewports and `@derive(std.Draw)` animation cues test fresh vs. reused frames, message timing, and tree power.
- Sampling a single pixel column tracks Starship’s contact with the button. Two sleigh laps check offscreen wrapping.
- `std.Tape.vec` generates overlapping shapes to check clipping and draw order against a geometric model. A separate property checks blending and RGBA packing.

```sh
blood test -k property --seeds 256
blood test -k "property clipped" --fuzz 1000
```

[Replay a failure](https://github.com/anomalyco/blood/blob/v0.0.20/docs/guide/testing.md) with the printed `--replay` command. Tape tests also shrink the failing input.

## Rebuild

From this directory, use [Blood](https://blood-lang.org/) 0.0.20, Clang with
a WebAssembly target, and wasm-ld. Set `BLOOD_CC` and `BLOOD_WASM_LD` to their
executable paths if needed. Apple's system Clang lacks the Wasm target.

```sh
blood check
blood test
blood lint
blood build card --target wasm32-unknown-unknown --emit cdylib --opt s -o ../card.wasm
node export.mjs
```

The export uses Node 22 and FFmpeg. It renders `../winter.png` from the
compiled cover and creates `Merry-Christmas.html`, a standalone copy you
can open offline. Keep the Wasm and preview in version control.

## Lettering

The greeting uses hand-drawn pixel capitals in `title.blood`. The buttons,
message and credit use Snowpost, an original bitmap design for this card.
Its WOFF2 data is embedded in `card.css`. To change the glyphs, edit
`snowpost.py` and run it with Python 3, fontTools and Brotli installed.
Run `node export.mjs` again to refresh the offline copy.
