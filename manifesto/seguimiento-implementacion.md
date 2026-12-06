# Correspondencia entre el borrador 1.0 y la herramienta

Trabajo pendiente de la capa y las skills a partir de la revisión del 29 de noviembre de 2026. La revisión tomó como referencia la implementación `5b84fdf`. Los criterios siguientes permiten comprobar cada ajuste cuando se retome el desarrollo.

| Situación | Qué conviene cambiar | Cómo sabremos que funciona |
|---|---|---|
| Aparece un riesgo sin puerta permanente | Alinear la decisión del encargo y el bloqueo de la entrega con la regla aprobada para riesgos nuevos. | En un cambio amarillo se puede construir mientras se prepara la puerta. Antes de entregar, el registro identifica quién comprobó ese riesgo de forma independiente y el resultado. La comprobación provisional puede ser manual. Un cambio rojo espera a su propia puerta probada. |
| Una refactorización conserva un resultado | Permitir pruebas de caracterización en amarillo. Quien escribe la prueba fija los resultados originales y comprueba en una copia aislada que una desviación se detecta. | Una prueba del carrito pasa con 0 y 1.125 céntimos en la base, rechaza la desviación y vuelve a pasar tras reorganizar el cálculo. El encargo puede avanzar sin subir de color. |
| Una comprobación nueva solo ha demostrado que rechaza | Registrar por separado el caso incorrecto y el correcto. Mostrar si falta evidencia antes de usarla para dar paso a la entrega. | Un control que rechaza tanto un cupón válido como uno caducado sigue pendiente de validación. |
| La integración y el uso ocurren en fechas distintas | Hacer explícito en Preparar cuándo llega el cambio a su público y usar esa señal para iniciar el seguimiento. Una publicación puede incluir una función todavía desactivada. | Si el equipo despliega quincenalmente, una tarea de mantenimiento con siete días de observación sigue pendiente hasta cumplir siete días de exposición sin incidencias registradas. |
| Hay esperas y el consumo solo se conoce en parte | Distinguir atención humana, tiempo de espera y gasto observado. Mostrar qué roles entran en el total y cuándo el entorno puede imponer un presupuesto efectivo. | Una lectura de dos minutos al día siguiente cuenta como dos minutos de atención cuando se hayan medido. Si faltan datos de consumo, el informe identifica la cobertura y el responsable puede consultar la medición externa. |

## Lo que cambia con la 1.0.1

El 5 de diciembre de 2026 cambiaron el Manifiesto y El método. La 0.23.1 de las skills y la capa estaba escrita para el borrador 1.0 y llamaba `gate` a la parada, `check` a la puerta y `case` a la comprobación. La 0.24.0 hace lo de la tercera columna: son las decisiones 225 a 259 de `skills/DESIGN.md`, y queda por ver en un proyecto de verdad.

| Situación | Qué hacía la 0.23.1 | Qué hace la 0.24.0 |
|---|---|---|
| Quien construye quiere preguntarle a una sola puerta | Solo sabe pasarlas todas, en el orden del plano, y corta en el primer fallo. | Se pasa una puerta suelta sin gastar ningún límite. En una pasada entera corre primero la que falló la última vez, luego de la más barata a la más cara, y las baratas cuentan todos sus fallos juntos. |
| Un cambio toca una sola pieza | Cada puerta entra entera o no entra, por un filtro ancho. | Corren las comprobaciones de esa pieza y las que pasan por ella. La pasada entera corre aparte, cada cierto tiempo, y su fallo abre trabajo. |
| Los nombres | `gate`, `check` y `case`, y tres paradas que agrupan las puertas. | El plano y los mensajes usan puerta y comprobación, cada puerta lleva su propio cuándo, y un plano anterior se convierte con una orden. |
| Quien construye necesita tocar algo que nadie previó | El encargo lleva la lista de lo que se puede tocar, y salirse de ella lo para. | El encargo no lleva lista. En cada vuelta se mide lo tocado, y de ahí salen las puertas y el color. |
| El color | Sale de zonas pintadas a mano, y decide qué puertas corren, cuánto razona el modelo y los límites. | Sale de lo protegido y de lo que se ha ganado la confianza; lo demás es provisional. Solo decide quién mira. Una zona de confianza vuelve a provisional cuando algo se cuela en ella. |
| Un arreglo, poner orden o deshacer | Todo cambio paga el encargo completo. | Cada naturaleza tiene su camino, y se contrasta con lo que el cambio toca de verdad. |
| Una comprobación mira donde no es, o una vieja queda mal | Quien construye no puede tocar ninguna y se para. | La corrige, queda a la vista, el cambio sube como mínimo a amarillo y no cuenta hasta que el vigilante la acepta. En zona protegida solo la propone. |
| Un papel tiene una duda | Solo puede pararse. | Pregunta con su prueba y sigue. A la tercera vez que se repite un obstáculo, se avisa. Quien gasta no se sube su propio límite. |
| La persona delega lo rojo | Queda apuntado como dispensas a su nombre, y puede firmarlas quien coordina. | Queda apuntado como un sitio ocupado por un agente ajeno al cambio, y lo que diga no cuenta como aprobación. |
| Coordinar un cambio | Lo hace un agente siguiendo una skill, que acumula el cambio entero. | Lleva el hilo un programa, y cada juicio se pide con el contexto limpio. Quien guía a la persona es un asistente, aparte y opcional. |
| Empezar | Se montan las puertas del proyecto antes del primer cambio. | Se marca lo protegido, se hace inventario si el proyecto ya existía y la primera puerta nace con el primer cambio. Lo que falta queda como deuda por pieza. |
| Cerrar | Se cierra cada cambio. | Se cierra el objetivo, del que pueden colgar varios cambios, y los que esperan veredicto se enseñan juntos. |
