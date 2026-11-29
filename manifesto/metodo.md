# El método de Gate-Driven Development

Marcela Gotta. 1.0 · borrador para revisión. 29 de noviembre de 2026.

Aplicar GDD es repartir bien los papeles y recorrer cinco momentos. Qué puertas pones y con qué las construyes lo decides tú.

## Quién hace qué

| Papel | Qué hace | Qué no puede hacer |
|---|---|---|
| Tú, o tu equipo | Diseñas las puertas: decides cuáles hacen falta, las construyes con ayuda de tus agentes, miras cómo funcionan y las ajustas. Además apruebas donde toca y respondes del resultado | Delegar esa responsabilidad |
| El orquestador | Recibe el cambio, reparte el trabajo y aplica tu plano | Saltarse una puerta o cambiar el plano |
| Quien construye | Es el agente que hace el cambio y pasa las puertas | Tocar el plano, las comprobaciones que lo juzgan o sus propias instrucciones |
| Quien escribe los casos | Otro agente, o una persona. Escribe lo que cada comprobación va a mirar en este cambio | Construir el cambio |
| El vigilante | Otro agente, con el contexto limpio. Revisa el cambio contra lo que tenía que pasar y, donde el riesgo lo pide, lo prueba e intenta hacerlo fallar | Ser quien hizo el trabajo, o aprobar por una persona |

Lo que un vigilante da por bueno nunca cuenta como la aprobación de una persona.

## Preparar: el plano y las puertas

### El plano

Empieza por lo que no cambia de un cambio a otro: para qué es tu producto y qué no puede pasar nunca en él. Después dice cuatro cosas:

- Qué partes son delicadas. Cada parte, con su nivel de riesgo, es una zona. En un equipo, cada zona dice además quién responde de ella: quien puede aceptar lo que ahí puede salir mal, y a quien se pide el sí cuando así lo exige el plano.
- Qué puertas hacen falta, con sus comprobaciones y con el contexto que lleva cada una.
- Qué pide cada nivel de riesgo.
- Cuándo se puede rebajar una comprobación y qué te haría retirar una puerta. Eso se decide aquí, nunca dentro de un cambio.

No lo escribes entero el primer día. Lo de más riesgo sí lo decides al principio: qué es y qué le vas a exigir. Lo verde y lo amarillo pueden esperar a su primer cambio. Un agente puede proponerte cambios, pero el plano solo cambia con tu sí.

### Qué pide cada nivel

No hay una lista fija. Hay proyectos donde un cambio verde sale sin que nadie lo mire, y otros donde hasta el verde espera una aprobación. Lo decides tú, y lo único que no cambia es que a más riesgo se exige más. Si lo decides así, un cambio verde que no sale de sus zonas ni toca nada de lo que lo juzga sale solo con sus comprobaciones de máquina, sin vigilante.

### Las comprobaciones

Se definen en el plano, no en cada cambio. En cada cambio solo se escriben sus casos, que es lo que esa comprobación va a mirar esta vez.

**Cada parte, sus comprobaciones.** En el plano, cada comprobación dice qué parte del proyecto mira, y solo corre cuando el cambio toca esa parte. Si toca dos partes, pasa las comprobaciones de las dos. Así, lo que toca el cambio decide qué comprobaciones pasa, y su nivel de riesgo, cuánto se le exige en cada una.

| Tipo | Qué es | Cómo sabes que sirve |
|---|---|---|
| De máquina | Una prueba automática | Rechaza un caso incorrecto por el motivo previsto y acepta el correcto |
| De vigilante | Otro agente que revisa y, si hace falta, lo prueba | Caza errores conocidos o puestos a propósito y da por buenas muestras que cumplen |
| De persona | Tu aprobación | Puedes devolver un caso que incumple lo acordado y aprobar uno que cumple. Lo que tardas en contestar dice poco de cómo lo leíste |

### Qué puertas pones, y quién las construye

Qué puertas pones lo decides tú. El método no trae una lista, porque depende de tu producto. Sales de lo que es delicado: para cada cosa que puede salir mal, qué tendría que demostrarse antes de seguir.

Las construye una persona con ayuda de un agente, o un equipo con ayuda de sus agentes. El agente ayuda, pero no las decide por ti.

Pueden estar hechas con herramientas que el sector ya da por buenas, o con herramientas creadas para tu producto y tu forma de trabajar. Valen las dos. Lo que hace que algo sea una puerta no es de dónde sale, sino que pase las cuatro preguntas.

Antes de fiarte de una, intentas burlarla a propósito. Es la parte más delicada del método. Para una regla que debe seguir cumpliéndose, conserva un caso válido e introduce un fallo en una copia. La puerta debe aceptar el original y rechazar la copia por ese fallo. Cuando hace falta criterio, como al revisar un texto, acuerda de antemano qué se va a mirar y elige muestras que cumplen y otras que tienen un defecto conocido.

El primer cambio y sus puertas pueden construirse en paralelo, con el criterio decidido de antemano y cada trabajo en manos distintas. Si una puerta todavía no tiene nada real que juzgar, aprovechas el primer cambio para probarla antes de entregarlo. Lo rojo y lo que te pide una norma esperan a que su puerta esté probada. Para los demás riesgos nuevos, Encargar permite acordar una comprobación provisional.

### Cuánto de fuera del alcance está una puerta

Para responder a la tercera pregunta, mira los permisos de quien construye. ¿Puede cambiar el criterio, la ejecución que cuenta, el resultado guardado o la aprobación? Compruébalo desde su propia cuenta. Hay tres grados de protección, y cada uno depende menos de que el agente obedezca:

| Grado | En qué consiste | Hasta dónde llega |
|---|---|---|
| Norma | Se lo pides al agente y miras tú lo que ha tocado | Todavía no es una puerta: vale mientras mires. Nada se lo impide |
| Plataforma | Se lo impiden los permisos del sitio donde trabaja: tiene su propia identidad y no llega a lo protegido | Con eso consigues buena parte. Quien administra todavía puede aflojarlo |
| Motor | Un programa fuera del alcance de quien construye aplica el plano y lleva la cuenta de todo el cambio | Garantiza las reglas que hace cumplir y cuyas pruebas quedan protegidas |

Tu plano dice en cuál estás y qué queda al alcance de quien construye. Lo obligatorio en los tres es que el agente no se juzgue a sí mismo. En Norma no puedes dejarlo trabajar e irte: lo que protege es que mires tú.

## Encargar: de la idea a lo que se va a comprobar

La idea llega como quieras: una especificación, un diseño, una conversación. Todo eso es contexto, y como contexto se queda. Encargar es sacar de ahí lo que tiene que ser cierto:

1. **Las reglas** de lo que el cambio toca: qué se cumple siempre y qué no debe poder pasar. Las que ya estaban escritas se leen, y solo se escriben las que faltan o cambian.
2. **Unos pocos escenarios** de este cambio: una situación concreta y lo que tiene que pasar en ella.
3. **Tres líneas**, si el cambio promete algo a quien lo usa: qué se espera, con qué señal se sabrá y dónde se mirará.

Cada regla dice qué la comprueba. La que no tiene nada que la compruebe se queda como pregunta.

Con eso se estima el riesgo, sobre lo que dice el plano, y apruebas el encargo si tu plano lo pide. Después, quien no va a construir escribe los casos y los deja fuera del alcance de quien construye. Para algo nuevo, se ve faltar lo que has pedido. Para algo que debe conservarse, se parte de un caso que ya funciona y se introduce un fallo para ver que la comprobación lo detecta. Si aún falta ver pasar el caso correcto, se deja apuntado y se completa la prueba antes de confiar la entrega a esa puerta.

Tres situaciones que se resuelven aquí:

- **El encargo trae más de una funcionalidad.** El agente te propone partirlo antes de construir, y decides tú. Cada parte le aporta ya algo a quien usa el producto, así que se entrega y se cierra por separado. Vale también para una funcionalidad grande: primero lo básico que ya sirve, y después el resto. Un trozo que solo no le sirve a nadie no es una parte. La última parte lleva además un escenario que las recorre todas juntas.
- **El cambio trae un riesgo que ninguna puerta mira.** Se vuelve a Preparar. Si el riesgo es rojo o lo cubre una norma, el cambio espera a su puerta antes de entregarse. En los demás casos, puedes aprobar una comprobación independiente provisional. Deja en el encargo qué riesgo cubre, quién la hará, qué resultado permite entregar y quién se ocupa de la puerta permanente. Si la provisional no se puede realizar o falla, la entrega espera.
- **Dudas de que merezca construirse.** Antes de encargarlo, el agente puede mirar un rato acordado, sin construir nada, y decirte lo que ha visto: adelante, falta saber algo o no merece la pena. Descartarlo lo decides tú, y queda apuntado con su razón.

## Ejecutar: pasar las puertas

El agente trabaja y pasa las puertas, una a una.

- **Si se atasca, se para y pregunta.** Acuerdas un presupuesto para cada cambio, junto con los límites de intentos y de tiempo escritos en el plano. Si el gasto total se puede medir y cortar, el presupuesto funciona como tope estricto. Si faltan consumos, deja esa parte como desconocida y aplica los límites de intentos y tiempo. Cuando se agota un límite, no empieza otra ronda.
- **Al terminar, el riesgo se vuelve a mirar.** Cuenta lo que de verdad ha tocado, no lo que declaró. Si sube, el cambio vuelve a Encargar: se escriben los casos del nuevo nivel y tiene que pasarlos.
- **Una comprobación que tocaba y no corrió no cuenta como pasada.** Cada una acaba en uno de cuatro resultados: pasó, falló, no corrió o no tocaba. Para abrir la puerta tienen que pasar todas las bloqueantes que correspondan a ese cambio. La que solo informa deja escrito lo que encontró para quien revisa.
- **Pasar todas las puertas no es acabar.** El cambio está construido, pero todavía no cerrado.

## Cerrar: mirar si sirvió

Integrar un cambio indica que ya forma parte del producto. Para mirar si sirvió, cuenta desde que llegó a las personas o al proceso al que iba dirigido. Una función integrada que todavía está desactivada sigue esperando. Con el cambio ya en uso, se mira si sirvió, contra lo que se escribió al encargarlo. El agente reúne lo que se ve, de donde quien construyó no puede fabricarlo. El veredicto lo das tú, o quien responda del producto en tu equipo: sí, todavía no o no.

- **Un resultado prometido no caduca.** Mientras nadie ha mirado, el cambio espera a la vista. No se cierra solo, no se cancela y no frena lo siguiente.
- **Un no también cierra.** Lo que haya que hacer después es un encargo nuevo.
- **Lo que no promete nada se cierra solo.** El plano dice qué mantenimiento entra aquí y qué plazo le das desde su entrada en uso. Una errata, por ejemplo, puede cerrarse al pasar ese plazo sin incidencias registradas. Si se ha comunicado un fallo o se ha deshecho el cambio, vuelve a la persona.

## Ajustar: lo que se sabe de cada puerta

De cada puerta queda apuntado qué rechazó, cuánto tardó, cuántas veces devolvió un cambio y qué se le escapó. Para saber esto último, cada arreglo dice qué cambio arregla.

Con esos hechos delante, ajustar es una de estas tres cosas:

- **Blindar.** Lo que se coló se convierte en comprobación. Si además pasó por delante de un vigilante, se añade a su examen. Si se coló porque nadie lo había escrito, pasa a ser una regla, con lo que la comprueba.
- **Rebajar o retirar.** Si una puerta lleva tiempo sin cazar nada, ponle un caso malo conocido y mira qué lo rechazaría si la quitaras. Con lo que cuesta y lo que aún protege, decides si rebajarla o retirarla. La regla del producto sigue vigente y necesita una forma de comprobarse. Si la regla también ha dejado de tener sentido, cambiarla es otra decisión tuya.
- **Explorar.** Mirar una zona a propósito, sin guion, encuentra las puertas que faltan antes de que algo se cuele.

### Las cifras que avisan

Para no depender de acordarte, en el plano escribes de antemano las cifras que abren una propuesta de ajuste. Por ejemplo, cuántas veces seguidas una comprobación no ha rechazado nada, o cuántos encargos seguidos has aprobado sin corregir. La propuesta no cambia nada sola, y lo de más riesgo nunca se propone rebajar.

### Los estados de una comprobación

- **Bloquea.** Es lo normal: si falla, el cambio no pasa.
- **Informa.** Corre y deja escrito el resultado sin parar el cambio. Así puede empezar una comprobación nueva.
- **En cuarentena.** La que da resultados distintos sobre lo mismo deja de bloquear un tiempo, con una regla que has aprobado tú.

En rojo, todas bloquean.

Todo ajuste cambia el plano, así que se vuelve a Preparar y lo apruebas tú.

## Cómo se mide

GDD tiene que demostrar cuatro cosas en tu proyecto:

| Qué | La pregunta | Cómo se mide |
|---|---|---|
| Carga | ¿Te quita trabajo? | Tus minutos de trabajo activo por cambio y las preguntas que recibes. Aparte, el tiempo que el cambio espera tu respuesta |
| Lo que atrapa | ¿Caza lo que importa? | Qué comprobación falla en cada puerta, cuántos cambios pasan a la primera y qué se escapa |
| Coste | ¿Compensa? | Lo que tarda cada comprobación, cuánto gasto se ha podido medir por papel y qué parte falta |
| Escala | ¿Aguanta al crecer? | Lo mismo, separado por nivel de riesgo |

Si una pregunta llega por la noche, las horas hasta que la lees cuentan como espera. Tus minutos de trabajo son los que dedicas a revisarla y contestar. Si el entorno solo comunica el gasto de algunos agentes, el total conocido es parcial.

Cada cifra se lee con las demás. Si tu carga baja pero se cuela más, no has ahorrado: lo has movido.

Se compara contra tu propio proyecto, antes y después. La línea base, que es cómo trabajabas antes de empezar, se mide primero y se apunta en el plano. Y el umbral para simplificar se fija de antemano: si GDD no justifica su coste, lo que sobra se quita.

Los datos se quedan en tu proyecto.
