# Merry Christmas

The website serves the files in `christmas/` at `/christmas/`. Jekyll skips
this source folder. From the repository root, run
`python3 -m http.server 4087 --bind 127.0.0.1` and visit
[the card](http://127.0.0.1:4087/christmas/).

Blood draws the cover, Starship landing and stationery in an RGBA8 buffer.
The opening pays tribute to the [Flight 16 catch](https://www.spacex.com/launches/starship-flight-16/).
`starship.blood` defines the touchdown, power and message timing in milliseconds.
Close and reopen to replay. Paused and reduced-motion modes skip the descent.

The browser displays the pixels, plays the optional chiptune and supplies
accessible text and controls. Edit the message in `christmas/index.html`.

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

[Jersey 10](https://fonts.google.com/specimen/Jersey+10) is distributed
under the SIL Open Font License in `../OFL.txt`.
