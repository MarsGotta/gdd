// The normative texts live in manifesto/. The canvas provides their layout, never a second copy.
import fs from 'node:fs';
import MarkdownIt from 'markdown-it';
import * as cheerio from 'cheerio';
import { DOCS } from './estructura.mjs';
import { VERSION_METODO } from './versiones.mjs';

const carpeta = new URL('../../manifesto/', import.meta.url);
const markdown = new MarkdownIt();
export const DOCUMENTOS = {
  manifiesto: { es: 'manifiesto.md', en: 'manifesto.en.md' },
  metodo: { es: 'metodo.md', en: 'method.en.md' },
};
export const textoFuente = (clave, idioma) => fs.readFileSync(new URL(DOCUMENTOS[clave][idioma], carpeta), 'utf8');
export const pdfActual = (clave, idioma) => DOCUMENTOS[clave][idioma].replace(/(?:\.en)?\.md$/, `-gdd-v${VERSION_METODO}.pdf`);
export const pdfAnterior = (idioma) => idioma === 'es' ? 'manifiesto-gdd-v0.12.pdf' : 'manifesto-gdd-v0.12.pdf';
export const archivoPdf = (nombre) => new URL(nombre, carpeta);

// Keep the anchors of the previous manifesto for existing inbound links.
const anclasAnteriores = {
  'Los siete principios': 'principios', 'The seven principles': 'principios',
  'Los seis principios': 'principios', 'The six principles': 'principios',
  'Los cinco momentos': 'momentos', 'The five moments': 'momentos',
  'El riesgo': 'riesgo', Risk: 'riesgo',
  'Cómo saber si una puerta es válida': 'validez', 'How to tell whether a gate is valid': 'validez',
  'El núcleo': 'responde', 'The core': 'responde',
};

export function renderizarDocumento(plantilla, clave, idioma) {
  const texto = textoFuente(clave, idioma);
  const $ = cheerio.load(markdown.render(texto), null, false);
  const titulo = $('h1');
  if (titulo.length !== 1 || titulo[0] !== $.root().children().first()[0]) throw Error(`${DOCUMENTOS[clave][idioma]}: se esperaba un título inicial`);
  titulo.addClass('g-h1');
  if (clave === 'manifiesto') titulo.attr('id', 'regla');
  const firma = titulo.next('p').addClass('d-meta');
  if (!firma.text().includes(VERSION_METODO)) throw Error(`${DOCUMENTOS[clave][idioma]}: comprueba la versión del método`);
  titulo.add(firma).wrapAll('<div class="d-title"></div>');
  const cabecera = $.root().children('.d-title');
  const indice = $('<ol></ol>');
  $('h2').each((i, h) => {
    const nombre = $(h).text();
    const ancla = (clave === 'manifiesto' && anclasAnteriores[nombre]) || `section-${i + 1}`;
    $(h).addClass('d-h2').attr('id', ancla);
    indice.append($('<li></li>').append($('<a></a>').attr('href', '#' + ancla).text(nombre)));
  });
  $('h3').addClass('g-h3');
  $('table').addClass('g-tbl').wrap('<div class="d-scroll"></div>');
  $('thead th').attr('scope', 'col');
  $('a').each((_, a) => {
    const href = $(a).attr('href');
    const relativa = href.match(/^(?:\.\/)?([^/#?:]+\.md)(#.*)?$/);
    if (relativa) {
      const destino = Object.keys(DOCUMENTOS).find((k) => DOCUMENTOS[k][idioma] === relativa[1]);
      if (!destino) throw Error(`${DOCUMENTOS[clave][idioma]}: enlace desconocido a ${href}`);
      $(a).attr('href', DOCS[destino][idioma].ruta + (relativa[2] ?? ''));
    }
    $(a).addClass('g-src');
  });
  cabecera.nextAll().wrapAll('<div class="d-prose gdd-text"></div>');
  const hermana = clave === 'metodo' ? 'manifiesto' : 'metodo';
  const pagina = cheerio.load(plantilla, null, false);
  pagina('[data-gdd-indice]').append(indice.toString());
  pagina('[data-gdd-texto]').append($.html());
  pagina('[data-gdd-hermana]').attr('href', DOCS[hermana][idioma].ruta).text(DOCS[hermana][idioma].menu);
  pagina('[data-gdd-pdf]').attr('href', '/' + pdfActual(clave, idioma));
  pagina('.g-navl[data-gdd-nav]').filter((_, a) => pagina(a).attr('data-gdd-nav') === clave).attr('aria-current', 'page');
  return pagina.html();
}
