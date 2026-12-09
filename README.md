# Dictifex

Graba tu voz, limpia el ruido y deja el volumen listo para publicar. Es una app de Windows para quien hace voz en off, podcasts o vídeos y no quiere aprender un editor de audio: grabas, eliges cuánto ruido quitar y a qué volumen la quieres, y exportas un WAV.

La interfaz está hecha con [Fexarium Kit](https://github.com/israelazt/fexarium-kit), la misma de toda la familia.

## Instalar

Con [Fexarium](https://github.com/israelazt/fexarium), el instalador de la familia:

```
fexarium install israelazt/dictifex
```

O a mano: baja el zip de la [última versión](https://github.com/israelazt/dictifex/releases/latest), descomprímelo donde quieras y abre `dictifexw.exe` (`dictifex.exe` es el de la consola). No hace falta instalar nada más. El `.sha256` que va junto al zip sirve para comprobar la descarga.

## Cómo se usa

La ventana tiene tres modos, **Grabar**, **Editar** y **Ajustes**, y a la derecha el panel de **Tomas** (se esconde con el botón «Tomas»).

**Grabar.** Elige el micrófono, mira el medidor mientras hablas (verde: bien; naranja: cerca del límite; rojo: demasiado fuerte) y ajusta el volumen de entrada con el deslizador. Pulsa **Grabar**. Cada grabación es una toma nueva que se guarda sola, en un WAV sin compresión.

**Editar.** Abre una toma del panel. Verás su onda y cuatro tarjetas; cada cambio se aplica al momento y se guarda con la toma:

- **Quitar ruido** (No, Suave, Medio, Fuerte). Aprende el ruido de fondo del primer silencio de la toma, así que deja un segundo sin hablar al empezar. La tarjeta dice cuánto bajó el ruido respecto a la voz.
- **Quitar eco** (No, Suave, Medio, Fuerte). Baja el eco de la sala que sigue a cada frase. Más fuerte puede sonar apagado.
- **Carácter de voz** (Natural, Cálida, Radio). Natural deja la voz como se grabó; Cálida añade graves y quita brillo; Radio la deja cercana y densa.
- **Volumen** (Voz en off −16 LUFS, Vídeo −14 LUFS, Emisión −23 LUFS). Deja la voz en ese nivel sin pasar de −1 dB de pico.

Con **Escuchar** (Original o Limpio) oyes la toma como se grabó o ya limpia, al mismo volumen para que la diferencia sea justa. **Exportar** guarda el WAV limpio donde elijas; el original nunca se modifica.

**Ajustes.** El tema (automático, oscuro o claro) y el idioma (automático, inglés o español); en automático siguen a Windows. Desde ahí también se abre el registro de la app.

### Atajos

| Tecla | Hace |
|---|---|
| `Espacio` | Escuchar o pausar (en Editar) |
| `Ctrl+R` | Grabar o detener (en Grabar) |
| `Ctrl+E` | Exportar (en Editar) |
| `F2` / `Supr` | Renombrar / borrar la toma abierta |
| `Tab`, `Mayús+Tab` | Pasar el foco al siguiente o al anterior control |
| `←` `→` | Cambiar de opción en un grupo; mover el deslizador (1 %, o 10 % con `Mayús`) |
| `Intro` / `Espacio` | Pulsar el control con el foco |
| `Esc` | Cerrar el selector o cancelar renombrar o borrar |

## Desde la consola

`dictifex` sin argumentos abre la ventana. Con argumentos hace lo que dice y sale:

```
dictifex devices
dictifex record prueba.wav --seconds 10 --mic "RØDE"
dictifex measure prueba.wav
dictifex process prueba.wav limpia.wav --noise medio --echo suave --voice calida --target voz
dictifex status --json
dictifex --version
```

- `devices` lista los micrófonos.
- `record` graba N segundos (10 por defecto) en un WAV; `--mic` elige el micrófono por parte de su nombre.
- `measure` dice la sonoridad, el pico verdadero y dónde está el primer silencio.
- `process` aplica la misma cadena que la ventana: `--noise` y `--echo` (no, suave, medio, fuerte), `--voice` (natural, calida, radio) y `--target` (voz, video, emision). No escribe sobre un archivo que ya existe sin `--replace`.
- `status` comprueba que la app funciona; `help` lista todo.

## Limpiar la voz de una toma de Luminifex

[Luminifex](https://github.com/israelazt/luminifex) graba cada toma del Creador en una carpeta, con el micrófono aparte en `audio-mic.wav`. Con su selector **Micrófono: Dictifex** lo hace solo. A mano, para una toma ya grabada:

```
dictifex process "C:\Videos\Luminifex\Toma 2026-12-08" --target video
```

Aparece `audio-mic-limpio.wav` junto al original, con el mismo número de muestras y sin desplazamiento. El original no se toca. Deja un segundo sin hablar al empezar para que aprenda el ruido de fondo.

Con `--json`, la respuesta es una línea que otro programa puede leer (el formato está en `crates/dictifex-app/tests/data/dictifex-process.json`). Si falla, la línea lleva `"error"` y el programa sale con código 1.

## Dónde guarda las cosas

Todo está en `%LOCALAPPDATA%\Fexarium\Dictifex\`:

- `Proyectos\Mis tomas\Tomas\` las tomas (WAV de 48 kHz, 24 bits, mono) y `proyecto.json` con sus nombres y elecciones.
- `Proyectos\Mis tomas\Papelera\` lo que borras: nada se elimina de verdad en la v1; para vaciarla, borra la carpeta.
- `settings.json` el micrófono, la carpeta de la última exportación, el panel y el tamaño de la ventana.
- `dictifex.log` y `dictifex.old.log` el registro del programa (se reinicia al llegar a 1 MB).

Si cierras la ventana mientras grabas, la toma se guarda; si se va la luz, se recupera al abrir. Si el disco falla grabando, la grabación se detiene, se guarda lo que había y la app lo dice.

## Privacidad

Las grabaciones se quedan en esa carpeta, **sin cifrar**, y **nada sale del equipo**: Dictifex no usa la red. El registro guarda avisos y errores del programa: nombres de archivos de tomas (`toma-0007.wav`), rutas de carpetas (que pueden llevar tu nombre de usuario de Windows), el identificador del micrófono y tiempos de dibujo. No guarda audio.

## Si el micrófono suena «tratado»

Dictifex pide a Windows el modo RAW, que evita la cancelación de ruido y el control automático de ganancia del sistema; el registro dice si el micrófono lo admitió (`RAW: true`). Si no lo admite, desactiva las mejoras a mano: **Configuración → Sistema → Sonido → tu micrófono → Mejoras de audio → Desactivado** (en Windows 10: Panel de control de sonido → Grabación → Propiedades → Mejoras).

## Compilar

```
cargo build --release
target\release\dictifex.exe help
```

Antes de cada commit: `powershell -File tools/check.ps1` (formato, clippy sin avisos y tests, guardas incluidas). `tools/ship.ps1 -Message "..."` hace el commit y el push solo si todo está en verde. Para contribuir, lee `CONTRIBUTING.md`. La arquitectura está en `ARCHITECTURE.md` y las licencias de terceros, en `THIRD_PARTY.md`.
