# Calendario

Calendario de escritorio nativo en Rust, con un estilo parecido a Notion Calendar pero sin Electron
ni navegador embebido. Usa [egui](https://github.com/emilk/egui) con OpenGL (`glow`). El binario
pesa unos 8 MB y la app solo redibuja cuando hay interacción, así que en reposo casi no usa CPU.

## Funciones

- Vista **semana** y **día**, con rejilla horaria y línea de "ahora".
- **Crear** un evento arrastrando en un hueco (o doble clic, o con la tecla `N`).
- **Mover** un evento arrastrándolo, también a otro día. **Cambiar la duración** arrastrando su borde inferior.
- Los eventos que se solapan se colocan en columnas.
- Eventos de **todo el día**, en una franja arriba.
- Panel lateral con **mini-mes** (los puntos marcan los días con eventos) y lista de **próximos** eventos.
- Panel de edición: título, fecha, horas, color y notas.
- **Importar `.ics`** (por ejemplo, exportado desde Google Calendar). No duplica eventos si reimportas.
- Guardado automático en JSON local.

## Atajos

| Tecla | Acción |
|---|---|
| `T` | Ir a hoy |
| `←` `→` / `J` `K` | Semana o día anterior / siguiente |
| `D` / `W` | Vista día / semana |
| `N` / `C` | Nuevo evento |
| `Supr` / `Retroceso` | Borrar el evento seleccionado |
| `Esc` | Salir del campo de texto o deseleccionar |

## Compilar y ejecutar

Necesitas Rust (https://rustup.rs).

```bash
cargo run --release
```

El binario queda en `target/release/calendario` (`calendario.exe` en Windows). Puedes copiarlo a cualquier carpeta.

**Linux:** hacen falta las librerías de sistema habituales de X11/Wayland y OpenGL. En Debian/Ubuntu:

```bash
sudo apt install libxkbcommon-x11-0 libgl1 libwayland-client0
```

**macOS y Windows:** no hace falta instalar nada más.

## Importar desde Google Calendar

1. En Google Calendar, ve a Configuración → Importar y exportar → Exportar. Se descarga un `.zip` con archivos `.ics`.
2. Importa cada archivo:

```bash
./target/release/calendario --import ruta/al/calendario.ics
```

Las repeticiones (`RRULE`) todavía no se expanden: de un evento recurrente solo se importa la primera ocurrencia.

## Dónde se guardan los datos

En un único `events.json`:

- Linux: `~/.local/share/calendario/events.json`
- macOS: `~/Library/Application Support/calendario/events.json`
- Windows: `%APPDATA%\calendario\data\events.json`

Puedes usar otro archivo con la variable de entorno `CALENDARIO_DATA=/ruta/events.json`.

## Estructura del código

- `src/main.rs`: arranque y opción `--import`.
- `src/model.rs`: modelo `Event` y persistencia (`Store`).
- `src/ics.rs`: importador iCalendar.
- `src/app.rs`: toda la interfaz.

## Ideas para seguir

- Sincronización bidireccional con Google Calendar (API REST + OAuth) o CalDAV.
- Eventos recurrentes.
- Vista mes y búsqueda.
- Notificaciones antes de cada evento.
- Barras continuas para eventos de varios días.
