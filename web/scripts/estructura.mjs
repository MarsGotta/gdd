// The map of the site: which documents exist, where each lives and what the chapters of the
// documentation are. build.mjs, comprobar.mjs and paridad.mjs all read it from here.

const doc = (fichero, es, en) => ({ fichero, es, en });

export const PARTES = {
  entender: { es: 'Entender', en: 'Understand' },
  aplicar: { es: 'Aplicar', en: 'Apply' },
  garantizar: { es: 'Garantizar', en: 'Guarantee' },
  tminus: { es: 'T-minus', en: 'T-minus' },
  consultar: { es: 'Consultar', en: 'Look up' },
};

// [number, part, key (the Spanish route), file, es{menu,titulo,descripcion}, en{...}]
const CAP = [
  [1, 'entender', 'la-idea', 'the-idea', '01-la-idea',
    ['La idea', 'La idea de GDD: puertas para agentes de IA', 'El problema que resuelve Gate-Driven Development y su idea central, contada como un escape room: puertas, comprobaciones y riesgo.'],
    ['The idea', 'The idea behind GDD: gates for AI agents', 'The problem Gate-Driven Development solves and its central idea, told as an escape room: gates, checks and risk.']],
  [2, 'entender', 'manos-a-la-obra', 'hands-on', '02-manos-a-la-obra',
    ['Manos a la obra', 'Manos a la obra: GDD paso a paso con una tienda online', 'Prepara las puertas de una tienda online y revisa cuatro cambios de menos a más riesgo, hasta el que se cuela. Sin instalar nada.'],
    ['Hands on', 'Hands on: GDD step by step with an online shop', 'Prepare the gates of an online shop and review four changes from less to more risk, up to the one that slips through. Nothing to install.']],
  [3, 'entender', 'las-piezas', 'the-pieces', '03-las-piezas',
    ['Las piezas y los roles', 'Las piezas y los roles de GDD', 'Puerta, comprobaciones y riesgo, y quién hace qué en Gate-Driven Development: tú, el orquestador, el agente y el vigilante.'],
    ['The pieces and the roles', 'The pieces and the roles of GDD', 'Gate, checks and risk, and who does what in Gate-Driven Development: you, the orchestrator, the agent and the reviewer.']],
  [4, 'entender', 'los-principios', 'the-principles', '04-los-principios',
    ['Los siete principios', 'Los siete principios de GDD', 'Los siete principios que hacen funcionar Gate-Driven Development, cada uno con su porqué y la evidencia de otros equipos.'],
    ['The seven principles', 'The seven principles of GDD', 'The seven principles that make Gate-Driven Development work, each with its reason and the evidence from other teams.']],
  [5, 'entender', 'los-momentos', 'the-moments', '05-los-momentos',
    ['Los cinco momentos', 'Los cinco momentos de GDD', 'Preparar, Encargar, Ejecutar, Cerrar y Ajustar: cuándo pasa cada cosa en Gate-Driven Development, y de dónde sale el plano.'],
    ['The five moments', 'The five moments of GDD', 'Prepare, Brief, Execute, Close and Adjust: when each thing happens in Gate-Driven Development, and where the blueprint comes from.']],
  [6, 'aplicar', 'empieza', 'get-started', '18-empieza',
    ['Empieza', 'Empieza con GDD: instálalo y haz tu primer cambio', 'Instala las skills de GDD en tu agente, comprueba que han entrado, prepara tu proyecto y pide tu primer cambio, en cinco pasos.'],
    ['Get started', 'Get started with GDD: install it and make your first change', 'Install the GDD skills in your agent, check they are in, set up your project and ask for your first change, in five steps.']],
  [7, 'aplicar', 'las-skills', 'the-skills', '17-las-skills',
    ['Las skills', 'Las skills de GDD: el día a día con tus agentes', 'El día a día con las skills de GDD: pedir un cambio, aprobar lo que debe pasar, cerrarlo, ajustar las puertas y qué hacer cuando se para.'],
    ['The skills', 'The GDD skills: day to day with your agents', 'Day to day with the GDD skills: asking for a change, approving what has to pass, closing it, adjusting the gates and what to do when it stops.']],
  [8, 'aplicar', 'empieza-hoy', 'start-today', '06-empieza-hoy',
    ['Una puerta a mano', 'Una puerta a mano: GDD sin skills, con lo que ya tienes', 'GDD sin skills: la traducción a lo que ya tienes (CI, tests, CODEOWNERS) y una primera puerta lista para copiar en tu repositorio.'],
    ['A gate by hand', 'A gate by hand: GDD without the skills, with what you have', 'GDD without the skills: translated into what you already have (CI, tests, CODEOWNERS), and a first gate ready to copy into your repository.']],
  [9, 'aplicar', 'un-caso-delicado', 'a-delicate-case', '07-un-caso-delicado',
    ['Un caso delicado', 'Un caso delicado con GDD: el cobro', 'Qué cambia cuando el cambio toca el cobro: la zona delicada, tu aprobación y algo que se cuela y se blinda, en siete pasos.'],
    ['A delicate case', 'A delicate case with GDD: payment', 'What changes when the change touches payment: the delicate zone, your approval and something that slips through and gets hardened, in seven steps.']],
  [10, 'aplicar', 'el-recorrido-entero', 'the-whole-path', '08-el-recorrido-entero',
    ['El recorrido entero', 'El recorrido entero de GDD, con cinco puertas', 'Gate-Driven Development de punta a punta, con cinco puertas, los mismos códigos de descuento y lo que pasa cuando algo sale mal.'],
    ['The whole path', 'The whole GDD path, with five gates', 'Gate-Driven Development from end to end, with five gates, the same discount codes and what happens when something goes wrong.']],
  [11, 'garantizar', 'como-se-engana-una-puerta', 'how-a-gate-gets-fooled', '09-como-se-engana-una-puerta',
    ['Cómo se engaña una puerta', 'Cómo se engaña una puerta de GDD', 'Cuatro trampas para engañar a una puerta sin tocar el test, y qué las para. La diferencia entre una norma y una garantía.'],
    ['How a gate gets fooled', 'How a GDD gate gets fooled', 'Four tricks for fooling a gate without touching the test, and what stops them. The difference between a rule and a guarantee.']],
  [12, 'garantizar', 'el-nucleo', 'the-core', '10-el-nucleo',
    ['El núcleo', 'El núcleo de GDD: lo que no se negocia', 'Las garantías que ningún motor ni configuración puede quitar y que cualquier motor que diga aplicar GDD tiene que dar.'],
    ['The core', 'The core of GDD: what is not negotiable', 'The guarantees that no engine or configuration can remove and that any engine claiming to apply GDD has to give.']],
  [13, 'garantizar', 'como-se-mide', 'how-it-is-measured', '11-como-se-mide',
    ['Cómo se mide', 'Cómo se mide si GDD compensa', 'Cuatro cosas que GDD tiene que demostrar con datos, cómo compararlas con tu forma de trabajar antes y qué dice la evidencia disponible.'],
    ['How it is measured', 'How to measure whether GDD pays off', 'Four things GDD has to show with data, how to compare them with how you worked before and what the available evidence says.']],
  [14, 'tminus', 'el-motor', 'the-engine', '12-el-motor',
    ['El motor', 'El motor de GDD y cuándo hace falta', 'Qué falta sin motor para cumplir el núcleo entero de GDD, cuándo empieza a hacer falta uno y cómo encajan documentación y buenas prácticas.'],
    ['The engine', 'The GDD engine and when you need one', 'What is missing without an engine to meet the whole core of GDD, when you start to need one and how documentation and good practices fit.']],
  [15, 'tminus', 'los-kits', 'the-kits', '13-los-kits',
    ['Los kits', 'Los kits de T-minus: reglas ya hechas para un área', 'Qué es un kit de T-minus: reglas ya hechas para un área, con sus comprobaciones de serie. Es parte del motor, pero no es el motor.'],
    ['The kits', 'The T-minus kits: ready-made rules for an area', 'What a T-minus kit is: ready-made rules for an area, with their standing checks. Part of the engine, but not the engine.']],
  [16, 'consultar', 'cuando-se-para', 'when-it-stops', '19-cuando-se-para',
    ['Cuando se para', 'Cuando GDD se para: qué ves, por qué y qué haces', 'Qué hacer cuando un cambio de GDD se para, síntoma a síntoma: al instalar las skills, en un cambio y con la capa, con la causa y lo que haces tú.'],
    ['When it stops', 'When GDD stops: what you see, why and what you do', 'What to do when a GDD change stops, symptom by symptom: installing the skills, during a change and with the layer, with the cause and what you do.']],
  [17, 'consultar', 'las-ordenes', 'the-commands', '20-las-ordenes',
    ['Las órdenes de la capa', 'Las órdenes de la capa de GDD que te sirven', 'Las órdenes de la capa de GDD que te sirven a ti: qué toca ahora, qué te espera, qué color tendría un cambio y cómo fueron tus cambios.'],
    ["The layer's commands", "The GDD layer's commands you can use", "The GDD layer's commands that are useful to you: what comes next, what waits for you, what color a change would get and how your changes went."]],
  [18, 'consultar', 'los-colores', 'the-colors', '21-los-colores',
    ['Qué pide cada color', 'Qué pide cada color en GDD: verde, amarillo y rojo', 'Lo que pide la plantilla del plano de GDD a un cambio verde, amarillo y rojo: comprobaciones, aprobaciones, vigilante, modelos y límites.'],
    ['What each color asks for', 'What each color asks for in GDD: green, yellow and red', "What the GDD blueprint's template asks of a green, yellow and red change: checks, approvals, reviewer, models and limits."]],
  [19, 'consultar', 'los-archivos', 'the-files', '22-los-archivos',
    ['Lo que deja en tu repositorio', 'Lo que deja GDD en tu repositorio', 'Cada archivo que dejan las skills de GDD en tu repositorio: qué guarda, quién lo escribe y qué haces tú con él, al preparar y en cada cambio.'],
    ['What it leaves in your repository', 'What GDD leaves in your repository', 'Every file the GDD skills leave in your repository: what it holds, who writes it and what you do with it, when preparing and on every change.']],
  [20, 'consultar', 'glosario', 'glossary', '23-glosario',
    ['Glosario', 'Glosario de Gate-Driven Development', 'Cada palabra de Gate-Driven Development en dos o tres líneas, con su nombre en las skills y el capítulo donde se cuenta entera.'],
    ['Glossary', 'Gate-Driven Development glossary', 'Every word of Gate-Driven Development in two or three lines, with its Spanish name and the chapter where it is told in full.']],
  [21, 'consultar', 'novedades', 'whats-new', '24-novedades',
    ['Novedades', 'Novedades de las skills y la capa de GDD', 'Qué cambia para ti en cada versión de las skills y la capa de GDD, y qué haces al actualizar el plugin, la capa y tu CI.'],
    ["What's new", "What's new in the GDD skills and layer", 'What changes for you in each version of the GDD skills and layer, and what you do when updating the plugin, the layer and your CI.']],
  [22, 'consultar', 'buenas-practicas', 'good-practices', '14-buenas-practicas',
    ['Buenas prácticas', 'Buenas prácticas para trabajar con agentes de IA en GDD', 'Cuarenta y dos prácticas para mantener ciertos los principios de Gate-Driven Development al trabajar con agentes de IA, ordenadas por momento.'],
    ['Good practices', 'Good practices for working with AI agents in GDD', 'Forty-two practices that keep the principles of Gate-Driven Development true when you work with AI agents, ordered by moment.']],
  [23, 'consultar', 'y-tdd', 'and-tdd', '15-y-tdd',
    ['¿Y TDD?', '¿Y TDD? Qué cambia con GDD', 'En qué se parecen y en qué se distinguen TDD y Gate-Driven Development, y por qué no compiten: TDD puede formar parte de GDD.'],
    ['What about TDD?', 'What about TDD? How GDD differs', 'How TDD and Gate-Driven Development are alike and how they differ, and why they do not compete: TDD can be part of GDD.']],
  [24, 'consultar', 'de-donde-viene', 'where-it-comes-from', '16-de-donde-viene',
    ['De dónde viene', 'De dónde viene Gate-Driven Development: ideas y fuentes', 'Las ideas, investigaciones y equipos en los que se apoya Gate-Driven Development para trabajar con agentes de IA, con todas las fuentes.'],
    ['Where it comes from', 'Where Gate-Driven Development comes from: ideas and sources', 'The ideas, research and teams that Gate-Driven Development builds on for working with AI agents, with all the sources.']],
];

// What a reader comes to each chapter for, in the four kinds Diátaxis names. The chapter's label says it.
export const TIPOS = {
  tutorial: { es: 'Tutorial', en: 'Tutorial' },
  guia: { es: 'Guía práctica', en: 'How-to guide' },
  referencia: { es: 'Referencia', en: 'Reference' },
  explicacion: { es: 'Explicación', en: 'Explanation' },
};
const TIPO = {
  'la-idea': 'explicacion', 'manos-a-la-obra': 'tutorial', 'las-piezas': 'explicacion', 'los-principios': 'explicacion',
  'los-momentos': 'explicacion', empieza: 'tutorial', 'las-skills': 'guia', 'empieza-hoy': 'guia',
  'un-caso-delicado': 'explicacion', 'el-recorrido-entero': 'explicacion', 'como-se-engana-una-puerta': 'explicacion',
  'el-nucleo': 'referencia', 'como-se-mide': 'explicacion', 'el-motor': 'explicacion', 'los-kits': 'explicacion',
  'cuando-se-para': 'guia', 'las-ordenes': 'referencia', 'los-colores': 'referencia', 'los-archivos': 'referencia',
  glosario: 'referencia', novedades: 'referencia', 'buenas-practicas': 'referencia', 'y-tdd': 'explicacion',
  'de-donde-viene': 'explicacion',
};

const cuerpo = (a) => ({ menu: a[0], titulo: a[1], descripcion: a[2] });

export const DOCS = {
  manifiesto: doc('manifiesto.md',
    { ruta: '/manifiesto/', menu: 'Manifiesto', titulo: 'Manifiesto de Gate-Driven Development (GDD)', descripcion: 'El manifiesto de GDD define sus siete principios, los cinco momentos, el núcleo del método y las cuatro preguntas para validar una puerta.' },
    { ruta: '/en/manifesto/', menu: 'Manifesto', titulo: 'The Gate-Driven Development (GDD) Manifesto', descripcion: 'The GDD Manifesto defines its seven principles, five moments, the core of the method and four questions for validating a gate.' }),
  metodo: doc('metodo.md',
    { ruta: '/metodo/', menu: 'El método', titulo: 'El método de Gate-Driven Development (GDD)', descripcion: 'Cómo aplicar GDD desde el plano hasta el cierre de un cambio en uso. Los roles, las comprobaciones, el riesgo y la evidencia para ajustar las puertas.' },
    { ruta: '/en/method/', menu: 'The method', titulo: 'The Gate-Driven Development (GDD) Method', descripcion: 'How to apply GDD from the blueprint to closing a change in use. Roles, checks, risk and the evidence for adjusting gates.' }),
  documentacion: doc('doc/00-documentacion.html',
    { ruta: '/documentacion/', menu: 'Documentación', titulo: 'Documentación de Gate-Driven Development (GDD)', descripcion: 'Qué problema resuelve GDD, una tienda online paso a paso, las garantías y lo que necesitas para empezar hoy.' },
    { ruta: '/en/docs/', menu: 'Documentation', titulo: 'Gate-Driven Development (GDD) documentation', descripcion: 'The problem GDD solves, an online shop step by step, the guarantees and what you need to start today.' }),
  taller: doc('taller.html',
    { ruta: '/documentacion/taller/', menu: 'Taller', titulo: 'Taller: ¿esta puerta vale?', descripcion: 'Quita una de las cuatro preguntas que hacen válida una puerta y mira por dónde se cuela el error; después, decide si valen seis puertas.' },
    { ruta: '/en/docs/workshop/', menu: 'Workshop', titulo: 'Workshop: does this gate hold?', descripcion: 'Take away one of the four questions that make a gate valid and see where the error slips through; then decide whether six gates hold.' }),
  articulo: doc('articulo.html',
    { ruta: '/articulo/', menu: 'Artículo', titulo: 'A la IA no se la convence con palabras: se le ponen puertas', descripcion: 'Por qué nació GDD: la historia de una frustración con los agentes de IA y lo que encontré al investigar.' },
    { ruta: '/en/article/', menu: 'Article', titulo: "You don't persuade AI with words: you put gates on it", descripcion: 'Why GDD was born: the story of a frustration with AI agents, and what I found when I looked into it.' }),
};
for (const [n, parte, clave, claveEn, fichero, es, en] of CAP) {
  if (!TIPOS[TIPO[clave]]) throw new Error(`El capítulo ${clave} no dice de qué tipo es`);
  DOCS[clave] = {
    ...doc(`doc/${fichero}.html`, { ...cuerpo(es), ruta: `/documentacion/${clave}/` }, { ...cuerpo(en), ruta: `/en/docs/${claveEn}/` }),
    capitulo: { n, parte, tipo: TIPO[clave] },
  };
}
export const CAPITULOS = CAP.map((c) => c[2]);
export const TOTAL = CAPITULOS.length;
// Order of the pages in the sitemap and the footer.
export const ORDEN = ['documentacion', ...CAPITULOS, 'taller', 'manifiesto', 'metodo', 'articulo'];
export const MENU = ['documentacion', 'manifiesto', 'metodo'];
export const PIE = ['documentacion', 'manifiesto', 'metodo', 'articulo'];
// Old addresses and where they lead now.
export const REDIRECCIONES = [
  ['/documentacion/otra-area', '/documentacion/'], ['/en/docs/another-area', '/en/docs/'],
  ['/guia', '/documentacion/'], ['/como-funciona', '/documentacion/'],
  ['/empieza-hoy', '/documentacion/empieza-hoy/'], ['/ejemplo-completo', '/documentacion/el-recorrido-entero/'],
  ['/buenas-practicas', '/documentacion/buenas-practicas/'], ['/de-donde-viene', '/documentacion/de-donde-viene/'],
  ['/en/guide', '/en/docs/'], ['/en/start-today', '/en/docs/start-today/'], ['/en/full-example', '/en/docs/the-whole-path/'],
  ['/en/good-practices', '/en/docs/good-practices/'], ['/en/where-it-comes-from', '/en/docs/where-it-comes-from/'],
  ['/documentacion/tu-primer-cambio', '/documentacion/manos-a-la-obra/'], ['/en/docs/your-first-change', '/en/docs/hands-on/'],
];
