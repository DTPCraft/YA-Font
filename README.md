# YA! Font

Gestor de fuentes para macOS, Windows, Linux, Android e iPadOS: explora, previsualiza, imprime y
activa fuentes, con bibliotecas (`.yfl`), carpetas, listas inteligentes, Google Fonts y activación
automática para las apps de diseño (Affinity, Adobe, Apple, CorelDRAW, las apps ArtCraft,
YA! Design y muchas más). Escrito en Rust (eframe/egui).

## Instaladores

Hay **un instalador por sistema, universal**: lleva dentro YA! Font compilado para los dos
procesadores de ese sistema y, al instalarse, usa el del equipo. No hay que elegir versión.

| Sistema | Instalador | Lleva | Cómo elige |
| --- | --- | --- | --- |
| macOS 12 o posterior | `YA-Font-<versión>-<build>-macOS.dmg` | Apple Silicon e Intel en una sola app | macOS abre la mitad de su procesador |
| Windows 10 (22H2) y 11, 64 bits | `YA-Font-<versión>-<build>-Windows-Setup.exe` | x64 y ARM64 | el instalador mira el procesador e instala solo ese |
| Windows sin instalar | `YA-Font-<versión>-<build>-Windows-Portable.zip` | x64 y ARM64 | `YAFont.exe` en Intel y AMD, `YAFont-ARM64.exe` en ARM |
| Linux (Debian, Ubuntu y derivados) | `yafont_<versión>-<build>_all.deb` | amd64 y arm64 | al instalarse deja solo el del procesador del equipo |
| Android 12 o posterior | `YA-Font-<versión>-<build>-Android.apk` | ARM64 y x64 | Android instala la parte de su procesador |
| iPad y iPhone (iPadOS 15 o posterior) | `YA-Font-<versión>-<build>-iPadOS.ipa` | ARM64 | — |

### Versión y Build

La versión es la de `Cargo.toml` (1.0) y la Build la de `BUILD.txt`: la etapa (**A** Alfa, **B**
Beta, **R** candidata a lanzamiento, **F** versión final), el día en que se compiló (año, mes y día)
y, tras el guion, la compilación de ese día. «Versión 1.0 (Build A20261229-1)» es la 1.0 en Alfa,
la primera compilación del 29 de diciembre de 2026. YA! Font la muestra en «Acerca de» y con
`YAFont --version`; los instaladores la llevan en el nombre (`YA-Font-1.0-A20261229-1-macOS.dmg`) y
en sus datos. Como todas las compilaciones leen el mismo `BUILD.txt`, la de GitHub dice lo mismo
que la de este equipo. `packaging/next-build.sh` pasa a la siguiente Build (`packaging/next-build.sh
B` pasa además a Beta).

En este Mac, `packaging/macos/install-app.sh` pasa a la siguiente Build, compila YA! Font para su
procesador y la instala en Aplicaciones en lugar de la que haya (`--same` la instala sin cambiar
la Build).

GitHub los crea en cada envío y prueba cada uno instalándolo (ver
[SUBIR-A-GITHUB.md](SUBIR-A-GITHUB.md)). Las versiones etiquetadas `v…` quedan en **Releases** con
sus `SHA256SUMS.txt`.

### Crearlos en un ordenador

Con el código descargado, en la carpeta del proyecto (el resultado queda en `target/dist`):

| Sistema | Qué hace falta | Orden |
| --- | --- | --- |
| macOS | Rust y las herramientas de Xcode (`xcode-select --install`) | `packaging/macos/build-dmg.sh` |
| Windows | Rust, Visual Studio Build Tools con «Desarrollo para el escritorio con C++» y el componente «Herramientas de compilación de MSVC para ARM64», e Inno Setup 6.3 o posterior (el script lo instala si falta) | `powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1` |
| Linux | Rust, `sudo apt install build-essential pkg-config libgtk-3-dev libxdo-dev`, y Docker para la mitad del otro procesador (se compila en un contenedor de Ubuntu 22.04 con sus bibliotecas) | `packaging/linux/build-deb.sh` |
| Android | el SDK y el NDK de Android, Java 17 y `ANDROID_HOME` | `packaging/android/build-apk.sh` |
| iPad y iPhone | un Mac con Rust y Xcode | `packaging/ipados/build-ipa.sh` |

Cada script compila las dos versiones primero; con `--no-build` (`-NoBuild` en Windows) usa las ya
compiladas. En el Mac, `build-dmg.sh` e `install-app.sh` arman la app con
`packaging/macos/make-bundle.sh`. Para comprobar un instalador: `packaging/macos/check-dmg.sh`,
`sudo packaging/linux/check-deb.sh` o `packaging\windows\check-installer.ps1` (lo instala, mira que
el programa sea el del procesador del equipo, que arranque, y lo desinstala).

Windows: los dos programas llevan dentro el runtime de C de Microsoft (`.cargo/config.toml`), así
que arrancan en los PC sin el «Visual C++ Redistributable» (muchos ARM64, que si no dicen «no se
encontró VCRUNTIME140.dll»); el script y la prueba lo comprueban. Los scripts de Windows se guardan
con marca BOM para que Windows PowerShell lea bien los acentos.

### Al abrirlo por primera vez

Los instaladores aún no van firmados con un certificado de Apple o de Microsoft, así que el sistema
avisa una vez:

- **macOS:** arrastra YA! Font a Aplicaciones y ábrelo. Si macOS dice que no puede comprobar el
  desarrollador, abre **Ajustes del Sistema ▸ Privacidad y seguridad** y pulsa **Abrir igualmente**.
  Los permisos de Accesibilidad y Automatización que le des se conservan al instalar una versión
  nueva. Con un certificado «Developer ID Application» en el llavero,
  `APPLE_SIGNING_IDENTITY="Developer ID Application: …" packaging/macos/build-dmg.sh` lo firma con él.
- **Windows:** si aparece «Windows protegió su PC», pulsa **Más información ▸ Ejecutar de todas
  formas**. Se instala solo para ti (sin administrador) o, si lo eliges, para todos los usuarios;
  asocia las bibliotecas `.yfl` con su icono y se desinstala desde Configuración. En español y
  otros 6 idiomas.
- **Linux:** `sudo apt install ./yafont_<versión>_all.deb`. YA! Font aparece en el menú de
  aplicaciones y como la orden `yafont`, y las bibliotecas `.yfl` se ven como archivos de YA! Font
  (con su icono, en todos los tamaños) que se abren con él. Necesita glibc 2.35 o posterior
  (Ubuntu 22.04, Debian 12 o más recientes).
- **Android:** el `.apk` va firmado con una clave de prueba salvo que el repositorio tenga la suya
  (ver SUBIR-A-GITHUB.md).
- **iPad y iPhone:** el `.ipa` se instala con AltStore, Sideloadly o TrollStore, o con Xcode o Apple
  Configurator y una cuenta de Apple.

Datos de YA! Font: macOS `~/Library/Application Support/YA! Font`, Windows `%APPDATA%\YA! Font`
(o `YAFontData` junto a la copia portátil), Linux `~/.local/share/YA! Font`, Android la carpeta
privada de la app.

## Bibliotecas (`.yfl`)

Una biblioteca de YA! Font es un solo archivo `.yfl` («YA! Font Library», en `~/YA! Font`) con sus
fuentes dentro, ordenadas por la primera letra de cada familia. macOS, Windows, Linux, iPadOS y
Android lo muestran como un archivo de YA! Font, con su icono, que se abre con doble clic; se
copia o se envía como cualquier archivo. YA! Font lee las fuentes directamente del archivo y, al
activar una, la escribe aparte mientras está activa. Las bibliotecas de antes (carpetas `.fcl`)
se convierten solas en `.yfl` al abrir YA! Font y la carpeta anterior queda en la Papelera.

## Ventana, menús y atajos

YA! Font tiene el aspecto de la familia YA! (YA! Design, YA! Box), al estilo de Pixelmator Pro y
de las apps de Apple: una barra superior fina (en la barra de título en macOS) con el botón de los
paneles, las tres vistas (Cuadrícula, Muestras, Lista) y la búsqueda, y tarjetas flotantes para la
barra lateral, las fuentes y los detalles. Todas las órdenes y opciones están en la barra de menús
(la del Mac arriba de la pantalla; en Windows y Linux, una barra dentro de la ventana): Archivo,
Edición, Visualización, Ir, Fuente, Herramientas, Ventana y Ayuda. **Ayuda ▸ Atajos de teclado**
las muestra todas con sus teclas; las principales:

| Orden | Mac | Windows y Linux |
| --- | --- | --- |
| Ajustes | ⌘, | Ctrl+, |
| Buscar fuentes | ⌘F | Ctrl+F |
| Cuadrícula, Muestras, Lista | ⌘1, ⌘2, ⌘3 | Ctrl+1, Ctrl+2, Ctrl+3 |
| Texto de muestra (Frase, Aa, ABC, abc, 123) | ⌥⌘1 … ⌥⌘5 | Ctrl+Alt+1 … Ctrl+Alt+5 |
| Tamaño más grande, más pequeño, predeterminado | ⌘=, ⌘−, ⌘0 | Ctrl+=, Ctrl+-, Ctrl+0 |
| Barra lateral, Panel de detalles, los dos | ⌃⌘S, ⌃⌘I, ⇧⇥ | Ctrl+S, Ctrl+I, Mayús+Tab |
| Activar, Desactivar, Activar temporalmente | ⌘E, ⇧⌘E, ⌥⌘E | Ctrl+E, Ctrl+Mayús+E, Ctrl+Alt+E |
| Añadir a favoritos | ⌘D | Ctrl+D |
| Usar la fuente en la app de diseño | ⌘↩ | Ctrl+Enter |
| Estilo anterior, siguiente | ←, → | ←, → |
| Imprimir | ⌘P | Ctrl+P |
| Pantalla completa | ⌃⌘F | F11 |

## Asistentes de IA

En **Ajustes ▸ Automatización ▸ Asistentes de IA**, «Permitir que los asistentes de IA usen
YA! Font» abre un servidor MCP local: solo responde en este ordenador y viene encendido. Con él,
Claude, Cursor y otros asistentes pueden buscar tus fuentes, leer su
información, activarlas y desactivarlas, marcarlas como favoritas, proponer alternativas, buscar y
añadir familias de Google Fonts y usar una fuente en el texto seleccionado de tu app de diseño.

- **Claude Desktop:** pulsa «Copiar configuración para Claude Desktop» y pégala en su archivo de
  configuración (en Claude Desktop: Ajustes ▸ Desarrollador ▸ Editar configuración; si ya tiene otros
  servidores, añade la entrada `yafont` dentro de `mcpServers`). Arranca `YAFont --mcp`, que
  habla con el YA! Font abierto.
- **Claude Code, Cursor y otros:** pulsa «Copiar dirección» y añádela como servidor MCP por HTTP, por
  ejemplo `claude mcp add --transport http yafont <dirección>`.

La dirección lleva una clave propia de tu usuario, y YA! Font no atiende peticiones de páginas web
ni de otros equipos. Nada de lo que hacen los asistentes borra fuentes: todo se puede deshacer.

## YA! Design

YA! Font pone la fuente (familia y estilo) en el texto elegido en YA! Design y le pega glifos en su
fuente: en macOS mediante Accesibilidad (el permiso de Accesibilidad para YA! Font) y en Linux con
X11 mediante `xdotool` (`sudo apt install xdotool`). En Wayland ningún programa puede escribir en
otro: allí YA! Font activa la fuente y YA! Design la muestra en su lista al momento. YA! Font también
la reconoce por su nombre anterior.

## Estructura

| Carpeta o archivo | Qué hay |
| --- | --- |
| `src` | el código de YA! Font (el mismo para todos los sistemas) |
| `assets/icons` | los iconos de la app y de las bibliotecas `.yfl`, claros y oscuros, en los tamaños de las vistas de archivos de cada sistema (dibujos en `source`; `cargo run -- --make-icons assets/icons` los vuelve a generar, `--make-android-icons android/res` los de Android; `YAFont.icon` es el icono por capas de macOS 26) y, en `ui`, los de la interfaz (los de línea de la barra superior son de Lucide, licencia ISC en `ui/LICENSE-lucide.txt`) |
| `packaging` | los instaladores de cada sistema y sus pruebas |
| `android`, `ipados` | los paquetes de Android e iPadOS (compilan `src` como app móvil) |
| `.github/workflows/build.yml` | la compilación automática en GitHub |
| `packaging/linux/Dockerfile` | el contenedor de Ubuntu 22.04 donde se compila Linux para el otro procesador |
