// Refresh the social preview and make one portable, offline copy of the card.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const read = name => readFileSync(new URL('../' + name, import.meta.url));
const data = (name, type) => 'data:' + type + ';base64,' + read(name).toString('base64');

const { instance } = await WebAssembly.instantiate(read('card.wasm'));
const wasm = instance.exports;
wasm.__wasm_call_ctors?.();
const size = 400 * 216;
const ptr = wasm.blood_alloc(size * 4, 16) >>> 0;
if (!ptr) throw new Error('Could not allocate preview');
wasm.frame(ptr, size, 400, 216, 17, 0, 0);
const preview = execFileSync('ffmpeg', [
  '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgba', '-s', '400x216',
  '-i', '-', '-vf', 'scale=iw*3:ih*3:flags=neighbor', '-frames:v', '1',
  '-f', 'image2pipe', '-vcodec', 'png', '-',
], { input: new Uint8Array(wasm.memory.buffer, ptr, size * 4) });
writeFileSync(new URL('../winter.png', import.meta.url), preview);

const styles = read('card.css').toString();
const script = read('card.js').toString()
  .replace('./music.js', data('music.js', 'text/javascript'))
  .replace(/card\.wasm(?:\?v=\d+)?/, data('card.wasm', 'application/wasm'));
const html = read('index.html').toString()
  .replace(/<link rel="stylesheet" href="card\.css(?:\?v=\d+)?">/, () => `<style>\n${styles}</style>`)
  .replace(/<script type="module" src="card\.js(?:\?v=\d+)?"><\/script>/, () => `<script type="module">\n${script}</script>`)
  .replace(/src="winter\.png(?:\?v=\d+)?"/, `src="${data('winter.png', 'image/png')}"`);
writeFileSync(new URL('Merry-Christmas.html', import.meta.url), html);
