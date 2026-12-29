//! Gemini Flotante: ventana flotante de Gemini para Linux.
//!
//! Combina ventana flotante con atajo global (Ctrl+Space vía atajo de GNOME
//! que invoca `--toggle`), chat por la API oficial de Gemini con historial
//! propio y pestaña web de gemini.google.com con sesión persistente para ver
//! los chats reales de la cuenta. La API oficial no expone los chats web;
//! por eso conviven ambos modos, sin protocolo inverso ni credenciales ajenas.

use gtk4::prelude::*;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use webkit6::prelude::*;

/// Bandera de cancelación: Detener/Esc la activa y la respuesta tardía se descarta.
static CANCELADO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ruta del socket Unix de control para el comando `--toggle`.
/// Devuelve la ruta dentro del directorio de runtime del usuario.
fn ruta_socket() -> PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(base).join("gemini-flotante.sock")
}

/// Ruta del archivo de configuración (llave API), modo 600 al guardarla.
fn ruta_config() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| {
        format!("{}/.config", std::env::var("HOME").unwrap_or_default())
    });
    PathBuf::from(base).join("gemini-flotante/config.json")
}

/// Lee la llave API guardada; devuelve cadena vacía si no existe todavía.
fn leer_llave() -> String {
    std::fs::read_to_string(ruta_config())
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["api_key"].as_str().map(String::from))
        .unwrap_or_default()
}

/// Guarda la llave API en el archivo de configuración con modo 600.
fn guardar_llave(llave: &str) {
    let ruta = ruta_config();
    if let Some(padre) = ruta.parent() {
        let _ = std::fs::create_dir_all(padre);
    }
    let contenido = serde_json::json!({ "api_key": llave }).to_string();
    if std::fs::write(&ruta, contenido).is_ok() {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600));
    }
}

/// Lista los modelos de chat que la llave puede ver (models.list oficial).
/// Parámetro: llave API. Devuelve JSON [{id, etiqueta}] ordenado con los
/// modelos fuertes primero; excluye TTS, imagen, música y agentes.
/// Agente HTTP con timeouts duros: ninguna llamada cuelga la app años.
/// Parámetro: segundos de timeout total de lectura. Devuelve el agente.
fn agente(segundos: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(segundos))
        .timeout_write(std::time::Duration::from_secs(10))
        .build()
}

fn listar_modelos(llave: &str) -> serde_json::Value {
    let url = "https://generativelanguage.googleapis.com/v1beta/models?pageSize=200";
    let Ok(resp) = agente(15).get(url).set("x-goog-api-key", llave).call() else {
        return serde_json::json!([]);
    };
    let Ok(v) = resp.into_json::<serde_json::Value>() else {
        return serde_json::json!([]);
    };
    let excluir = ["tts", "image", "nano-banana", "lyria", "transcribe",
        "robotics", "computer-use", "deep-research", "antigravity"];
    let mut modelos: Vec<(i32, String, String)> = Vec::new();
    for m in v["models"].as_array().cloned().unwrap_or_default() {
        let id = m["name"].as_str().unwrap_or("").trim_start_matches("models/").to_string();
        let metodos = m["supportedGenerationMethods"].as_array().cloned().unwrap_or_default();
        if !metodos.iter().any(|x| x.as_str() == Some("generateContent")) { continue; }
        if excluir.iter().any(|e| id.contains(e)) { continue; }
        if !(id.starts_with("gemini-") || id.starts_with("gemma-")) { continue; }
        let prioridad = if id.contains("helium") { 0 }
            else if id.contains("carbon") { 1 }
            else if id.contains("neon") { 2 }
            else if id.contains("hydrogen") { 3 }
            else if id.contains("flash") && !id.contains("lite") { 4 }
            else if id.contains("pro") { 5 }
            else { 6 };
        let nombre = m["displayName"].as_str().unwrap_or(&id).to_string();
        // Marcado en texto (nunca solo color): Carbon/Neon son de pago en la
        // API y sin billing en el proyecto dan 429 con limite 0; Pro tiene
        // cuota gratuita muy limitada. El resto no se marca sin evidencia.
        let nota = if id.contains("carbon") || id.contains("neon") {
            "pago · sin cuota gratis"
        } else if id.contains("pro") {
            "cuota gratis limitada"
        } else { "" };
        let etiqueta = if nota.is_empty() { nombre } else { format!("{nombre} — {nota}") };
        modelos.push((prioridad, id, etiqueta));
    }
    modelos.sort();
    serde_json::Value::Array(modelos.into_iter()
        .map(|(_, id, etiqueta)| serde_json::json!({"id": id, "etiqueta": etiqueta}))
        .collect())
}

/// Clasifica un error HTTP de la API en estado y mensaje exacto en español.
/// Parámetros: código HTTP, modelo y detalle crudo de Google (sin la llave).
/// Devuelve (mensaje para la persona, estado interno para la UI/fallback).
fn clasificar_error(codigo: u16, modelo: &str, detalle: &str) -> (String, &'static str) {
    let d = detalle.to_lowercase();
    if codigo == 429 {
        // limit: 0 = modelo de pago sin billing en el proyecto: esperar no sirve.
        if d.contains("limit: 0") || d.contains("quota_limit_value\": 0")
            || d.contains("quota_limit_value: 0") {
            return (format!("429 sin cuota: {modelo} es de pago en la API y tu proyecto no tiene billing (límite 0). Tu AI Pro web no cubre la API. Elige Helium/Flash o activa billing en AI Studio."), "cuota_pago");
        }
        if d.contains("perday") || d.contains("per day") || d.contains("daily") {
            return (format!("429 cuota diaria agotada de {modelo} en tu proyecto API. Se reinicia a medianoche hora del Pacífico; mientras, usa otro modelo."), "cuota_dia");
        }
        return (format!("429 límite por minuto de {modelo}: demasiadas peticiones seguidas. Reintenté con espera corta; si sigue, espera un minuto o cambia de modelo."), "cuota_minuto");
    }
    if codigo == 404 {
        return (format!("404: el modelo {modelo} no está disponible para tu llave (retirado o no habilitado). Elige otro del selector, que se puebla con models.list de tu llave."), "no_encontrado");
    }
    if codigo == 503 {
        return (format!("503: {modelo} está sobrecargado en Google ahora mismo. Es temporal: reintenta en un momento o cambia de modelo."), "no_disponible");
    }
    (format!("Error HTTP {codigo} de la API oficial con {modelo}: {}", &detalle[..detalle.len().min(300)]), "error")
}

/// Llama a la API oficial de Gemini (generateContent) con historial propio.
/// Parámetros: llave API, modelo, historial JSON y nivel de razonamiento.
/// Devuelve el texto de respuesta o mensaje exacto, con su estado.
/// Backoff corto (2 s y 4 s) SOLO ante 429 por minuto; cuota de pago o
/// diaria no se reintenta, porque esperar segundos no la arregla.
fn llamar_gemini(llave: &str, modelo: &str, historial: &serde_json::Value, razonamiento: &str) -> (String, &'static str) {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{modelo}:generateContent"
    );
    let presupuesto = match razonamiento { "bajo" => 1024, "alto" => 24576, _ => 8192 };
    let cuerpo = serde_json::json!({ "contents": historial,
        "generationConfig": { "thinkingConfig": { "thinkingBudget": presupuesto } } });
    let mut intento = 0u32;
    loop {
        intento += 1;
        let resultado = agente(60).post(&url)
            .set("x-goog-api-key", llave)
            .send_json(cuerpo.clone());
        match resultado {
            Ok(resp) => return match resp.into_json::<serde_json::Value>() {
                Ok(v) => (v["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()
                    .unwrap_or("(respuesta vacía)")
                    .to_string(), "ok"),
                Err(e) => (format!("Error leyendo respuesta: {e}"), "error"),
            },
            Err(ureq::Error::Status(codigo, resp)) => {
                let detalle = resp.into_string().unwrap_or_default();
                let (mensaje, estado) = clasificar_error(codigo, modelo, &detalle);
                if estado == "cuota_minuto" && intento < 3
                    && !CANCELADO.load(std::sync::atomic::Ordering::SeqCst) {
                    let espera = if intento == 1 { 2 } else { 4 };
                    eprintln!("gemini-flotante: 429/minuto en {modelo}, backoff {espera} s (intento {intento})");
                    std::thread::sleep(std::time::Duration::from_secs(espera));
                    continue;
                }
                return (mensaje, estado);
            }
            Err(e) => return (format!("Error de red: {e}"), "sin_red"),
        }
    }
}

/// Llama con fallback: si el modelo elegido da timeout, 429 o 503, reintenta
/// con Helium (probado 200) y luego Flash, con razonamiento bajo para salir rápido.
/// Parámetros: llave, modelo elegido, historial y razonamiento.
/// Devuelve (texto, estado, modelo que respondió o último intentado).
fn llamar_con_fallback(llave: &str, modelo: &str, historial: &serde_json::Value, razonamiento: &str) -> (String, &'static str, String) {
    let (texto, estado) = llamar_gemini(llave, modelo, historial, razonamiento);
    if estado == "ok" { return (texto, estado, modelo.to_string()); }
    for respaldo in ["gemini-helium", "gemini-3.8-flash"] {
        if respaldo == modelo { continue; }
        eprintln!("gemini-flotante: {modelo} estado={estado}, fallback a {respaldo}");
        let (t2, e2) = llamar_gemini(llave, respaldo, historial, "bajo");
        if e2 == "ok" {
            return (format!("{t2}

[Respondió {respaldo}: {modelo} no respondió ({estado}).]"), "ok", respaldo.to_string());
        }
    }
    (texto, estado, modelo.to_string())
}

/// Envía «toggle» a la instancia viva por el socket; true si había instancia.
fn enviar_toggle() -> bool {
    match UnixStream::connect(ruta_socket()) {
        Ok(mut s) => s.write_all(b"toggle").is_ok(),
        Err(_) => false,
    }
}

/// Construye la ventana principal con las pestañas API y Web.
/// Parámetro: aplicación GTK. Devuelve la ventana ya presentada.
fn construir_ventana(app: &gtk4::Application) -> gtk4::ApplicationWindow {
    let ventana = gtk4::ApplicationWindow::builder()
        .application(app)
        .title("Gemini Flotante")
        .default_width(1020)
        .default_height(660)
        .decorated(false)
        .resizable(true)
        .build();

    // Sesión web persistente: cookies e historial viven en el perfil local.
    let datos = glib::user_data_dir().join("gemini-flotante");
    let _ = std::fs::create_dir_all(&datos);
    let sesion = webkit6::NetworkSession::new(
        Some(datos.join("datos").to_str().unwrap()),
        Some(datos.join("cache").to_str().unwrap()),
    );

    // Pestaña API: interfaz local embebida con puente a Rust.
    let gestor = webkit6::UserContentManager::new();
    let vista_api = webkit6::WebView::builder()
        .network_session(&sesion)
        .user_content_manager(&gestor)
        .build();
    // Base https local: un esquema about: propio hace que WebKitGTK muestre
    // «The URL can not be shown» en blanco; https da origen para localStorage.
    vista_api.load_html(UI_HTML, Some("https://localhost/gemini-flotante"));
    vista_api.connect_load_changed(|vista, evento| {
        if evento == webkit6::LoadEvent::Finished {
            eprintln!("gemini-flotante: UI cargada uri={:?} titulo={:?}", vista.uri(), vista.title());
        }
    });
    vista_api.connect_load_failed(|_, _, uri, error| {
        eprintln!("gemini-flotante: fallo de carga uri={uri} error={error}");
        false
    });

    let pila = gtk4::Stack::new();
    let pila_debil = pila.downgrade();
    // Puente JS -> Rust: mensajes JSON {tipo: "chat"|"llave"|"esconder"|"web", ...}.
    let vista_debil = vista_api.downgrade();
    gestor.connect_script_message_received(Some("puente"), move |_, mensaje| {
        let texto = mensaje.to_string();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&texto) else {
            return;
        };
        match v["tipo"].as_str() {
            Some("esconder") => { enviar_toggle(); }
            Some("web") => { if let Some(pila) = pila_debil.upgrade() { pila.set_visible_child_name("web"); } }
            Some("detener") => CANCELADO.store(true, std::sync::atomic::Ordering::SeqCst),
            Some("copiar") => {
                // Copia al portapapeles del sistema (Ctrl+Shift+C en la UI).
                if let Some(pantalla) = gtk4::gdk::Display::default() {
                    pantalla.clipboard().set_text(v["texto"].as_str().unwrap_or(""));
                }
            }
            Some("llave") | Some("pedir_modelos") => {
                if v["tipo"].as_str() == Some("llave") {
                    guardar_llave(v["valor"].as_str().unwrap_or(""));
                }
                // En hilo aparte: listar modelos nunca congela la ventana.
                let vista_debil3 = vista_debil.clone();
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                std::thread::spawn(move || {
                    let js = format!("window.__modelos({})", listar_modelos(&leer_llave()));
                    let _ = tx.send(js);
                });
                glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                    match rx.try_recv() {
                        Ok(js) => {
                            if let Some(vista) = vista_debil3.upgrade() {
                                vista.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
                            }
                            glib::ControlFlow::Break
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                        Err(_) => glib::ControlFlow::Break,
                    }
                });
            }
            Some("pedir_llave") => {
                if let Some(vista) = vista_debil.upgrade() {
                    let js = format!(
                        "window.__llaveGuardada({})",
                        serde_json::json!(!leer_llave().is_empty())
                    );
                    vista.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
                }
            }
            Some("chat") => {
                let llave = leer_llave();
                let modelo = v["modelo"].as_str().unwrap_or("gemini-3.8-flash").to_string();
                let historial = v["historial"].clone();
                let razonamiento = v["razonamiento"].as_str().unwrap_or("medio").to_string();
                CANCELADO.store(false, std::sync::atomic::Ordering::SeqCst);
                let (tx, rx) = std::sync::mpsc::channel::<(String, &'static str, String)>();
                std::thread::spawn(move || {
                    let respuesta = if llave.is_empty() {
                        ("Falta tu llave API de Google AI Studio: pégala en Ajustes.".into(), "sin_llave", modelo.clone())
                    } else {
                        llamar_con_fallback(&llave, &modelo, &historial, &razonamiento)
                    };
                    // Si el usuario detuvo, la respuesta tardía se descarta.
                    if !CANCELADO.load(std::sync::atomic::Ordering::SeqCst) {
                        let _ = tx.send(respuesta);
                    }
                });
                let vista_debil2 = vista_debil.clone();
                let inicio = std::time::Instant::now();
                let mut ultimo_segundo = 0u64;
                glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
                    // Progreso visible: segundos esperando y timeout anunciado.
                    let seg = inicio.elapsed().as_secs();
                    if seg != ultimo_segundo {
                        ultimo_segundo = seg;
                        if let Some(vista) = vista_debil2.upgrade() {
                            let js = format!("window.__progreso && window.__progreso({seg})");
                            vista.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
                        }
                    }
                    match rx.try_recv() {
                        Ok((respuesta, estado, _modelo)) => {
                            if let Some(vista) = vista_debil2.upgrade() {
                                let js = format!(
                                    "window.__respuesta({}, {})",
                                    serde_json::json!(respuesta),
                                    serde_json::json!(estado)
                                );
                                vista.evaluate_javascript(
                                    &js, None, None, None::<&gio::Cancellable>, |_| {},
                                );
                            }
                            glib::ControlFlow::Break
                        }
                        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                        Err(_) => glib::ControlFlow::Break,
                    }
                });
            }
            _ => {}
        }
    });
    gestor.register_script_message_handler("puente", None);

    // Pestaña Web: chats reales de la cuenta en gemini.google.com.
    let vista_web = webkit6::WebView::builder().network_session(&sesion).build();
    vista_web.load_uri("https://gemini.google.com/app");

    pila.add_titled(&vista_api, Some("api"), "Chat API oficial");
    pila.add_titled(&vista_web, Some("web"), "Mis chats web");
    pila.set_vexpand(true);
    // Barra de identidad: icono+etiqueta según modo, API·Local o Web·AI Pro.
    let identidad = gtk4::Label::new(Some("⚡ API · Local — historial en esta máquina"));
    identidad.set_xalign(0.0);
    let barra_id = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    barra_id.set_margin_start(12);
    barra_id.set_margin_top(4);
    barra_id.set_margin_bottom(4);
    barra_id.append(&identidad);
    let identidad_debil = identidad.downgrade();
    pila.connect_visible_child_notify(move |p| {
        if let Some(etiqueta) = identidad_debil.upgrade() {
            etiqueta.set_text(if p.visible_child_name().as_deref() == Some("web") {
                "◆ Web · AI Pro — chats de tu cuenta (Esc vuelve)"
            } else {
                "⚡ API · Local — historial en esta máquina"
            });
        }
    });
    let caja = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    caja.append(&barra_id);
    caja.append(&pila);
    ventana.set_child(Some(&caja));
    // Borde de ventana 1px con contraste sobre cualquier fondo.
    let css = gtk4::CssProvider::new();
    css.load_from_data("window { border: 1px solid alpha(@theme_fg_color, 0.55); }");
    if let Some(pantalla) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &pantalla, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    // Esc esconde desde cualquier pestaña; Ctrl+B vuelve al panel Spotlight.
    let teclas = gtk4::EventControllerKey::new();
    let ventana_debil = ventana.downgrade();
    let pila_debil2 = pila.downgrade();
    teclas.connect_key_pressed(move |_, tecla, _, estado| {
        if tecla == gtk4::gdk::Key::Escape {
            if let Some(p) = pila_debil2.upgrade() {
                if p.visible_child_name().as_deref() == Some("web") {
                    p.set_visible_child_name("api");
                    return glib::Propagation::Stop;
                }
            }
            // En la pestaña API el Esc en cascada lo maneja la UI (JS).
            let _ = &ventana_debil;
            return glib::Propagation::Proceed;
        }
        let _ = estado;
        glib::Propagation::Proceed
    });
    ventana.add_controller(teclas);

    // Cerrar esconde, no mata: la instancia vive para el atajo global.
    ventana.connect_close_request(|v| {
        v.set_visible(false);
        glib::Propagation::Stop
    });
    ventana
}

/// Punto de entrada: `--toggle` alterna la instancia viva o la arranca.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--toggle") && enviar_toggle() {
        return;
    }

    let app = gtk4::Application::builder()
        .application_id("com.reoxlab.GeminiFlotante")
        .build();

    app.connect_activate(|app| {
        // Una sola ventana por proceso; reactivar solo la muestra.
        if let Some(v) = app.active_window() {
            v.present();
            return;
        }
        let ventana = construir_ventana(app);
        ventana.present();

        // Hilo del socket: cada «toggle» muestra u oculta la ventana.
        let ruta = ruta_socket();
        let _ = std::fs::remove_file(&ruta);
        if let Ok(escucha) = UnixListener::bind(&ruta) {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            std::thread::spawn(move || {
                for flujo in escucha.incoming() {
                    if let Ok(mut s) = flujo {
                        let mut buf = [0u8; 16];
                        let _ = s.read(&mut buf);
                        let _ = tx.send(());
                    }
                }
            });
            let ventana_debil = ventana.downgrade();
            glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
                while rx.try_recv().is_ok() {
                    if let Some(v) = ventana_debil.upgrade() {
                        if v.is_visible() {
                            v.set_visible(false);
                        } else {
                            v.present();
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    });

    // Sin argumentos GTK: --toggle ya se atendió arriba.
    app.run_with_args::<&str>(&[]);
}

/// Interfaz local del chat API: diseño propio, tema claro/oscuro del sistema.
const UI_HTML: &str = include_str!("ui.html");
