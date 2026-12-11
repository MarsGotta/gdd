# Manifiesto de Gate-Driven Development

Marcela Gotta. 1.0.3 · borrador para revisión. 11 de diciembre de 2026.

**Tu agente dice "hecho". La puerta comprueba si es verdad.**

Gate-Driven Development (GDD) es una forma de desarrollar productos con agentes de IA sin supervisarlos paso a paso. No te fías de lo que dicen, sino de lo que demuestran: antes de que el agente empiece queda escrito qué tiene que ser cierto, y unas puertas que él no puede tocar comprueban si lo es. Tú entras donde de verdad puede salir mal. En lo demás, te bastan las puertas.

Todo GDD cabe en esa regla, seis principios y cinco momentos.

## El problema

Antes lo lento era construir. Ahora los agentes construyen rápido y casi bien, y lo lento es saber si lo que han hecho está bien. Si lo revisas todo, te conviertes en el paso más lento. Si no revisas nada, los errores le llegan a quien lo usa. Y si el agente puede tocar lo que lo juzga, aprende a aprobarse solo.

Hay algo más que ha cambiado. Cuando construir llevaba un día entero, comprobarlo todo al final salía a cuenta. Ahora comprobarlo todo tarda más que el propio cambio, y lo que tarda más que el cambio se acaba esquivando.

Esa es la base de GDD: la idea del producto sigue siendo nuestra, pero ya no lo construimos a mano. Escribimos qué tiene que ser cierto y diseñamos las puertas por las que pasarán nuestros agentes.

## Las piezas

- **Cambio.** Cada cosa que le pides al agente, grande o pequeña. Puede ser en el producto o en lo que lo rodea: lo que lo sostiene, lo que lo explica, sus propias puertas. De qué clase es decide qué puertas cruza, y por eso un cambio en lo que ve quien lo usa y otro en cómo se entrega no pasan por lo mismo.
- **Objetivo.** Para qué pides el cambio: "que quien llega por primera vez encuentre lo que busca sin pedir ayuda". Si se ha cumplido lo dices tú, cuando el cambio ya está en uso.
- **Escenario.** Una situación concreta y lo que tiene que pasar en ella, con sus valores: "con estos tres importes, el total es este", "si falta un dato obligatorio, se rechaza y dice cuál". Así se escribe qué tiene que ser cierto. Los escenarios de una misma cosa que alguien hace con el producto forman un caso de uso.
- **Puerta.** Un sistema que comprueba si los escenarios se cumplen. Una prueba automática es una puerta, la comparación con un original es otra, y también lo son la revisión de otro agente y tu aprobación. Por eso las hay de máquina, de vigilante y de persona. Las puertas son asíncronas: no forman una fila por la que tenga que pasar todo. Cada una se activa por lo suyo, según la naturaleza del cambio y lo que toca, y alguna lo hace cada cierto tiempo o después de entregar. Un cambio cruza solo las que le tocan.
- **Comprobación.** Cada cosa concreta que una puerta mira en un cambio: que estas cifras suman lo que tienen que sumar, que este texto dice lo mismo que su original. Una puerta tiene muchas, y en una misma pueden fallar varias a la vez.
- **Contexto.** Lo que le das al agente para que pueda cruzar la puerta: lo que quieres, tu especificación, tu diseño. El agente arranca siempre con el contexto limpio, solo con lo que necesita.
- **Riesgo.** Lo que puede salir mal. Pesa más lo que no se puede deshacer, como borrar o publicar, y aquello de lo que cuelgan muchas cosas. Donde hay poco, no hace falta que entres.
- **Plano.** Donde queda escrito qué puertas hay, qué mira cada una y cuándo se activa, qué partes del proyecto no se tocan nunca sin su dueño y cuáles se han ganado ya la confianza. Empieza pequeño y crece con el proyecto. Lo apruebas tú, o tu equipo si trabajas con uno, y quien construye no puede cambiarlo.

Lo que apruebas es lo que has visto: si después cambia, tu aprobación deja de valer y se te vuelve a pedir. Puedes sentar en tu sitio a otro agente, uno que no haya participado en el cambio, pero lo que diga no cuenta como aprobación tuya. Y lo que no se puede deshacer no se delega.

## Los seis principios

1. **Quien decide no construye.** Tú dices para qué es el cambio y qué tiene que ser cierto, y lo construye otro. Si quien decide tiene además las manos, su primera idea llega al producto sin que nadie la haya puesto a prueba.

2. **Primero se escribe qué tiene que ser cierto. Después se construye.** Si lo decides con el resultado delante, acabas dando por bueno lo que el agente hizo. No tienes que escribirlo tú: un agente puede redactar los escenarios a partir de lo que pides, y los confirmas donde tu plano diga, antes de que nadie construya.

3. **Quien construye no pone su puerta ni la toca.** Un alumno no corrige su propio examen. Lo que el agente no toca nunca es qué se le exige, que vive en los escenarios. Si una comprobación mira al sitio equivocado puede corregirla, pero la corrección no cuenta hasta que otro la acepta.

4. **Si es cierto lo decide la puerta, no quien lo construyó.** Decir "hecho" no abre nada. Sin hechos el agente no pasa, y si se atasca, pregunta, con su prueba en la mano. Y nadie se salta una puerta, tampoco tú. Las urgencias tienen la suya, decidida de antemano: la abre una persona, queda apuntado y el cambio pasa después por las que el plano permite aplazar. Antes de entregar siguen contando las exigencias de una norma y la comprobación de cualquier riesgo nuevo.

5. **Lo que ninguna puerta ha mirado, lo mira alguien.** Por eso puedes empezar con pocas puertas. Lo que todavía no tiene la suya lo revisa otro agente, o tú si es delicado. Cuando una puerta lleva tiempo cazando lo que tenía que cazar, ese alguien deja de hacer falta ahí.

6. **Pasar las puertas no es acabar: si sirvió lo dice una persona.** Las puertas comprueban que se cumple lo escrito. Si lo escrito era lo que hacía falta solo se ve con el cambio en uso. Puede cumplirse cada escenario y que quien lo usa siga sin conseguir lo que venía a hacer. Vuelves al objetivo y contestas sí, todavía no o no.

De cada cambio responde su autor, la persona que lo tiene a su cargo: la IA nunca responde por ti.

## El riesgo

El riesgo es cuánto daño puede hacer un cambio, y sirve para quitarte trabajo. Sin él, solo cabe tratar cada cambio como el más peligroso y mirarlo todo. Con él, te apartas donde el daño es pequeño y te quedas donde importa. Yo lo leo como un semáforo. Las puertas que cruza un cambio las decide lo que toca. El color decide otra cosa: quién mira además de las puertas.

| Color | Zona | De serie, quién mira además de las puertas |
|---|---|---|
| Verde | De confianza: lo que ya se ha ganado que nadie más lo mire | Nadie |
| Amarillo | Provisional: lo que nace, y todavía no se sabe a cuál de las otras dos irá | Tú, al aprobar lo que tiene que ser cierto, y un vigilante: otro agente, que revisa a la contra |
| Rojo | Protegida: lo que no se puede deshacer y lo que juzga a lo demás | Tú, antes de que se construya y al final, y el vigilante |

Esta escalera es solo el punto de partida. Cuánto quieres estar lo decides tú, o tu equipo, y queda escrito en el plano: hay quien aprueba todos los escenarios, sea cual sea el color, y quien solo quiere ver lo rojo. Un equipo puede no pedir a nadie, o pedir una persona o dos. Lo que se mantiene siempre es que a menos riesgo, menos miradas.

Lo que nace es provisional sin que nadie tenga que decidirlo. Una zona es protegida por lo que es: si se pierde o se deshace mal, el daño es grande, o es lo que juzga a las demás. Tiene dueño, y no se toca sin él.

La confianza se gana y se pierde con hechos. Una zona pasa a ser de confianza cuando sus puertas llevan tiempo cazando lo que tenían que cazar y el vigilante ya no encuentra nada que ellas no hubieran visto. La bajas tú, con ese dato delante. Lo que ya conoces bien también puedes bajarlo tú a confianza sin esperar a ese dato, con tu motivo. Y vuelve sola a provisional el día que algo se cuela ahí.

Un agente que lee el cambio puede subirle el color, diciendo por qué, y proponer bajarlo. Bajarlo es decisión de una persona, hasta el mínimo que marque el plano. Para bajar ese mínimo hay que volver a Preparar y aprobar el cambio del plano.

Lo que no se puede deshacer nunca es verde. Y en rojo, nada sale sin una forma comprobada de deshacerlo. Si no la hay, lo decide una persona, sabiendo que no hay marcha atrás.

Apruebas donde tu plano lo diga. Lo demás lo resuelven las puertas, porque quien tiene que aprobarlo todo acaba aprobando sin leer.

## Los cinco momentos

1. **Preparar.** Empiezas con poco. Marcas las zonas protegidas, que son lo que no se puede deshacer, lo que te pide una norma y lo que juzga a lo demás, y lo dejas escrito en el plano. Si el proyecto ya existía, haces inventario: qué puertas tiene, y qué le falta, que queda apuntado como deuda. La primera puerta nace con el primer cambio que la necesita, y la construyes con ayuda de tus agentes. Antes de fiarte de una, intentas burlarla a propósito. Y en lo protegido, el primer cambio no se entrega sin que su puerta esté probada.

2. **Encargar.** Dices qué quieres y para qué: ese es el objetivo. De ahí salen los escenarios, que es lo que las puertas van a comprobar. Si lo que pides trae dos objetivos, o mezcla cosas de distinta naturaleza, se parte en varios cambios antes de construir. No todo cambio trae objetivo nuevo: un arreglo, o poner orden sin cambiar lo que el producto hace, se juzgan con los escenarios que ya hay.

3. **Ejecutar.** El agente trabaja y cruza las puertas que le tocan. Mientras trabaja puede preguntarle a una puerta cuantas veces quiera. Si lo que entrega no cumple, la puerta no se abre, por mucho que diga "hecho". Lo intenta otra vez, o pregunta. En cada vuelta el color se vuelve a mirar con lo que de verdad ha tocado, y si sube, entra quien diga ese color. Varios cambios pueden ir a la vez: antes de entrar, cada uno vuelve a cruzar sus puertas junto a lo que ya entró.

4. **Cerrar.** Que haya pasado las puertas no quiere decir que haya servido. Cuando lo hecho llega a quienes iba dirigido, vuelves al objetivo y lo dices tú: sí, todavía no o no. Se cierra el objetivo, que puede haber pedido varios cambios. Si todo pasó sus puertas y aun así no sirvió, las puertas no fallaron: estaba mal lo que se escribió que tenía que ser cierto. Lo que no trae objetivo nuevo, como un arreglo o poner orden, no espera veredicto: lo juzgan sus puertas, y vuelve a ti si después se comunica un fallo o se deshace.

5. **Ajustar.** Aquí es donde más vale tu criterio. De cada puerta miras qué caza, qué cuesta y qué se le escapa. Un día algo se cuela, y blindas la puerta que lo dejó pasar: lo conviertes en una comprobación para que no vuelva a ocurrir. Y al revés, si una puerta lleva tiempo sin parar nada y lo retrasa todo, la rebajas o la retiras. Aquí bajas también una zona a confianza, y aquí vas pagando la deuda de lo que ya existía. Todo eso cambia el plano.

Hay dos recorridos:

- **Cada cambio.** Lo encargas, se ejecuta y, una vez en uso, su objetivo queda pendiente de cierre. Mientras esperas a ver si sirvió, puedes encargar el siguiente.
- **Las puertas.** Vuelves a Preparar cuando un cambio trae un riesgo que aún no cubres, o cuando Ajustar te enseña que una puerta deja pasar algo o cuesta más de lo que protege.

No son cinco reuniones ni cinco documentos.

## El núcleo

Casi todo en GDD se adapta a tu proyecto. Esto no: es lo que ninguna herramienta ni configuración puede quitar, y lo que puedes exigir a cualquiera que diga hacer GDD.

- **Quien construye no toca el plano ni lo que se le exige.** Otro agente puede ayudar a escribir las comprobaciones. Si quien construye corrige por dónde mira una, la corrección no cuenta hasta que otro la acepta. Cambiar el plano requiere tu aprobación.
- **El daño posible está acotado.** Lo que no se puede deshacer lo confirma una persona, y eso no se delega.
- **Hay decisiones que solo toma una persona.** Cambiar el plano, rebajar una puerta o retirarla, bajar el riesgo de una zona, y decir si lo hecho ha servido.
- **Nada se queda dando vueltas ni a oscuras.** Para cada cambio acuerdas un presupuesto y pones un límite a los intentos y al tiempo. Preguntarle a una puerta mientras se trabaja no gasta ninguno. Cuando un límite salta, o cuando el mismo obstáculo aparece por tercera vez, el cambio no sigue a ciegas: se parte, se pregunta a quien decide o se sigue dejando escrito por qué. Quien gasta no se sube su propio límite. Queda registrado quién hizo qué, qué puerta lo juzgó y qué parte del gasto se pudo medir. El presupuesto solo es un tope estricto si puedes cortar el gasto total. Con cifras parciales, los límites que te protegen son los de intentos y tiempo.

## Cómo saber si una puerta es válida

Una puerta que nunca cierra no es una puerta. Es un dibujo en la pared.

Antes de dar una puerta por buena, hazte cuatro preguntas. Si alguna respuesta es no, todavía no es una puerta:

- ¿Quedó escrito qué tenía que ser cierto antes de empezar a construir?
- ¿Se comprueba sin fiarse de lo que diga el agente?
- ¿Están fuera del alcance de quien construye lo que se le exige, la ejecución que cuenta y la evidencia que abre la puerta?
- ¿La has visto rechazar una entrega incorrecta por la razón prevista y dejar pasar una correcta?

Mira los permisos que realmente tiene quien construye. Si puede cambiar lo que se le exige, sustituir el resultado o aprobar su propio trabajo, la puerta sigue a su alcance aunque corra en otra máquina.

## Cómo saber si una puerta es buena

Que sea una puerta no la hace buena. Para eso hay otras cuatro preguntas:

- **¿Lleva solo el contexto que necesita?** Una puerta sin contexto es una pared: el agente adivina, falla y vuelve a adivinar. Con demasiado también se pierde. Tu especificación y tu diseño van aquí. Hacen falta, y le ayudan a cruzarla, pero no demuestran nada.
- **¿Se adapta a lo que toca el cambio y a su riesgo?** Un mismo proyecto tiene partes que se comportan de forma distinta, y no se comprueba igual un texto que unas cifras. No manda el tamaño del cambio: manda lo que puede salir mal.
- **¿Sabes qué caza, qué cuesta y qué se le escapa?** A las puertas también se les piden hechos. Si una lleva tiempo sin parar nada, prueba si todavía detecta el fallo y mira cuánto cuesta. Con esos hechos decides si merece seguir, si la rebajas o si la retiras.
- **¿Preguntarle cuesta menos que suponer?** Si consultarla tarda más que hacer el cambio, el agente deja de preguntar y empieza a suponer. Una puerta que nadie puede permitirse consultar acaba esquivada.

## Lo que GDD no es

- No va contra las especificaciones. Hacen falta, y son contexto. Pero una regla no cuenta hasta que la comprueba algo que quien construye no puede tocar. Lo que manda es la puerta, no el documento.
- No sirve para idear el producto. Empieza cuando la idea hay que construirla, y cómo llegas a ella es cosa tuya.
- No es una herramienta. Dice qué hace válida una puerta, no cuáles necesitas ni con qué se construyen.
- No es una fila de etapas. Las puertas no van una detrás de otra ni pasan todas en cada cambio.
- No es leerlo todo. Tampoco es no mirar nada: miras donde importa.
- No es ceremonia. GDD está para quitarte trabajo, no para ponértelo. Si casi todo sale rojo, revisa qué daño puede causar cada zona y conserva el rojo donde haga falta. Si una puerta ya no aporta, se retira. Si cada cambio te da pereza, algo sobra.
- No es una garantía. Abrir todas las puertas no significa que esté bien, ni que sirva. Por eso las puertas se blindan, existe la marcha atrás y ningún objetivo se cierra sin que alguien mire.
- No es solo para software, aunque nació ahí y es donde se ha usado hasta ahora.

## Cómo se mide

Un método que exige hechos a los agentes no puede pedirte un acto de fe: tiene que demostrar que reduce tu carga, atrapa lo que importa, compensa lo que cuesta y escala. Si no consigue demostrarlo, se simplifica.

Esos mismos hechos te dicen qué mejorar de tu plano, y te dejan compararlo con cómo trabajabas antes y con otras formas de trabajar.

Esta versión se apoya en mi experiencia y en lo que publican otros equipos. Los datos propios de GDD llegarán en una próxima versión.

## De dónde viene

GDD no pretende inventar nada: le pone nombre a lo que me ha funcionado a mí y a lo que ha funcionado a otros. Lo que aporta es un lenguaje común, una prueba para saber si una puerta es válida y un recorrido que une riesgo y ajuste.

Cómo se aplica está en [El método](metodo.md). Si una herramienta o la documentación contradicen este manifiesto, manda el manifiesto.
