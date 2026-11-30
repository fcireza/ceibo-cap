# Desarrollo

## Estructura del repositorio

```
Source/macOS/         app de macOS (Swift: barra de menú, Ajustes, grabación) con su Package.swift,
                      Info.plist, Resources/, Sources/ceibo/ y Tests/ceiboTests/ (los tests necesitan Xcode completo)
Source/Desktop/       workspace de Rust: núcleo compartido y app de bandeja `ceibo-app` (Windows y Linux)
Extensions/GNOME/     extensión de GNOME Shell
brand/                logo y assets generados desde una sola geometría
docs/                 documentación (es y en), releases, plataformas y capturas
design/ceibo-cap/     diseño: Ajustes, menú, demos por sistema y el logo
Builds/               scripts: macos/ (compilar, instalar, dmg, firma), linux/, windows/, release/ (checksums, gate, appcast)
Builds/out/           resultados, ignorados por git: macos/ (CeiboCap.app, .dmg, .dSYM), dist/ (assets del release), gnome/ (zip de la extensión)
.github/workflows/    CI, release y escaneos
odd/tasks/            especificaciones y tareas del proyecto
```

Los resultados van a `Builds/out/` (ignorado por git): `Builds/out/macos/` tiene `CeiboCap.app`, el `.dmg` y el `.dSYM`; `Builds/out/dist/` tiene los assets del release (paquetes, `.dSYM.zip`); `Builds/out/gnome/` tiene el zip de la extensión.

## Contrato compartido

`Source/contract/ceibo-contract.json` guarda los valores que se repiten entre plataformas (presets, textos de ayuda, umbrales de avisos, valores por defecto de ajustes, apariencia). Los tests de Swift, los de Rust en `ceibo-core` y `logic.test.js` lo leen, así que cambiar un valor en un lado hace fallar a los otros. Ver `Source/contract/README.md`.

## Compilar y probar

```sh
swift build --package-path Source/macOS -c release   # app de macOS
swift test --package-path Source/macOS              # solo con Xcode completo (CI lo corre)
cd Source/Desktop && cargo fmt --all --check
cd Source/Desktop && cargo clippy --workspace --all-targets --locked -- -D warnings
cd Source/Desktop && cargo test --workspace --locked
node Source/Desktop/crates/ceibo-app/ui/logic.test.js     # lógica de la ventana de Ajustes
cd Extensions/GNOME && node --test lib.test.mjs  # funciones puras de la extensión
```

Las herramientas de línea de comandos de Xcode no traen el plugin de swift-testing: `swift test` solo corre con Xcode completo. En esta máquina de desarrollo los tests de Swift los ejecuta el CI.

## Integración continua

Corre en cada pull request y a mano (`workflow_dispatch`). Los chequeos:

| Chequeo | Qué hace |
| --- | --- |
| `macos` | Compila, corre `swift test`, arma `CeiboCap.app` y el `.dmg`. |
| `rust (ubuntu-latest)` y `rust (windows-2025)` | Formato, `clippy`, tests y empaquetado. |
| `gnome-extension` | Sintaxis, esquema, tests de las funciones puras y empaquetado. |
| `workflows-lint` | Audita los workflows con zizmor. |
| `secrets-scan` | Busca secretos en todo el historial con gitleaks. |

Las acciones están fijadas por SHA de commit, los permisos por defecto son de solo lectura y el workflow de release publica en cada merge a `main` (la versión sale de los Conventional Commits) y crea **borradores** en las corridas manuales y con tags.

## Lanzar una versión

Ver [Lanzar una versión](../RELEASING.md) (en inglés): cada merge a `main` con un commit `feat`, `fix`, `perf` o con cambio incompatible genera los paquetes, los `SHA256SUMS`, crea el tag de la versión y publica el release. Una corrida manual con una versión, o un tag `vX.Y.Z` empujado, crea un borrador para publicar a mano.

## Marca

El logo sale de una sola geometría. Para regenerar todos los archivos (hace falta Google Chrome):

```sh
python3 brand/gen_assets.py     # brand/svg y brand/png
./Builds/macos/make-icns.sh          # recursos de macOS
```

## Diseño

Las maquetas están en `design/ceibo-cap/` (Ajustes y menú de la barra) y las demos funcionales por sistema se generan con:

```sh
python3 design/ceibo-cap/gen_demos.py
```

`Source/macOS/.build/release/ceibo --snapshot <carpeta>` renderiza la vista real de Ajustes de macOS a PNG, sin abrir ventanas. Ver [design/ceibo-cap/README.md](../../design/ceibo-cap/README.md).

## Compilar Sparkle sin red

La app de macOS incluye Sparkle mediante SwiftPM. Con solo las Command Line Tools o sin red, SwiftPM no puede bajar el artefacto binario de Sparkle. Solo para esas compilaciones, bajá `Sparkle-for-Swift-Package-Manager.zip` de la [versión 2.10.1 de Sparkle](https://github.com/sparkle-project/Sparkle/releases/tag/2.10.1), extraelo y apuntá `CEIBO_SPARKLE_XCFRAMEWORK` al `Sparkle.xcframework` extraído antes de `swift build` / `Builds/macos/build.sh`. CI y las compilaciones normales la dejan sin definir y usan el paquete remoto.

## Convenciones

- Commits en inglés con **Conventional Commits** (`feat:`, `fix:`, `docs:`, `ci:`…), pequeños y con las pruebas y la documentación junto al cambio.
- Los cambios de riesgo (CI, entrega, firma, concurrencia) se revisan antes de integrar; la revisión se hace por tramos chicos.
- La rama principal es `main`; el trabajo va en ramas y se integra con un pull request.
- El texto que ve la persona usuaria está en español; el código, los commits y los documentos técnicos de entrega, en inglés.
