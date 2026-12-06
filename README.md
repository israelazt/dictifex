# Dictifex

Graba tu voz, limpia el ruido y deja el volumen listo para publicar

## Compilar y ejecutar

```
cargo build --release
target\release\dictifex.exe help
```

Antes de cada commit: `powershell -File tools/check.ps1` (formato, clippy sin avisos y tests, guardas incluidas). `tools/ship.ps1 -Message "..."` hace el commit y el push solo si todo está en verde. Para contribuir, lee `CONTRIBUTING.md`.

## Órdenes

| Orden | Hace |
|---|---|
| `dictifex status [--json]` | Ejemplo: dice que la app funciona y cuánto tardó |
| `dictifex --version` | Escribe la versión (`dictifex 0.0.1`) |
| `dictifex help` | La ayuda |

## Arquitectura

Ver `ARCHITECTURE.md`. El plan de trabajo está en `docs/PLAN.md`.
