# El método de Gate-Driven Development

Marcela Gotta. 1.0.3 · borrador para revisión. 11 de diciembre de 2026.

Aplicar GDD es repartir bien los papeles y recorrer cinco momentos. Qué puertas pones y con qué las construyes lo decides tú.

## Quién hace qué

| Papel | Qué hace | Qué no puede hacer |
|---|---|---|
| Tú, o tu equipo | Dices para qué es cada cambio. Diseñas las puertas: decides cuáles hacen falta, las construyes con ayuda de tus agentes, miras cómo funcionan y las ajustas. Entras donde tu plano dice que quieres estar, dices si lo hecho sirvió y respondes del resultado | Delegar esa responsabilidad |
| El asistente | Te guía y decide por ti lo que le delegues. Es opcional | Construir, o aprobar en tu nombre |
| El orquestador | Coordina: lleva el orden, reparte el trabajo, propone las partes de lo que pides, redacta sus escenarios y contesta lo que cabe dentro del objetivo. Puede ser un programa, un agente o las dos cosas | Construir, saltarse una puerta, cambiar el plano, bajar un color o subirse sus propios límites |
| Quien escribe las comprobaciones | Otro agente, o una persona. Ata cada escenario del cambio a lo que una puerta va a mirar | Construir ese cambio |
| Quien construye | Es el agente que hace el cambio y cruza las puertas | Decidir qué se hace, tocar el plano o lo que se le exige, o dar el cambio por hecho |
| El vigilante | Otro agente, con el contexto limpio. Revisa el cambio contra lo que tenía que pasar y, donde el riesgo lo pide, lo prueba e intenta hacerlo fallar | Ser quien hizo el trabajo, o aprobar por una persona |

Lo que un vigilante da por bueno nunca cuenta como la aprobación de una persona. Tampoco lo que diga un agente al que hayas sentado en tu sitio.

Quien coordina no acumula el cambio entero en la cabeza. Cada juicio que hace, como partir lo que pides o contestar una pregunta, empieza con el contexto limpio y solo con lo que necesita.

## Preparar: el plano y las puertas

### El plano

Empieza por lo que no cambia de un cambio a otro: para qué es tu producto y qué no puede pasar nunca en él. Después dice cuatro cosas:

- Qué puertas hay. De cada una, qué mira, cuándo se activa y qué contexto lleva.
- Qué zonas están protegidas y quién es el dueño de cada una: quien puede aceptar lo que ahí puede salir mal, y a quien se pide el sí.
- Qué zonas se han ganado la confianza, cada una con su motivo y su fecha.
- Qué pide cada color, qué límites tiene un cambio y cuándo se puede rebajar o retirar una puerta. Eso se decide aquí, nunca dentro de un cambio.

Son cosas con ritmos distintos. Las zonas protegidas casi no cambian. Las de confianza crecen. Por eso van mejor separadas que mezcladas en un solo documento.

No lo escribes entero el primer día. Lo protegido sí lo decides al principio: lo que no se puede deshacer, lo que te pide una norma y lo que juzga a lo demás. Todo lo otro nace provisional y no hace falta escribirlo en ningún sitio. Un agente puede proponerte cambios, pero el plano solo cambia con tu sí.

### Las tres zonas

| Zona | Qué es | Color |
|---|---|---|
| Protegida | Si se pierde o se deshace mal, el daño es grande, o es lo que juzga a las demás. Tiene dueño | Rojo |
| Provisional | Lo que nace, y todavía no se sabe a cuál de las otras dos irá | Amarillo |
| De confianza | Lo que se ha ganado el verde con lo que sus puertas han demostrado | Verde |

Una zona es protegida por lo que es, no por no tener puertas todavía. Lo que aún no tiene puertas es provisional.

| De | A | Cuándo | Quién |
|---|---|---|---|
| Nace | Provisional | Siempre, salvo lo de la fila siguiente | Nadie tiene que decidirlo |
| Nace | Protegida | Ya sabes que es delicada | Tú, al encargar |
| Provisional | De confianza | El vigilante lleva un tiempo sin encontrar nada que las puertas no hubieran visto, y los ejemplos ocultos pasan a la primera | Tú, con ese dato delante |
| Provisional | Protegida | Aparece algo que no se puede deshacer | Cualquiera puede subirla, diciendo por qué |
| De confianza | Provisional | Algo se cuela ahí | Sola, al quedar apuntado lo que se coló |

### Qué pide cada color

El color no decide qué puertas cruza un cambio. Eso lo decide lo que toca. El color decide quién mira además de las puertas, y sirve para que mires menos: donde el daño es pequeño, te apartas.

No hay una lista fija. De serie: en verde no mira nadie más; en amarillo apruebas tú lo que tiene que ser cierto y revisa un vigilante; en rojo, además, revisas tú el cambio al final. Al preparar se te pregunta cuánto quieres estar, y puedes cambiarlo cuando quieras: hay quien aprueba todos los escenarios, sea cual sea el color, y quien solo quiere ver lo rojo. Un equipo puede no pedir a nadie, o pedir una persona o dos. Lo decides tú, y lo único que no cambia es que a menos riesgo, menos miradas.

Si sientas a un agente en tu sitio para lo rojo, tiene que ser uno que no haya participado en ese cambio: que no lo haya coordinado, ni construido, ni le haya puesto comprobaciones. Queda apuntado como lo que es, un agente en tu sitio, y no como una aprobación tuya. Lo que no se puede deshacer lo confirmas tú.

### Las puertas y sus comprobaciones

Las puertas se definen en el plano, no en cada cambio. En cada cambio solo se escriben sus comprobaciones, que es lo que cada puerta va a mirar esta vez.

**Cada puerta mira lo suyo.** En el plano, cada puerta dice qué parte del proyecto mira. Una comprobación corre cuando cambia lo que mira, o cuando le toca por calendario. Si un cambio toca una parte del producto (una pieza), corren todas las comprobaciones de esa pieza. De lo que depende de ella, corren las que pasan por lo tocado. Lo demás no corre.

**Las puertas no van en fila.** Cada una se activa por lo suyo: porque han tocado lo que mira, porque ha pasado el tiempo acordado o porque acaba de ocurrir algo, como una entrega. Una puerta que corre después de entregar no puede parar el cambio: su fallo abre trabajo. Por eso lo que no se puede deshacer se comprueba siempre antes.

| Tipo | Qué es | Cómo sabes que sirve |
|---|---|---|
| De máquina | Una prueba automática | Rechaza una entrega incorrecta por el motivo previsto y acepta la correcta |
| De vigilante | Otro agente que revisa y, si hace falta, lo prueba | Caza errores conocidos o puestos a propósito y da por buenas muestras que cumplen |
| De persona | Tu aprobación | Puedes devolver algo que incumple lo acordado y aprobar algo que cumple. Lo que tardas en contestar dice poco de cómo lo leíste |

### Qué puertas pones, y quién las construye

Qué puertas pones lo decides tú. El método solo trae un suelo, el mismo para cualquier producto, y una forma de hacerlo crecer: lo demás depende de lo que estés construyendo.

Las construye una persona con ayuda de un agente, o un equipo con ayuda de sus agentes. El agente ayuda, pero no las decide por ti.

Pueden estar hechas con herramientas que el sector ya da por buenas, o con herramientas creadas para tu producto y tu forma de trabajar. Valen las dos. Lo que hace que algo sea una puerta no es de dónde sale, sino que pase las cuatro preguntas.

No montes puertas antes de tener un cambio delante. La primera nace con el primer cambio que la necesita, con lo que tiene que ser cierto decidido de antemano y cada trabajo en manos distintas. Una puerta construida imaginando cómo va a ser el producto se imagina mal, y se termina de ajustar con un cambio de verdad.

Antes de fiarte de una, intentas burlarla a propósito. Es la parte más delicada del método. Para una regla que debe seguir cumpliéndose, conserva un ejemplo válido e introduce un fallo en una copia. La puerta debe aceptar el original y rechazar la copia por ese fallo. Cuando hace falta criterio, como al revisar un texto, acuerda de antemano qué se va a mirar y elige muestras que cumplen y otras que tienen un defecto conocido.

En lo protegido y en lo que te pide una norma, el primer cambio espera a que su puerta esté probada.

### Cómo crecen

Imagina que tu primer objetivo es un botón: añadir un producto al carrito. Si en ese cambio montas el linter, las pruebas de cada pieza, las de integración, las de punta a punta, una auditoría de accesibilidad y la comparación con el diseño, el botón tarda una tarde en salir. Y la mitad de esas comprobaciones se romperán la semana que viene, cuando la página cambie, sin que haya ningún fallo.

Para no llegar ahí, las comprobaciones se ordenan en escalones, según cuánto producto ponen en marcha:

| Escalón | Qué mira | En la tienda |
|---|---|---|
| La forma | La obra sin ponerla en marcha | El linter, los tipos, que el carrito no use el cobro por dentro |
| Cada pieza | Una pieza sola, y una regla que decide ella | El total con un descuento |
| Piezas juntas | Lo que solo existe cuando dos piezas se encuentran | Que el carrito guarde lo que añades y lo lea bien |
| El todo | El producto entero, usado como se usa | Que la tienda arranque; más adelante, comprar y pagar |

Encima van el vigilante y tú, y a quién de los dos le toca mirar lo decide el color.

Abajo hay muchas, son rápidas y, cuando fallan, te dicen qué regla se ha roto. Arriba hay pocas, tardan más y solo te dicen que algo no funciona. Por eso cada escenario se comprueba en el escalón más bajo que lo puede ver, un escalón no repite lo que ya mira el de abajo, y los de arriba solo corren si pasan los de abajo. El escalón lo marca cuánto producto pone en marcha la comprobación, no de qué tipo es: la accesibilidad, por ejemplo, empieza en la forma, con las reglas del linter, y llega al todo cuando se audita la página entera.

**El suelo.** Desde su primer cambio, cualquier proyecto lleva dos comprobaciones: la forma, con las fronteras entre sus piezas, y el arranque, una sola, que mira que el producto arranca y enseña datos de verdad. Cuestan segundos y cazan justo lo que más duele, el cascarón: todo en verde y la tienda no arranca.

**Piezas con fronteras.** El producto se construye en piezas, y una pieza solo usa a otra por su entrada. Así un cambio toca poco, y solo corren las puertas de lo que ha tocado y de lo que depende de ello.

**Para subir hace falta un motivo.** Una comprobación entra por una de tres razones: la pide un escenario del cambio, se ha colado algo que ella habría cazado, o hay algo que no se puede deshacer, o que pide una norma, y tiene que estar antes de que pueda hacer daño. Lo demás espera, apuntado con lo que lo hará entrar: «antes de publicar, la auditoría de accesibilidad». Las de arriba suelen llegar cuando lo que miran deja de cambiar cada día.

La mutación no es un escalón. Pone a prueba la pirámide entera, para ver si sus comprobaciones cazan los fallos que tienen que cazar, y por eso entra al ajustar.

### Si el proyecto ya existía

Haces inventario. Lo que el proyecto ya usa para comprobarse son puertas que nadie había apuntado. Cada una se pasa una vez sobre lo que hay y quedan tres datos: si pasa, cuánto tarda y, pasándola dos veces, si da lo mismo. No arreglas ni rehaces ninguna antes de usarla. La que hoy falla queda apuntada como rota y no bloquea; arreglarla o retirarla lo decides tú.

Lo que el método necesita y el proyecto no trae es deuda. La de cada pieza tiene tres clases: escenarios que faltan, comprobaciones que faltan y fallos que ya estaban. Se paga al tocar la pieza, o cuando tú lo decidas. Lo primero, lo protegido que no tiene puertas.

Mientras tanto vale una regla: no empeorar. La puerta falla por lo que el cambio añade. Lo que ya fallaba sale como aviso, y la deuda solo puede bajar.

Antes de tocar una pieza vieja que nada comprueba, se deja escrito lo que hace hoy: primero sus escenarios y después lo que los comprueba. Un escenario sacado de lo que ya existe cuenta lo que el producto hace, que no siempre es lo que tenía que hacer. Queda como observado hasta que tú lo confirmas, y lo que no confirmas se convierte en un arreglo.

Nada nace de confianza aunque el proyecto tenga años. Lo que conoces bien lo puedes bajar tú a confianza, con tu motivo.

### Cuánto de fuera del alcance está una puerta

Para responder a la tercera pregunta, mira los permisos de quien construye. ¿Puede cambiar lo que se le exige, la ejecución que cuenta, el resultado guardado o la aprobación? Compruébalo desde su propia cuenta. Hay tres grados de protección, y cada uno depende menos de que el agente obedezca:

| Grado | En qué consiste | Hasta dónde llega |
|---|---|---|
| Norma | Se lo pides al agente y miras tú lo que ha tocado | Todavía no es una puerta: vale mientras mires. Nada se lo impide |
| Plataforma | Se lo impiden los permisos del sitio donde trabaja: tiene su propia identidad y no llega a lo protegido | Con eso consigues buena parte. Quien administra todavía puede aflojarlo |
| Motor | Un programa fuera del alcance de quien construye aplica el plano y lleva la cuenta de todo el cambio | Garantiza las reglas que hace cumplir y cuyas pruebas quedan protegidas |

Tu plano dice en cuál estás y qué queda al alcance de quien construye. Lo obligatorio en los tres es que el agente no se juzgue a sí mismo. En Norma no puedes dejarlo trabajar e irte: lo que protege es que mires tú. Las zonas protegidas son lo primero que merece subir a Plataforma, porque ahí el dueño lo es de verdad.

## Encargar: de la idea a lo que se va a comprobar

La idea llega como quieras: una especificación, un diseño, una conversación. Todo eso es contexto, y como contexto se queda. Encargar es sacar de ahí tres cosas:

1. **El objetivo.** Para qué pides el cambio, con una línea más: cómo sabrás si sirvió y dónde lo vas a mirar.
2. **Las reglas** de lo que el cambio toca: qué se cumple siempre y qué no debe poder pasar. Las que ya estaban escritas se leen, y solo se escriben las que faltan o cambian.
3. **Unos pocos escenarios:** una situación concreta y lo que tiene que pasar en ella, con sus valores. Los de una misma cosa que alguien hace con el producto forman un caso de uso.

No tienes que redactarlo tú. Dices lo que quieres con tus palabras y el orquestador propone las partes y escribe los escenarios. Los confirmas tú donde tu plano diga, antes de que nadie construya; de serie, en amarillo y en rojo. Además, otro agente los lee con el contexto limpio contra tu objetivo, salvo en rojo cuando ya los has confirmado tú.

Cada regla dice qué la comprueba. La que no tiene nada que la compruebe se queda como pregunta.

### El camino depende de la naturaleza del cambio

No todos los cambios piden lo mismo antes de construirse.

| Naturaleza | Qué se escribe antes | Qué lo juzga |
|---|---|---|
| Algo nuevo | El objetivo, sus escenarios y sus comprobaciones | Las puertas de lo que toca, con las comprobaciones nuevas |
| Un arreglo | Una comprobación que falle antes del arreglo y pase después | Las puertas de lo que toca, con esa |
| Poner orden sin cambiar lo que hace | Nada | Las comprobaciones que ya hay |
| Lo que explica el producto | Nada | Lo que haya. Si no cruza ninguna puerta, queda apuntado así y lo mira alguien |
| Lo que rodea al producto | Nada | Lo que haya, y siempre una persona si toca lo que juzga a lo demás |
| Un cambio en las propias comprobaciones | Nada | Su propia puerta: fallos puestos a propósito que esas comprobaciones tienen que cazar. No es de quien construye: es cuidar las puertas |
| Deshacer | Nada | Nada nuevo. Deja una pregunta: qué comprobación faltó |
| Pagar deuda de una pieza vieja | Los escenarios de lo que hace hoy, que confirmas tú | Las comprobaciones que se les atan |

Un cambio que retira algo que antes era cierto lleva una marca. Sube su color, porque otros contaban con lo que se retira, y antes de construir se buscan de una vez las comprobaciones viejas que deja mal.

La naturaleza se dice en una palabra al empezar y se contrasta con lo que el cambio toca de verdad. Y un cambio que no cruza ninguna puerta no "pasó": queda apuntado que no cruzó ninguna. Contarlos enseña dónde faltan.

### Escribir las comprobaciones

Quien no va a construir ata cada escenario a lo que una puerta va a mirar. Para algo nuevo, se ve faltar lo que has pedido. Para algo que debe conservarse, se parte de algo que ya funciona y se introduce un fallo para ver que la comprobación lo detecta. Si aún falta ver pasar lo correcto, se deja apuntado y se completa la prueba antes de confiar la entrega a esa puerta.

Una comprobación tiene dos partes. Qué exige sale del escenario y se sabe antes de construir. Cómo mira, que es por dónde llega a lo construido, depende de cómo se construya, y antes solo se puede suponer. Lo intocable es lo primero.

En zona provisional y en zona protegida, las comprobaciones llevan además ejemplos ocultos: ejemplos de más de los mismos escenarios, que quien construye no ve y que solo corren al juzgar. Estudias con ejercicios del tema y en el examen salen otros.

### Lo que se resuelve aquí

- **Lo que pides trae más de un objetivo, o mezcla naturalezas.** Un cambio lleva un objetivo y una naturaleza. El orquestador te propone partirlo antes de construir, y decides tú. Si se parte por objetivos, cada parte le aporta ya algo a quien usa el producto y se entrega por separado. Si se parte por naturaleza, cada parte sigue el camino de la suya. Vale también para algo grande: primero lo básico que ya sirve, y después el resto. Un trozo que solo no le sirve a nadie no es una parte. La última parte lleva además un escenario que las recorre todas juntas.
- **Dos cambios chocan en lo que tiene que ser cierto.** Se ve aquí, antes de construir. Si el objetivo o los escenarios de un cambio contradicen los de otro que sigue abierto, el orquestador levanta la mano y decide quien está a cargo. Que dos cambios toquen lo mismo no es un choque.
- **El cambio trae un riesgo que ninguna puerta mira.** Lo mira alguien: un vigilante, o tú si es delicado. Si el riesgo es rojo o lo cubre una norma, el cambio espera a su puerta antes de entregarse.
- **Dudas de que merezca construirse.** Antes de encargarlo, el agente puede mirar un rato acordado, sin construir nada, y decirte lo que ha visto: adelante, falta saber algo o no merece la pena. Descartarlo lo decides tú, y queda apuntado con su razón.

## Ejecutar: cruzar las puertas

El agente trabaja y cruza las puertas que le tocan.

- **Preguntarle a una puerta es barato.** Mientras trabaja, el agente puede pasar una sola puerta cuantas veces quiera, y eso no gasta ningún límite. Juzgar el cambio es pasar todas las que le tocan, una vez.
- **El orden se calcula cada vez.** Primero la puerta que está en duda: la que falló la última vez, o la que mira justo lo que el cambio persigue. Después, de la más barata a la más cara. Las baratas corren todas y cuentan sus fallos juntos, para que se arreglen en una sola vuelta. Las caras, solo si las baratas han pasado. Lo único fijo es lo que depende de verdad: la que mira que nadie haya tocado lo que juzga va primero.
- **Quien construye toca lo que haga falta.** El encargo no trae una lista de lo que puede tocar. En cada vuelta se mira lo tocado: de ahí salen las puertas que corren y el color. Si el color sube, entra quien diga ese color. Un agente puede subirlo, o proponer bajarlo; bajarlo lo decides tú.
- **Si un escenario está mal o calla, se pregunta.** Quien lo encuentra lo dice en una línea, con su prueba, y sigue con lo demás. Contesta el orquestador si la respuesta cabe dentro del objetivo, y tú si lo cambia o toca una zona protegida. Se corrige ese escenario, no el encargo entero.
- **Una comprobación que mira donde no es se puede corregir.** Lo mismo vale para una comprobación vieja que el cambio deja mal. Quien construye la corrige y sigue. Queda a la vista que la ha tocado, el cambio sube como mínimo a amarillo y el vigilante la acepta o no con una pregunta: ¿sigue exigiendo lo mismo que el escenario? En zona protegida, propone la corrección y no la aplica.
- **Varios cambios pueden ir a la vez,** aunque toquen lo mismo. Antes de entrar, cada uno se pone encima de lo que ya entró y vuelve a cruzar sus puertas. Si no encajan, lo resuelve quien construyó el que llega después.
- **Nada se queda dando vueltas.** Acuerdas un presupuesto para cada cambio, junto con los límites de intentos y de tiempo escritos en el plano. Si el gasto total se puede medir y cortar, el presupuesto funciona como tope estricto. Si faltan consumos, deja esa parte como desconocida y aplica los límites de intentos y tiempo. A la tercera vez que aparece el mismo obstáculo, se avisa sin esperar al límite. Cuando un límite salta, se enseña en qué se ha ido el cambio y hay tres salidas: partirlo, preguntar a quien decide o seguir dejando escrito el motivo. Quien gasta no se sube su propio límite.
- **Empezar limpio no se niega nunca.** Un agente continúa su trabajo mientras sea el mismo cambio y la misma tarea. Tras un aviso de repetición, el siguiente intento empieza con ojos nuevos y con un relevo corto: qué se intentó, qué falló y con qué prueba.
- **Una puerta que tocaba y no corrió no cuenta como pasada.** Cada una acaba en uno de cuatro resultados: pasó, falló, no corrió o no tocaba. Para entregar tienen que pasar todas las que le tocan a ese cambio y bloquean. La que solo informa deja escrito lo que encontró para quien revisa.
- **Cruzar todas las puertas no es acabar.** El cambio está construido, pero su objetivo todavía no está cerrado.

Una medición vale más que una explicación. Cada vez que algo pide prueba (una pregunta, una corrección, subir un color, bajar una zona), la prueba se apunta junto a la decisión, con la misma forma: qué se midió, sobre qué versión, el resultado y cómo repetirlo.

## Cerrar: mirar si sirvió

Que un cambio ya forme parte del producto no quiere decir que esté en uso. Para mirar si sirvió, cuenta desde que llegó a las personas o al proceso al que iba dirigido. Lo que ya está dentro pero nadie puede usar todavía sigue esperando.

Se cierra el objetivo, no cada cambio. Con lo hecho ya en uso, se mira contra la línea que se escribió al encargarlo. El agente reúne lo que se ve, de donde quien construyó no puede fabricarlo. El veredicto lo das tú, o quien responda del producto en tu equipo: sí, todavía no o no.

- **Un objetivo no caduca.** Mientras nadie ha mirado, espera a la vista. No se cierra solo, no se cancela y no frena lo siguiente. Pero estorba: se te recuerda al abrir otro, y hay un límite de objetivos sin veredicto que avisa.
- **Un no también cierra.** Lo que haya que hacer después es un encargo nuevo. Si todo cruzó sus puertas y aun así no sirvió, mira los escenarios: estaba mal lo que se escribió que tenía que ser cierto.
- **Lo que no trae objetivo nuevo no espera veredicto.** Un arreglo, o poner orden, los juzgan sus puertas. Vuelven a ti si después se comunica un fallo o se deshace el cambio.

Cierras en la misma sentada en que cuidas las puertas, porque una cosa alimenta a la otra: lo que ves al cerrar te enseña qué puertas faltan.

## Ajustar: lo que se sabe de cada puerta

Aquí es donde más vale tu criterio. De cada puerta queda apuntado qué rechazó, cuánto tardó, cuántas veces devolvió un cambio y qué se le escapó. Para saber esto último, cada arreglo dice qué cambio arregla.

Queda apuntado también de quién fue cada fallo, y no lo declara nadie: sale de lo que cambió entre el fallo y el pase. Si cambió el producto, el fallo era del producto. Si cambió la comprobación, era de la puerta. Si no cambió nada y al repetir pasó, era del entorno.

Lo que las puertas no enseñan es lo que falta, porque solo ven lo que miran. Eso se ve usando el producto.

Con esos hechos delante, ajustar es una de estas cosas:

- **Blindar.** Lo que se coló se convierte en comprobación. Si además pasó por delante de un vigilante, se añade a su examen. Si se coló porque nadie lo había escrito, pasa a ser una regla, con lo que la comprueba. Y si se coló en una zona de confianza, esa zona vuelve a provisional.
- **Rebajar o retirar.** Si una puerta lleva tiempo sin cazar nada, ponle un fallo conocido y mira qué lo rechazaría si la quitaras. Con lo que cuesta y lo que aún protege, decides si rebajarla o retirarla. La regla del producto sigue vigente y necesita una forma de comprobarse. Si la regla también ha dejado de tener sentido, cambiarla es otra decisión tuya.
- **Dar confianza.** Bajas a zona de confianza la que se lo ha ganado, con el dato que lo demuestra.
- **Pagar deuda.** Pides que se escriban los escenarios y las comprobaciones de una pieza vieja.
- **Explorar.** Mirar una zona a propósito, sin guion, encuentra las puertas que faltan antes de que algo se cuele.

### Las cifras que avisan

Para no depender de acordarte, en el plano escribes de antemano las cifras que abren una propuesta de ajuste. Por ejemplo, cuántas veces seguidas una puerta no ha rechazado nada, cuántos cambios seguidos lleva el vigilante sin encontrar nada nuevo en una zona, o cuántos encargos seguidos has aprobado sin corregir. La propuesta no cambia nada sola, y lo protegido nunca se propone rebajar.

### Los estados de una puerta

- **Bloquea.** Es lo normal: si falla, el cambio no pasa.
- **Informa.** Corre y deja escrito el resultado sin parar el cambio. Así puede empezar una puerta nueva.
- **En cuarentena.** La que da resultados distintos sobre lo mismo deja de bloquear un tiempo, con una regla que has aprobado tú.

En rojo, todas bloquean.

Lo que cambia el plano (una puerta nueva, rebajada o retirada, o una zona que baja a confianza) vuelve a Preparar y lo apruebas tú. Que una zona vuelva a provisional no espera a nadie.

## Cómo se mide

GDD tiene que demostrar cuatro cosas en tu proyecto:

| Qué | La pregunta | Cómo se mide |
|---|---|---|
| Carga | ¿Te quita trabajo? | Tus minutos de trabajo activo por cambio y las preguntas que recibes. Aparte, el tiempo que el cambio espera tu respuesta |
| Lo que atrapa | ¿Caza lo que importa? | Qué falla en cada puerta y de quién era el fallo, cuántos cambios pasan a la primera y qué se escapa |
| Coste | ¿Compensa? | Lo que tarda cada puerta, cuánto gasto se ha podido medir por papel y qué parte falta |
| Escala | ¿Aguanta al crecer? | Lo mismo, separado por color |

Si una pregunta llega por la noche, las horas hasta que la lees cuentan como espera. Tus minutos de trabajo son los que dedicas a revisarla y contestar. Si el entorno solo comunica el gasto de algunos agentes, el total conocido es parcial.

Cada cifra se lee con las demás. Si tu carga baja pero se cuela más, no has ahorrado: lo has movido.

Se compara contra tu propio proyecto, antes y después. La línea base, que es cómo trabajabas antes de empezar, se mide primero y se apunta en el plano. Y el umbral para simplificar se fija de antemano: si GDD no justifica su coste, lo que sobra se quita.

Los datos se quedan en tu proyecto.
