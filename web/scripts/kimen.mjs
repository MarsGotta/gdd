// Draws the canvas's controls with Kimen components.
//
// The canvas draws its toggles, switches and code blocks with its own classes (.g-pk, .l-sw…). The
// site writes the same pages with Kimen's components, and src/gdd-kimen.css gives them the canvas's
// look through component tokens. Links keep the canvas's own markup, buttons that lead somewhere
// included: Kimen draws its links only once its script has run, and a page must lead on without
// scripts. So does the header, which GDD builds outside Kimen. The canvas's script
// (assets/lienzo.js) keeps filling the same templates; it writes selected and checked as "true"
// or "false", and Kimen reads "false" as off.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as cheerio from 'cheerio';

const modulos = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'node_modules', '@kimen');
export const VERSION_KIMEN = JSON.parse(fs.readFileSync(path.join(modulos, 'elements/package.json'), 'utf8')).version;
// Under /assets, which is cached for a year: a new version of Kimen is a new address.
const CARPETA = `kimen-${VERSION_KIMEN}`;
const COMPONENTES = ['ki-button', 'ki-icon', 'ki-switch', 'ki-code-block'];
const ICONOS = ['pause', 'play'];

// --- The page: the canvas's controls, as Kimen components ----------------------------------
const escapar = (v) => v.replace(/&/g, '&amp;').replace(/"/g, '&quot;');
// Attributes the canvas's script needs (its data-dc-* templates and handlers) travel with the element.
const llevar = ($el, fuera = []) => Object.entries($el.attr())
  .filter(([k]) => !['class', 'type', 'role', ...fuera].includes(k))
  .map(([k, v]) => (v === '' ? ` ${k}` : ` ${k}="${escapar(v)}"`))
  .join('');
const clases = ($el, propias, nueva = '') => {
  const todas = [nueva, ...($el.attr('class') || '').split(/\s+/).filter((c) => c && !propias.includes(c))].filter(Boolean);
  return todas.length ? ` class="${todas.join(' ')}"` : '';
};
// The canvas marks a toggle with aria-pressed or aria-checked; Kimen, with selected or checked.
const estado = ($el, aria, propio) => `${$el.attr(aria) === 'true' ? ` ${propio}` : ''}${llevar($el, [aria]).replace(` data-dc-${aria}=`, ` data-dc-${propio}=`)}`;

export const conKimen = (marcado) => {
  const $ = cheerio.load(marcado, null, false);

  // Small toggles: pause and play, Vale and No vale.
  $('button.g-ghost').each((_, el) => {
    const $el = $(el);
    const dentro = $el.html()
      .replace(/<svg class="g-ic when-off"[\s\S]*?<\/svg>/, '<ki-icon slot="start" name="pause" class="when-off"></ki-icon>')
      .replace(/<svg class="g-ic when-on"[\s\S]*?<\/svg>/, '<ki-icon slot="start" name="play" class="when-on"></ki-icon>');
    if (dentro.includes('<svg')) throw new Error(`Un icono del lienzo que Kimen no dibuja aquí: ${$.html($el).slice(0, 120)}`);
    $el.replaceWith(`<ki-button variant="outline" size="xs" toggle${clases($el, ['g-ghost'], 'k-ghost')}${estado($el, 'aria-pressed', 'selected')}>${dentro.trim()}</ki-button>`);
  });
  // Choice cards: risk picks, gate answers, the routes of the index.
  $('button.g-pk').each((_, el) => {
    const $el = $(el);
    const dentro = $el.html().trim();
    $el.replaceWith(`<ki-button variant="outline" toggle${clases($el, ['g-pk'], 'k-choice')}${estado($el, 'aria-pressed', 'selected')}>${dentro.startsWith('<span') ? dentro : `<span>${dentro}</span>`}</ki-button>`);
  });
  // The workshop's switches: the label in the default slot, the value in the end slot.
  $('button.l-sw').each((_, el) => {
    const $el = $(el);
    const valores = $el.find('b').toArray().map((b) => `<b slot="end"${clases($(b), [])}>${$(b).html()}</b>`).join('');
    $el.replaceWith(`<ki-switch${clases($el, ['l-sw'], 'k-sw')}${estado($el, 'aria-checked', 'checked')}>${$el.find('span').first().html()}${valores}</ki-switch>`);
  });
  // Gherkin, without the caption and copy button the canvas does not draw.
  $('pre.d-code').each((_, el) => {
    const $el = $(el);
    $el.replaceWith(`<ki-code-block${clases($el, ['d-code'], 'k-code')} language="gherkin" header-hidden copyable="false">${$el.text().replace(/&/g, '&amp;').replace(/</g, '&lt;')}</ki-code-block>`);
  });

  const usa = $('ki-button, ki-switch, ki-code-block').length > 0;
  // Kimen works out its components' tokens again only where a theme is named. The cyanotype
  // sheet redefines the canvas's tokens, so it names the theme again.
  if (usa) $('[data-gdd-sheet], .gdd-sheet').attr('data-ki-theme', 'gdd');
  return { marcado: usa ? $.html() : marcado, usa };
};

// --- The head: Kimen's tokens and the modules that define its components --------------------
// Every module the components import, so the browser fetches them all at once.
const elementos = path.join(modulos, 'elements');
const grafo = (inicio) => {
  const vistos = new Set();
  const visitar = (rel) => {
    if (vistos.has(rel)) return;
    vistos.add(rel);
    const codigo = fs.readFileSync(path.join(elementos, rel), 'utf8');
    if (/\bfrom\s*['"][^./'"]/.test(codigo)) throw new Error(`${rel} importa un paquete: copiarlo tal cual no basta`);
    for (const m of codigo.matchAll(/\b(?:from|import)\s*\(?\s*['"](\.{1,2}\/[^'"]+)['"]/g)) {
      visitar(path.posix.normalize(path.posix.join(path.posix.dirname(rel), m[1])));
    }
  };
  inicio.forEach(visitar);
  return [...vistos];
};
const MODULOS = grafo([...COMPONENTES.map((c) => `dist/components/${c}.js`), ...ICONOS.map((i) => `icons/${i}.js`)]);

export const cabezaKimen = (version) => [
  `<link rel="stylesheet" href="/assets/${CARPETA}/kimen.css?v=${version}">`,
  ...MODULOS.map((m) => `<link rel="modulepreload" href="/assets/${CARPETA}/${m}">`),
  `<script type="module" src="/assets/kimen.js?v=${version}"></script>`,
].join('\n');

export const escribirKimen = (assets) => {
  const destino = path.join(assets, CARPETA);
  for (const m of MODULOS) {
    fs.mkdirSync(path.dirname(path.join(destino, m)), { recursive: true });
    fs.copyFileSync(path.join(elementos, m), path.join(destino, m));
  }
  // Kimen's core tokens and the sheet of each component used, in one file.
  const tokens = path.join(modulos, 'tokens/dist/css');
  fs.writeFileSync(path.join(destino, 'kimen.css'), ['core', ...COMPONENTES].map((h) => fs.readFileSync(path.join(tokens, `${h}.css`), 'utf8')).join('\n'));
  fs.writeFileSync(path.join(assets, 'kimen.js'), `// Defines the Kimen components the pages use, and the glyphs their ki-icon elements draw.\n${[
    ...ICONOS.map((i) => `import './${CARPETA}/icons/${i}.js';`),
    ...COMPONENTES.map((c, n) => `import { defineCustomElement as d${n} } from './${CARPETA}/dist/components/${c}.js';`),
    `for (const definir of [${COMPONENTES.map((_, n) => `d${n}`).join(', ')}]) definir();`,
  ].join('\n')}\n`);
};
