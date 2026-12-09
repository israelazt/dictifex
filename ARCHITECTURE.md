# Dictifex architecture

Created on 2026-12-05 with the Fexarium architecture (the one of Luminifex and Purifex): a pure, testable core, the system behind ports, a binary that only wires, and a compiler and guard tests that stop the rules from being broken.

## The crates

| Crate | Is | Holds | Cannot |
|---|---|---|---|
| `dictifex-domain` | The **what** | Data and pure rules, the texts, the reports (`to_text`, `to_json`), the **ports** (traits) and the log | Windows, disk, network, threads, clock |
| `dictifex-dsp` | The audio **processing** | Noise and echo removal, voice character, loudness and limiter: functions over samples | Windows, disk, threads, knowing `domain` or the app |
| `dictifex-ui` | The **view** | From the `Model` to a draw list and the places that can be clicked; keyboard and focus. Components, colours and typefaces are `fx-ui`'s (Fexarium Kit) | Windows, actually drawing, knowing the services |
| `dictifex-platform` | The **how** on Windows | Adapters that implement the ports. What decodes system bytes is portable code with tests. The window is painted by `fx-win` (Fexarium Kit) | Knowing the app |
| `dictifex-app` | The **when** | Services and commands (`Command`), against ports only; tested with fakes | Windows, the platform |
| `dictifex` (binaries) | The **composition root** | Creates the real adapters, hands them to `app`, prints or draws | Logic |

The package has two binaries: `dictifex` (console and window) and `dictifexw` (the window without a console, which the Start menu opens).

```
                    dictifex (binary)
         ┌─────────────┬──────────────┬──────────────┐
         v             v              v              │
   dictifex-app   dictifex-ui   dictifex-platform    │
     │      │          │              │              │
     │      └──────────┴──────┬───────┘              │
     v                        v                      │
  dictifex-dsp          dictifex-domain <────────────┘
  (rustfft, ebur128)

  Fexarium Kit (by git tag):  fx-ui <── dictifex-ui    fx-win <── dictifex-platform
```

Arrows only point down. `app`, `ui` and `platform` do not see each other. `dsp` does not know `domain`: it is functions over samples, and only `app` uses them.

## Rules

1. Whatever touches hardware, disk, network, clock or window goes behind a port in `domain`, named for what is needed (`Clock`), not for how it is done. The real adapter lives in `platform`.
2. Recipe for a new feature: rules in `domain` with tests → port → service in `app` with a fake → adapter in `platform` (measured on the real PC) → output or view → wiring in the binary.
3. Guards (`crates/dictifex-domain/tests/architecture.rs`): allowed dependencies per crate, no source over 400 lines (1000 in `tests.rs`), no `println!` except listed exceptions with their reason, and `unsafe` only in `platform`.
4. Errors: `Result<_, String>` through the ports; what the user must know goes to the command's output; the rest to `log_info!`/`log_warn!`/`log_error!`.
5. Portable: the `windows` crate only in `platform`; outside Windows the binary says it has no adapters yet.
6. Own colours and measures live only in `crates/dictifex-ui/src/tokens.rs`; `tokens_are_the_only_source` checks it with the kit's guard. Everything else comes from `fx_ui::tokens`.

## Where each thing goes

| I want to… | It goes in |
|---|---|
| A decision rule | `domain`, a pure function with tests |
| A type that crosses layers (report, event, port) | `domain` |
| Read the command line | `app::command` |
| Read a device, a file, the system | `platform`, behind a port |
| Coordinate several stateful things | a service in `app` |
| Create a real object and pass it to another | the binary |

## Status

- [x] Skeleton, guards, log, example port (`Clock`) and example command (`status`).
- [x] Version 0.1.0: record, edit (noise, echo, character, volume), export, own window with keyboard and focus, and console commands.
- [x] The interface uses Fexarium Kit: draw contract, tokens, fonts, painter and components.
- What each version brought: `CHANGELOG.md`.
