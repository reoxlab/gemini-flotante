# Gemini Flotante

Ventana flotante de Gemini para Linux (GNOME/Wayland), en Rust con GTK4 y
WebKitGTK. `Ctrl+Space` abre el chat, `Ctrl+Space` lo esconde, sin depender
de una pestaña del navegador.

## Qué hace

- **Chat API oficial**: habla con la API oficial de Gemini
  (`generativelanguage.googleapis.com`) con tu llave de Google AI Studio,
  guardada solo en tu máquina en `~/.config/gemini-flotante/config.json`
  (modo 600). Historial propio, persistente, selector Flash/Pro.
- **Mis chats web**: pestaña con `gemini.google.com` y sesión persistente
  propia, para ver y seguir los chats reales de tu cuenta (p. ej. AI Pro).

## Límite honesto del protocolo oficial

La API oficial de Google **no expone los chats web de gemini.google.com**:
son dos superficies distintas, con cuotas distintas (AI Pro cubre la web;
la API usa su propia cuota). Por eso la app combina ambos modos en una
ventana, sin protocolo inverso, sin credenciales ajenas y sin scraping.

## Instalar (Ubuntu/Debian)

```sh
sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev pkg-config build-essential
./instalar.sh
```

El instalador compila en release, deja el binario en `~/.local/bin`, crea el
lanzador y el autoinicio, y registra el atajo global `Ctrl+Space` en GNOME
apuntando a `gemini-flotante --toggle`. En Wayland no hay atajos globales
para aplicaciones: el atajo lo pone GNOME, que es la vía soportada. Si
`Ctrl+Space` choca con tu método de entrada (IBus), cambia el atajo en
Configuración → Teclado.

## Uso

1. Abre con `Ctrl+Space` o desde el lanzador.
2. En Ajustes pega tu llave API de Google AI Studio.
3. Pregunta en el chat API, o cambia a «Mis chats web» e inicia sesión con
   tu cuenta de Google una sola vez.

Licencia MIT. Proyecto de Reox Lab, sin afiliación con Google.


## Rediseño Spotlight (2026-12-29)

Ctrl+Space abre un panel tipo Spotlight de Mac, sin ventana completa: lista **Chats** a la izquierda, caja **Preguntar** protagonista al centro y respuesta que crece debajo. Al seleccionar un chat, el panel se expande con el chat completo y la caja Preguntar abajo. Esc esconde (en la pestaña web, Esc vuelve al panel), Ctrl+B muestra/oculta Chats, Ctrl+N nuevo, Ctrl+K busca.

Selectores de modelo (Flash/Pro oficiales de la API) y nivel de razonamiento (bajo/medio/alto, vía thinkingBudget oficial). Límite exacto: la API oficial no expone los modelos ni chats de la cuenta AI Pro web; por eso conviven API oficial y pestaña «Mis chats web» con sesión persistente.

## Mejoras del consejo Claude web + AI Studio (2026-12-29)

- Esc en cascada: diálogo, búsqueda, generación en curso, panel de chats y al final cerrar.
- Caja Preguntar única, mismo ancho en Spotlight y chat expandido; Enter envía, Shift+Enter salto.
- Foco con anillo de 2px; chat seleccionado con barra lateral y semibold, nunca solo color.
- Lista «Chats locales» atenuada, 250px, plegable con Ctrl+B.
- Selectores compactos con forma+texto: ⚡ Flash / ◆ Pro y razonamiento ▁ Bajo / ▁▃ Medio / ▁▃▆ Alto; Alt+M y Alt+R ciclan.
- Estados visibles en texto (generando, detenido, sin red, cuota agotada) conservando el borrador; botón Detener.
- Identidad por modo con icono+etiqueta: ⚡ API · Local y ◆ Web · AI Pro.
- Borde de ventana 1px con contraste y barra inferior de atajos de 28px.
- Ctrl+Shift+C copia la última respuesta (o su bloque de código) y cierra.
- El scroll no arrastra si subiste a leer; el borrador sobrevive cerrar y reabrir.
