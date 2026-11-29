# Manifiesto de Gate-Driven Development

Marcela Gotta. 1.0 · borrador para revisión. 29 de noviembre de 2026.

**Tu agente dice "hecho". La puerta comprueba si es verdad.**

Gate-Driven Development (GDD) es una forma de desarrollar productos con agentes de IA sin supervisarlos paso a paso. No te fías de lo que dicen, sino de lo que demuestran: antes de que el agente empiece, decides qué tiene que demostrar, y eso son las puertas. Cuanto más puede salir mal, más exigentes son.

Todo GDD cabe en esa regla, siete principios y cinco momentos.

## El problema

Antes lo lento era construir. Ahora los agentes construyen rápido y casi bien, y lo lento es saber si lo que han hecho está bien. Si lo revisas todo, te conviertes en el paso más lento. Si no revisas nada, los errores le llegan a quien lo usa. Y si el agente puede tocar lo que lo juzga, aprende a aprobarse solo.

Esa es la base de GDD: la idea del producto sigue siendo nuestra, pero ya no lo construimos a mano. Escribimos qué tiene que ser cierto y diseñamos las puertas por las que pasarán nuestros agentes.

## Las piezas

- **Cambio.** Cada cosa que le pides al agente que haga en tu producto, grande o pequeña.
- **Puerta.** Lo que hay que demostrar antes de seguir.
- **Comprobaciones.** Lo que lo demuestra. Hay de tres tipos: de máquina (una prueba automática), de vigilante (otro agente, que revisa el cambio contra lo que tenía que pasar) y de persona (tu aprobación). La puerta se abre cuando pasan todas las comprobaciones que deben bloquearla. Las que solo informan dejan lo que han visto para quien revisa.
- **Contexto.** Lo que le das al agente para que pueda cruzar la puerta: lo que quieres, tu especificación, tu diseño. El agente arranca siempre con el contexto limpio, solo con lo que necesita.
- **Riesgo.** Lo que puede salir mal.
- **Plano.** Donde queda escrito qué es delicado, qué puertas hacen falta y qué pide cada nivel de riesgo. Empieza pequeño y crece con el proyecto. Lo apruebas tú, o tu equipo si trabajas con uno, y quien construye no puede cambiarlo.

Un agente nunca ocupa el sitio de una persona. Qué más tiene que pasar por ti lo decides tú, y queda escrito en el plano. Y lo que apruebas es lo que has visto: si después cambia, tu aprobación deja de valer y se te vuelve a pedir.

## Los siete principios

1. **Cada puerta se decide antes de construir el cambio que la necesita.** Si decides qué comprobar cuando ya ves el resultado, acabas comprobando lo que el agente hizo y no lo que necesitabas. Empiezas con las mínimas. Una puerta nueva puede construirse en paralelo al cambio. Si todavía no está lista, antes de entregar hace falta una comprobación independiente que cubra ese riesgo. Lo de más riesgo y lo que te pide una norma lo identificas desde el principio. Para entregar el primer cambio que lo toque, su puerta tiene que estar probada.

2. **Una puerta que nunca cierra no es una puerta.** Es un dibujo en la pared. Antes de confiar en una puerta, comprueba que rechaza un caso incorrecto por la razón prevista y que deja pasar uno que cumple.

3. **A cada puerta, su contexto.** Una puerta sin contexto es una pared: el agente adivina, falla y vuelve a adivinar. Con demasiado también se pierde. Tu especificación y tu diseño van aquí. Hacen falta, y le ayudan a cruzar la puerta, pero no demuestran nada.

4. **Las puertas se pasan con hechos, no con palabras.** Decir "hecho" no abre nada. Sin hechos el agente no pasa, y si se atasca, se para y pregunta. Y nadie se salta una puerta, tampoco tú. Las urgencias tienen la suya, decidida de antemano: la abre una persona, queda apuntado y el cambio pasa después por las que el plano permite aplazar. Antes de entregar siguen contando las exigencias de una norma y la comprobación de cualquier riesgo nuevo.

5. **Quien cruza la puerta no decide cómo se valida.** El agente nunca toca lo que lo juzga, igual que un alumno no corrige su propio examen. Si una comprobación está mal, la corrige quien la escribió o una persona, nunca quien tiene que pasarla.

6. **Las puertas se adaptan a la naturaleza y a la sensibilidad de cada cambio.** Un mismo proyecto tiene partes que se comportan de forma distinta, y cada una se comprueba a su manera: no se comprueba igual un texto que unas cifras. La naturaleza de lo que toca el cambio dice qué puertas cruza, y su sensibilidad, cuánto se le exige. No manda el tamaño del cambio: manda lo que puede salir mal. Más riesgo no siempre es más de lo mismo, porque muchas veces pide otro tipo de comprobación, como un vigilante o una persona. Apruebas donde tu plano lo diga. Lo demás lo resuelven las puertas, porque quien tiene que aprobarlo todo acaba aprobando sin leer.

7. **A las puertas también se les piden hechos.** De cada una sabes qué caza, qué cuesta y qué se le escapa. Lo que se cuela, que es lo que estaba mal y ninguna puerta paró, se convierte en comprobación. Si una lleva tiempo sin parar nada, prueba si todavía detecta el fallo y mira cuánto cuesta. Con esos hechos decides si merece seguir, si la rebajas o si la retiras.

De cada cambio responde su autor, la persona que lo tiene a su cargo: la IA nunca responde por ti.

## El riesgo

El riesgo es cuánto daño puede hacerle un cambio a tu producto. Yo lo leo como un semáforo, y cada color es un nivel de exigencia:

| Riesgo | Por ejemplo |
|---|---|
| Verde (bajo) | Corregir una errata |
| Amarillo (medio) | Añadir algo nuevo |
| Rojo (alto) | Tocar datos sensibles u operaciones que no se pueden deshacer |

Qué pide cada nivel lo decides tú, o tu equipo, y queda escrito en el plano. Lo que se mantiene siempre es que a más riesgo se exige más.

Un cambio solo es verde si toca algo que tú has marcado como verde. Si toca algo que todavía no has clasificado, su nivel lo propone un agente distinto del que lo va a construir, y si duda, te pregunta. Un agente solo puede subir el nivel de un cambio: bajarlo es decisión de una persona, hasta el mínimo que marque el plano. Para bajar ese mínimo hay que volver a Preparar y aprobar el cambio del plano.

Lo que no se puede deshacer nunca es verde. Y en rojo, nada sale sin una forma comprobada de deshacerlo. Si no la hay, lo decide una persona, sabiendo que no hay marcha atrás.

## Los cinco momentos

1. **Preparar.** Decides qué puertas necesita lo que vas a pedir, lo dejas escrito en el plano y las construyes con ayuda de tus agentes. No hace falta ponerlas todas: solo las que necesite el cambio. Y antes de fiarte de una, intentas burlarla a propósito.

2. **Encargar.** Le dices al agente qué quieres y, sobre todo, escribes qué tiene que ser cierto cuando acabe. Eso es lo que la puerta va a comprobar. También estimas su nivel de riesgo, porque de él depende cuánto le vas a exigir.

3. **Ejecutar.** El agente trabaja y va pasando las puertas. Si lo que entrega no cumple, la puerta no se abre, por mucho que diga "hecho". Lo intenta otra vez, o se para y te pregunta. Al terminar, el riesgo se vuelve a mirar con lo que de verdad ha tocado. Si sube, al cambio se le exigen las comprobaciones del nuevo nivel.

4. **Cerrar.** Que haya pasado las puertas no quiere decir que haya servido. Cuando el cambio llega a quienes iba dirigido, miras si sirvió y lo dices tú: sí, todavía no o no. El mantenimiento sin un resultado prometido puede cerrarse solo tras el tiempo en uso que acordaste, si no hay incidencias registradas.

5. **Ajustar.** Un día algo se cuela, y blindas la puerta que lo dejó pasar: lo conviertes en una comprobación para que no vuelva a ocurrir. Y al revés, si una puerta lleva tiempo sin parar nada y lo retrasa todo, la rebajas o la retiras. Las dos cosas cambian el plano.

Hay dos recorridos:

- **Cada cambio.** Lo encargas, se ejecuta y, una vez en uso, queda pendiente de cierre. Mientras esperas a ver si sirvió, puedes encargar el siguiente.
- **Las puertas.** Vuelves a Preparar cuando un cambio trae un riesgo que aún no cubres, o cuando Ajustar te enseña que una puerta deja pasar algo o cuesta más de lo que protege.

No son cinco reuniones ni cinco documentos.

## El núcleo

Casi todo en GDD se adapta a tu proyecto. Esto no: es lo que ninguna herramienta ni configuración puede quitar, y lo que puedes exigir a cualquiera que diga hacer GDD.

- **Quien construye no toca el plano ni las comprobaciones que lo juzgan.** Otro agente puede ayudar a escribirlas. Cambiar el plano requiere tu aprobación.
- **El daño posible está acotado.** Lo que no se puede deshacer lo confirma una persona.
- **Hay decisiones que solo toma una persona.** Cambiar el plano, rebajar una comprobación o retirarla, y decir si un cambio ya en uso ha servido.
- **Nada se queda dando vueltas ni a oscuras.** Para cada cambio acuerdas un presupuesto y pones un límite a los intentos y al tiempo. Queda registrado quién hizo qué, qué puerta lo juzgó y qué parte del gasto se pudo medir. El presupuesto solo es un tope estricto si puedes cortar el gasto total. Con cifras parciales, los límites que te protegen son los de intentos y tiempo.

## Cómo saber si una puerta es válida

Antes de dar una puerta por buena, hazte cuatro preguntas. Si alguna respuesta es no, todavía no es una puerta:

- ¿Quedó decidido qué tenía que demostrar el cambio antes de empezar a construirlo?
- ¿Se comprueba sin fiarse de lo que diga el agente?
- ¿Están fuera del alcance de quien construye el criterio, la ejecución que cuenta y la evidencia que abre la puerta?
- ¿La has visto rechazar un caso incorrecto por la razón prevista y dejar pasar uno correcto?

Mira los permisos que realmente tiene quien construye. Si puede cambiar con qué se le juzga, sustituir el resultado o aprobar su propio trabajo, la puerta sigue a su alcance aunque corra en otra máquina.

## Lo que GDD no es

- No va contra las especificaciones. Hacen falta, y son contexto. Pero una regla no cuenta hasta que la comprueba algo que quien construye no puede tocar. Lo que manda es la puerta, no el documento.
- No sirve para idear el producto. Empieza cuando la idea hay que construirla, y cómo llegas a ella es cosa tuya.
- No es una herramienta. Dice qué hace válida una puerta, no cuáles necesitas ni con qué se construyen.
- No es leerlo todo. Tampoco es no mirar nada: miras donde importa.
- No es ceremonia. Si casi todo sale rojo, revisa qué daño puede causar cada zona y conserva el rojo donde haga falta. Si una puerta ya no aporta, se retira. Si cada cambio te da pereza, algo sobra.
- No es una garantía. Abrir todas las puertas no significa que esté bien, ni que sirva. Por eso las puertas se blindan, existe la marcha atrás y ningún cambio que prometía algo se cierra sin que alguien mire.
- No es solo para software, aunque nació ahí y es donde se ha usado hasta ahora.

## Cómo se mide

Un método que exige hechos a los agentes no puede pedirte un acto de fe: tiene que demostrar que reduce tu carga, atrapa lo que importa, compensa lo que cuesta y escala. Si no consigue demostrarlo, se simplifica.

Esos mismos hechos te dicen qué mejorar de tu plano, y te dejan compararlo con cómo trabajabas antes y con otras formas de trabajar.

Esta versión se apoya en mi experiencia y en lo que publican otros equipos. Los datos propios de GDD llegarán en una próxima versión.

## De dónde viene

GDD no pretende inventar nada: le pone nombre a lo que me ha funcionado a mí y a lo que ha funcionado a otros. Lo que aporta es un lenguaje común, una prueba para saber si una puerta es válida y un recorrido que une riesgo y ajuste.

Cómo se aplica está en [El método](metodo.md). Si una herramienta o la documentación contradicen este manifiesto, manda el manifiesto.
