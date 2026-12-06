# Correspondencia entre el Manifiesto y la herramienta

## Revisión del 29 de noviembre de 2026

La revisión tomó como referencia la implementación `5b84fdf`. Desde entonces han cambiado el método y la herramienta.

| Situación | Qué hace la capa |
|---|---|
| Aparece un riesgo sin puerta | El vigilante mira las rutas que ninguna puerta cubrió. Si el riesgo de producto es rojo, el cambio espera a la puerta que añade el papel de comprobaciones y que apruebas con el encargo. Si lo que cambia es el CI, el plano o las herramientas de las puertas, te toca mirarlo a ti. |
| Una refactorización conserva un resultado | `@preserve` pide que la misma prueba pase en la base y rechace una desviación en una copia que se tira. |
| Una comprobación nueva ha demostrado que rechaza | El registro distingue `rejects` y `passes`. Un arreglo necesita demostrar el fallo en la base. Una puerta nueva para trabajo protegido necesita también una prueba que pase y otra que rechace un fallo sembrado. |
| Integrar un cambio y ponerlo en uso ocurren en fechas distintas | Con `closing.from: release`, la capa espera a que un `gdd release` que contenga el cambio ponga en uso lo que sirve al objetivo. Las tareas de mantenimiento acaban al entregar. |
| Hay esperas y solo se conoce parte del gasto | El tope de tiempo deja fuera las esperas por una decisión. `gdd metrics --observations` exporta observaciones y el registro conserva el consumo que cada papel comunicó, con sus huecos. |

Queda medir cuánto tiempo de atención activa ahorra, qué cambia en el coste total y qué llega a detectar en un proyecto de otra persona. Cuando el entorno ofrece un presupuesto propio, hace falta medir su efecto junto al consumo observado.

## La versión 0.24.0

El 5 de diciembre de 2026 cambiaron el Manifiesto y El método. Las decisiones 225 a 290 de `skills/DESIGN.md` llevan esos cambios a las skills y a la capa.

| Situación | Qué hacía la 0.23.1 | Qué hace la 0.24.0 |
|---|---|---|
| Quien construye quiere preguntarle a una sola puerta | Solo sabe pasarlas todas, en el orden del plano, y corta en el primer fallo. | Puede probar una puerta o la fila que le toca sin gastar una vuelta. Al juzgar, el sello va primero y se respeta el orden de las dependencias. Las baratas corren todas y dan sus fallos juntos. Las caras esperan a que pasen las baratas. |
| Un cambio toca una sola pieza | Cada puerta entra entera o no entra, por un filtro ancho. | Cada puerta declara qué rutas mira y qué la dispara. El ejecutor que admite rutas recibe las que le corresponden. Las pasadas de calendario y de después del despliegue dejan su resultado y abren un trabajo por puerta y commit si fallan. |
| Los nombres | `gate`, `check` y `case`, y tres paradas que agrupan las puertas. | `gate` es la puerta y `check` es lo que mira. `gdd upgrade-blueprint --split` separa la configuración, lo protegido y la confianza. Enseña qué puertas y colores saldrían antes de que apruebes el plano convertido. |
| Quien construye necesita tocar algo que nadie previó | El encargo lleva la lista de lo que se puede tocar, y salirse de ella lo para. | Si no hay estimación, el amarillo de partida es provisional. Después de construir, la capa toma de Git lo que se tocó y lo usa para leer el riesgo y elegir las puertas. Si dos cambios comparten archivos, el segundo incorpora lo que ya entró y vuelve a pasar sus puertas. |
| El color | Sale de zonas pintadas a mano, y decide qué puertas corren, cuánto razona el modelo y los límites. | Lo protegido es rojo y lo que se ganó la confianza es verde. El resto empieza provisional. El color decide quién más mira y en rojo bloquean todas las puertas que aplican. Si algo se cuela y se registra su arreglo o se deshace, las reglas de confianza afectadas vuelven a provisional. |
| Un arreglo, poner orden o deshacer | Todo cambio paga el encargo completo. | Cada naturaleza tiene su recorrido. En lo nuevo y los arreglos, cada escenario lleva su prueba de rechazo antes de construir. Al deshacer, la capa propone una reversión que deja fuera la contabilidad y abre la pregunta por la comprobación que faltó. |
| Una comprobación mira donde no es, o una vieja queda mal | Quien construye no puede tocar ninguna y se para. | Quien construye puede rectificar dónde mira una prueba fuera de lo protegido. Nombra el escenario y da la medición. El cambio sube al menos a amarillo y el vigilante juzga cada corrección. Si la zona está protegida, quien construye propone el parche para que el papel de comprobaciones lo juzgue y lo selle. |
| Un papel tiene una duda | Solo puede pararse. | Pregunta con su prueba y puede terminar el resto. Si un mismo obstáculo aparece tres veces, la capa avisa. Los topes pertenecen al cambio y quien gasta queda fuera de su aprobación. |
| La persona delega lo rojo | Queda apuntado como dispensas a su nombre, y puede firmarlas quien coordina. | Un agente ajeno al cambio ocupa tu sitio para una decisión reversible. Su sí figura como delegado. Si no hay vuelta atrás, el cambio es rojo y lo confirmas tú. |
| Coordinar un cambio | Lo hace un agente siguiendo una skill, que acumula el cambio entero. | La capa lleva el hilo desde un objetivo registrado. Los juicios y la lectura en frío son trabajos de nivel profundo en el plano nuevo. Tu asistente te trae las decisiones y cada papel lleva su propia sesión. |
| Empezar | Se montan las puertas del proyecto antes del primer cambio. | Marcas lo protegido y, si el proyecto ya existe, haces inventario de puertas y deuda por pieza. Apruebas el plano antes de trabajar. La primera puerta nace con el primer cambio cuyas comprobaciones aún no tienen una que las ejecute. |
| Cerrar | Se cierra cada cambio. | Un objetivo puede reunir varios cambios. La capa muestra los que esperan tu veredicto, con los más antiguos primero, y guarda qué puerta faltó si se lo dices. |
