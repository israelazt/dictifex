# Arquitectura de Dictifex

Creada el 2026-12-05 con la arquitectura Fexarium (la de Luminifex/dockview y Purifex): núcleo puro y probable, el sistema detrás de puertos, el binario solo conecta, y el compilador y unas guardas impiden romper las reglas.

## Los crates

| Crate | Es | Contiene | No puede |
|---|---|---|---|
| `dictifex-domain` | El **qué** | Datos y reglas puras, los textos, los informes (`to_text`, `to_json`), los **puertos** (traits) y el log | Windows, disco, red, hilos, reloj |
| `dictifex-dsp` | El **procesado** de audio | Quitar ruido y eco, carácter de voz, sonoridad y limitador: funciones sobre muestras | Windows, disco, hilos, conocer `domain` o la app |
| `dictifex-ui` | La **vista** | Del `Model` a una lista de dibujo y a los sitios donde se puede pulsar; el teclado y el foco. Los componentes, los colores y las letras son de `fx-ui` (Fexarium Kit) | Windows, dibujar de verdad, conocer los servicios |
| `dictifex-platform` | El **cómo** en Windows | Adaptadores que implementan los puertos. Lo que decodifica bytes del sistema es código portable con tests. La ventana la pinta `fx-win` (Fexarium Kit) | Conocer la app |
| `dictifex-app` | El **cuándo** | Los servicios y las órdenes (`Command`), solo contra puertos; se prueban con dobles | Windows, la plataforma |
| `dictifex` (binario) | La **raíz de composición** | Crea los adaptadores reales, se los da a `app`, imprime o dibuja | Lógica |

```
                    dictifex (binario)
         ┌─────────────┬──────────────┬──────────────┐
         v             v              v              │
   dictifex-app   dictifex-ui   dictifex-platform    │
     │      │          │              │              │
     │      └──────────┴──────┬───────┘              │
     v                        v                      │
  dictifex-dsp          dictifex-domain <────────────┘
  (rustfft, ebur128)

  Fexarium Kit (por etiqueta git):  fx-ui <── dictifex-ui    fx-win <── dictifex-platform
```

Las flechas solo van hacia abajo. `app`, `ui` y `platform` no se ven entre sí. `dsp` no conoce `domain`: son funciones sobre muestras, y solo `app` las usa.

## Reglas

1. Lo que toca hardware, disco, red, reloj o ventana va detrás de un puerto de `domain`, con un nombre por lo que se necesita (`Clock`), no por cómo se hace. El adaptador real vive en `platform`.
2. Receta de una función nueva: reglas en `domain` con tests → puerto → servicio en `app` con un doble → adaptador en `platform` (medido en el PC real) → salida o vista → cableado en el binario.
3. Guardas (`crates/dictifex-domain/tests/architecture.rs`): dependencias permitidas por crate, ninguna fuente de más de 400 líneas (1000 en `tests.rs`), nada de `println!` salvo excepciones con su motivo, y `unsafe` solo en `platform`.
4. Errores: `Result<_, String>` a través de los puertos; lo que el usuario debe saber sale en la salida de la orden; lo demás, a `log_info!`/`log_warn!`/`log_error!`.
5. Portátil: el crate `windows` solo en `platform`; fuera de Windows el binario dice que aún no tiene adaptadores.
6. Los colores y las medidas propias van solo en `crates/dictifex-ui/src/tokens.rs`; lo comprueba `tokens_are_the_only_source` con la guarda del kit. Lo demás sale de `fx_ui::tokens`.

## Dónde va cada cosa

| Quiero… | Va en |
|---|---|
| Una regla de decisión | `domain`, función pura con tests |
| Un tipo que cruza capas (informe, evento, puerto) | `domain` |
| Leer la línea de órdenes | `app::command` |
| Leer un dispositivo, un archivo, el sistema | `platform`, tras un puerto |
| Coordinar varias cosas con estado | un servicio en `app` |
| Crear un objeto real y pasárselo a otro | el binario |

## Estado

- [x] Esqueleto, guardas, log, puerto de ejemplo (`Clock`) y orden de ejemplo (`status`).
- [x] Versión 0.1.0: grabar, editar (ruido, eco, carácter, volumen), exportar, ventana propia con teclado y foco, y órdenes de consola.
- [x] La interfaz usa Fexarium Kit 0.1.0: contrato de dibujo, tokens, fuentes, pintor y componentes (`docs/KIT_PLAN.md`; en la rama `fx-kit`).
- Para qué se hizo cada cosa: `CHANGELOG.md`. Las decisiones y su porqué: `docs/PLAN.md`.
