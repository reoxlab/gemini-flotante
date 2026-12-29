# Gemini Flotante

Ventana flotante de Gemini para Linux (GNOME/Wayland), en Rust con GTK4 y
WebKitGTK. `Ctrl+Space` abre el chat, `Ctrl+Space` lo esconde, sin depender
de una pestaña del navegador.

## Qué hace

- **Chat API oficial**: habla con la API oficial de Gemini
  (`generativelanguage.googleapis.com`) con tu llave de Google AI Studio,
  guardada solo en tu máquina en `~/.config/gemini-flotante/config.json`
  (modo 600). Historial propio, persistente, selector de modelo dinámico desde models.list de tu llave.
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

Selector de modelo poblado dinámicamente con models.list de la llave guardada (Helium, Carbon, Neon, Hydrogen, Flash, Pro y demás modelos de chat que la llave vea; TTS/imagen/música excluidos) y nivel de razonamiento (bajo/medio/alto, vía thinkingBudget oficial). Un modelo listado puede dar 429 si su cuota es cero o está agotada: el estado lo dice en texto. Límite exacto: la API oficial no expone los chats de la cuenta AI Pro web; por eso conviven API oficial y pestaña «Mis chats web» con sesión persistente.

## Mejoras del consejo Claude web + AI Studio (2026-12-29)

- Esc en cascada: diálogo, búsqueda, generación en curso, panel de chats y al final cerrar.
- Caja Preguntar única, mismo ancho en Spotlight y chat expandido; Enter envía, Shift+Enter salto.
- Foco con anillo de 2px; chat seleccionado con barra lateral y semibold, nunca solo color.
- Lista «Chats locales» atenuada, 250px, plegable con Ctrl+B.
- Selector de modelo dinámico (models.list de tu llave) y razonamiento ▁ Bajo / ▁▃ Medio / ▁▃▆ Alto; Alt+M y Alt+R ciclan.
- Estados visibles en texto (generando, detenido, sin red, cuota agotada) conservando el borrador; botón Detener.
- Identidad por modo con icono+etiqueta: ⚡ API · Local y ◆ Web · AI Pro.
- Borde de ventana 1px con contraste y barra inferior de atajos de 28px.
- Ctrl+Shift+C copia la última respuesta (o su bloque de código) y cierra.
- El scroll no arrastra si subiste a leer; el borrador sobrevive cerrar y reabrir.

## AI Pro web vs API (llaves de Google)

Son dos cuotas distintas y no se heredan:

- **AI Pro web** cubre gemini.google.com y el playground de AI Studio con
  tu cuenta (pestaña «◆ Web · AI Pro»).
- **La API** (`generativelanguage.googleapis.com`) cobra a la cuota del
  proyecto de tu llave de AI Studio, no a tu AI Pro. La llave va en el
  header `x-goog-api-key`, nunca en la URL, y el selector se puebla con
  `models.list` de tu llave: ver un modelo listado no garantiza cuota.
- Modelos de pago en la API (p. ej. Carbon y Neon) sin billing en el
  proyecto dan **429 con límite 0**: esperar no sirve, hay que activar
  billing o usar Helium/Flash. La app los marca en texto en el selector
  («pago · sin cuota gratis»).
- **429 por minuto**: límite de ráfaga; la app reintenta con backoff corto
  (2 s y 4 s). **429 diario**: se reinicia a medianoche hora del Pacífico.
  **404**: modelo retirado o no habilitado para tu llave. **503**: modelo
  sobrecargado en Google, temporal.

## Solo modelos utilizables en el selector

`models.list` lista todo lo que la llave ve, incluidos modelos de pago sin
cuota (Carbon, Neon, Argon: 429 límite 0), Pro sin cuota gratis, retirados
y modelos que no son de chat. El selector cruza esa lista con los modelos
de chat verificados que la llave sí puede llamar (Helium, Hydrogen y la
familia Flash vigente) y muestra solo esos.
