# Cambios

## 0.2.1

- Con la ventana a media pantalla (casi tan alta como ancha, o más), Grabar queda en el centro con la onda reducida a una franja, que se bordea en rojo mientras graba, y las tomas empiezan plegadas.
- Al abrir Dictifex desde el menú Inicio ya no aparece una terminal detrás: el acceso directo usa `dictifexw.exe`. El comando `dictifex` sigue igual.

## 0.2.0

Luminifex puede pedirle a Dictifex que limpie la voz de sus tomas, y la interfaz usa Fexarium Kit, la misma de toda la familia.

- **Ajustes**, como los de Luminifex: tema (automático, oscuro o claro), idioma (automático, inglés o español) y abrir el registro. La ventana habla ahora también inglés, y en automático sigue a Windows. La consola sigue en español.
- **`process --json`**: responde una línea para otro programa, también cuando falla. Sin un silencio del que aprender el ruido, limpia lo demás y lo dice.
- **`process` no pisa nada**: si el archivo de salida ya existe, hace falta `--replace`, y la salida nunca puede ser la entrada.
- Una toma de una hora se limpia usando una cuarta parte menos de memoria.
- **Icono de Dictifex** en el programa, la barra de tareas y Alt+Tab.
- **Cabecera** con el logo de Dictifex. El proyecto y el formato van juntos a la derecha, y el botón de las tomas es solo un icono.
- El nombre va inclinado junto al logo, los botones de la ventana son iguales a los de Luminifex y los paneles del tema oscuro son un poco más oscuros.
- **Panel de tomas** con filas más bajas y la duración a la derecha.
- **Botones del pie, opciones, deslizador, medidor, lista de micrófonos y avisos** con el aspecto común. Los iconos quedan centrados en su sitio.
- En una ventana estrecha los botones del pie se quedan sin icono para que su nombre se lea entero.
- El programa pesa unos 100 KB menos.

## 0.1.0

La primera versión: grabar, limpiar y exportar la voz.

- **Grabar.** Elige el micrófono, mira el medidor de nivel y ajusta el volumen de entrada. Cada toma se guarda sola, sin compresión. Si el disco falla, la grabación se detiene, se guarda lo que había y la app lo dice. Si se va la luz, la toma se recupera al abrir.
- **Quitar ruido.** Suave, Medio o Fuerte, aprendido del primer silencio de la toma. La tarjeta dice cuánto más abajo queda el ruido que la voz.
- **Quitar eco.** Suave, Medio o Fuerte, para el eco de la sala que sigue a cada frase.
- **Carácter de voz.** Natural, Cálida o Radio.
- **Volumen.** Voz en off (−16 LUFS), Vídeo (−14 LUFS) o Emisión (−23 LUFS), sin pasar de −1 dB de pico. El resultado no depende de lo fuerte que se grabó.
- **Escuchar** la toma original o la limpia, al mismo volumen, sin cortes al cambiar.
- **Exportar** un WAV limpio donde quieras; el original nunca se modifica. Lo que borras va a una papelera.
- Una toma de diez minutos se limpia en menos de cinco segundos y se abre sin congelar la ventana.
- La ventana recuerda su tamaño, se desplaza cuando no cabe y se maneja entera con el teclado.
- Órdenes de consola: `devices`, `record`, `measure`, `process` y `status`.
