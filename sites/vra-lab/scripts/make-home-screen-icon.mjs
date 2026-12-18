// Renders the phone home-screen icon: assets/brand/home-screen-icon.svg → public/apple-touch-icon.png (180 × 180).
// Uses @resvg/resvg-js, which the site already depends on for its share images. Run from sites/vra-lab:
//   node scripts/make-home-screen-icon.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';

const svg = readFileSync(new URL('../assets/brand/home-screen-icon.svg', import.meta.url), 'utf8');
const png = new Resvg(svg, { fitTo: { mode: 'width', value: 180 } }).render().asPng();
writeFileSync(new URL('../public/apple-touch-icon.png', import.meta.url), png);
console.log(`apple-touch-icon.png: ${png.length} bytes`);
