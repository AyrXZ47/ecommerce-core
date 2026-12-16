//! Configuración de la tienda: datos, envíos, redes, políticas y ajustes de
//! publicación automática (`GET/PUT /api/admin/settings`).

use dioxus::prelude::*;

use crate::api::{
    self, Policies, SettingsInput, ShippingMethod, SocialLinks, SocialSettings,
};
use crate::ui::{alerta_error, alerta_info, vacio};
use crate::{NavCtx, SessionCtx};

#[derive(Clone, Debug, PartialEq)]
struct ShippingRow {
    uid: usize,
    id: String,
    nombre: String,
    descripcion: String,
    precio: String,
    umbral: String,
    dias: String,
}

fn texto_opcional(valor: String) -> Option<String> {
    let limpio = valor.trim().to_string();
    if limpio.is_empty() {
        None
    } else {
        Some(limpio)
    }
}

#[component]
pub fn SettingsPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();

    let mut recarga = use_signal(|| 0u32);
    let mut cargando_datos = use_signal(|| true);
    let mut error_carga = use_signal(|| Option::<String>::None);

    let mut nombre = use_signal(String::new);
    let mut tagline = use_signal(String::new);
    let mut descripcion = use_signal(String::new);
    let mut logo_url = use_signal(String::new);
    let mut email = use_signal(String::new);
    let mut telefono = use_signal(String::new);
    let mut whatsapp = use_signal(String::new);
    let mut direccion = use_signal(String::new);
    let mut anuncio = use_signal(String::new);
    let mut tax_included = use_signal(|| false);
    let mut tax_rate = use_signal(String::new);
    let mut envios = use_signal(Vec::<ShippingRow>::new);

    let mut facebook = use_signal(String::new);
    let mut instagram = use_signal(String::new);
    let mut whatsapp_link = use_signal(String::new);
    let mut tiktok = use_signal(String::new);

    let mut politica_envios = use_signal(String::new);
    let mut politica_devoluciones = use_signal(String::new);
    let mut politica_privacidad = use_signal(String::new);
    let mut politica_terminos = use_signal(String::new);

    let mut facebook_page_id = use_signal(String::new);
    let mut instagram_business_id = use_signal(String::new);
    let mut webhook_url = use_signal(String::new);
    let mut auto_share = use_signal(|| false);

    let mut guardando = use_signal(|| false);
    let mut error_form = use_signal(|| Option::<String>::None);
    let mut mensaje_exito = use_signal(|| Option::<String>::None);

    use_effect(move || {
        let _ = recarga();
        let sesion = sesion;
        cargando_datos.set(true);
        error_carga.set(None);
        spawn(async move {
            match api::get_settings_admin().await {
                Ok(store) => {
                    nombre.set(store.name.clone());
                    tagline.set(store.tagline.clone());
                    descripcion.set(store.description.clone());
                    logo_url.set(store.logo_url.clone());
                    email.set(store.email.clone());
                    telefono.set(store.phone.clone());
                    whatsapp.set(store.whatsapp.clone());
                    direccion.set(store.address.clone());
                    anuncio.set(store.announcement.clone());
                    tax_included.set(store.tax_included);
                    tax_rate.set(format!("{}", store.tax_rate));
                    let filas: Vec<ShippingRow> = store
                        .shipping_methods
                        .iter()
                        .enumerate()
                        .map(|(indice, metodo)| ShippingRow {
                            uid: indice,
                            id: metodo.id.clone(),
                            nombre: metodo.name.clone(),
                            descripcion: metodo.description.clone(),
                            precio: api::cents_to_input(Some(metodo.price_cents)),
                            umbral: api::cents_to_input(metodo.free_threshold_cents),
                            dias: metodo.estimated_days.clone(),
                        })
                        .collect();
                    envios.set(filas);
                    facebook.set(store.social_links.facebook.clone().unwrap_or_default());
                    instagram.set(store.social_links.instagram.clone().unwrap_or_default());
                    whatsapp_link.set(store.social_links.whatsapp.clone().unwrap_or_default());
                    tiktok.set(store.social_links.tiktok.clone().unwrap_or_default());
                    politica_envios.set(store.policies.shipping.clone());
                    politica_devoluciones.set(store.policies.returns.clone());
                    politica_privacidad.set(store.policies.privacy.clone());
                    politica_terminos.set(store.policies.terms.clone());
                    facebook_page_id.set(
                        store
                            .social_settings
                            .facebook_page_id
                            .clone()
                            .unwrap_or_default(),
                    );
                    instagram_business_id.set(
                        store
                            .social_settings
                            .instagram_business_id
                            .clone()
                            .unwrap_or_default(),
                    );
                    webhook_url.set(
                        store
                            .social_settings
                            .webhook_url
                            .clone()
                            .unwrap_or_default(),
                    );
                    auto_share.set(store.social_settings.auto_share_on_publish);
                }
                Err(error) => {
                    let mensaje = sesion.manejar_error(&error);
                    error_carga.set(Some(mensaje));
                }
            }
            cargando_datos.set(false);
        });
    });

    let guardar = move |evento: FormEvent| {
        evento.prevent_default();
        if guardando() {
            return;
        }
        let nombre_val = nombre().trim().to_string();
        if nombre_val.is_empty() {
            error_form.set(Some("El nombre de la tienda es obligatorio.".to_string()));
            return;
        }
        let correo_val = email().trim().to_string();
        if !correo_val.is_empty() && !correo_val.contains('@') {
            error_form.set(Some("Revisa el correo de contacto de la tienda.".to_string()));
            return;
        }
        let tasa_txt = tax_rate().trim().replace(',', ".");
        let tasa_val = match tasa_txt.parse::<f64>() {
            Ok(valor) if valor.is_finite() && (0.0..=1.0).contains(&valor) => valor,
            _ => {
                error_form.set(Some(
                    "La tasa de IVA debe ser una fracción entre 0 y 1 (ej. 0.16).".to_string(),
                ));
                return;
            }
        };

        let mut metodos: Vec<ShippingMethod> = Vec::new();
        let mut ids_vistos: Vec<String> = Vec::new();
        for (indice, fila) in envios().into_iter().enumerate() {
            let id_metodo = fila.id.trim().to_string();
            if id_metodo.is_empty() {
                error_form.set(Some(format!(
                    "El método de envío {} necesita un identificador (ej. estandar).",
                    indice + 1
                )));
                return;
            }
            if ids_vistos.iter().any(|existente| existente == &id_metodo) {
                error_form.set(Some(format!(
                    "El identificador de envío «{id_metodo}» está repetido."
                )));
                return;
            }
            ids_vistos.push(id_metodo.clone());
            let nombre_metodo = fila.nombre.trim().to_string();
            if nombre_metodo.is_empty() {
                error_form.set(Some(format!(
                    "El método de envío «{id_metodo}» necesita un nombre."
                )));
                return;
            }
            let precio_cents = match api::parse_mxn_to_cents(&fila.precio) {
                Ok(valor) if valor >= 0 => valor,
                Ok(_) => {
                    error_form.set(Some(format!(
                        "El precio del envío «{nombre_metodo}» no puede ser negativo."
                    )));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(format!(
                        "Precio del envío «{nombre_metodo}»: {error}"
                    )));
                    return;
                }
            };
            let umbral_cents = if fila.umbral.trim().is_empty() {
                None
            } else {
                match api::parse_mxn_to_cents(&fila.umbral) {
                    Ok(valor) => Some(valor),
                    Err(error) => {
                        error_form.set(Some(format!(
                            "Umbral de envío gratis de «{nombre_metodo}»: {error}"
                        )));
                        return;
                    }
                }
            };
            metodos.push(ShippingMethod {
                id: id_metodo,
                name: nombre_metodo,
                description: fila.descripcion.trim().to_string(),
                price_cents: precio_cents,
                free_threshold_cents: umbral_cents,
                estimated_days: fila.dias.trim().to_string(),
            });
        }

        let webhook_val = texto_opcional(webhook_url());
        if let Some(url) = webhook_val.as_ref() {
            if !url.starts_with("http://") && !url.starts_with("https://") {
                error_form.set(Some(
                    "El webhook debe iniciar con http:// o https://.".to_string(),
                ));
                return;
            }
        }

        let input = SettingsInput {
            name: nombre_val,
            tagline: tagline().trim().to_string(),
            description: descripcion().trim().to_string(),
            logo_url: logo_url().trim().to_string(),
            email: correo_val,
            phone: telefono().trim().to_string(),
            whatsapp: whatsapp().trim().to_string(),
            address: direccion().trim().to_string(),
            announcement: anuncio().trim().to_string(),
            tax_included: tax_included(),
            tax_rate: tasa_val,
            shipping_methods: metodos,
            social_links: SocialLinks {
                facebook: texto_opcional(facebook()),
                instagram: texto_opcional(instagram()),
                whatsapp: texto_opcional(whatsapp_link()),
                tiktok: texto_opcional(tiktok()),
            },
            policies: Policies {
                shipping: politica_envios().trim().to_string(),
                returns: politica_devoluciones().trim().to_string(),
                privacy: politica_privacidad().trim().to_string(),
                terms: politica_terminos().trim().to_string(),
            },
            social_settings: SocialSettings {
                facebook_page_id: texto_opcional(facebook_page_id()),
                instagram_business_id: texto_opcional(instagram_business_id()),
                webhook_url: webhook_val,
                auto_share_on_publish: auto_share(),
            },
        };

        error_form.set(None);
        mensaje_exito.set(None);
        guardando.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        spawn(async move {
            match api::update_settings_admin(&input).await {
                Ok(store) => {
                    guardando.set(false);
                    sesion.actualizar_store(store);
                    mensaje_exito.set(Some("Configuración guardada correctamente.".to_string()));
                    navegacion.aviso("Configuración guardada.");
                }
                Err(error) => {
                    guardando.set(false);
                    let mensaje = sesion.manejar_error(&error);
                    error_form.set(Some(mensaje));
                }
            }
        });
    };

    let agregar_envio = move |_| {
        let mut lista = envios();
        let uid = lista.iter().map(|fila| fila.uid).max().unwrap_or(0) + 1;
        lista.push(ShippingRow {
            uid,
            id: String::new(),
            nombre: String::new(),
            descripcion: String::new(),
            precio: "0.00".to_string(),
            umbral: String::new(),
            dias: String::new(),
        });
        envios.set(lista);
    };

    let logo_actual = api::media_url(&logo_url());
    let tiene_logo = !logo_actual.trim().is_empty();

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Ajustes" }
                    h1 { "Configuración" }
                    p { class: "lead", "Datos de la tienda, métodos de envío, redes y políticas." }
                }
                div { class: "page-actions",
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| {
                            error_form.set(None);
                            mensaje_exito.set(None);
                            recarga.set(recarga() + 1);
                        },
                        "Descartar cambios"
                    }
                }
            }

            if cargando_datos() {
                {crate::ui::cargando("Cargando configuración…")}
            } else if let Some(mensaje) = error_carga() {
                div { class: "alert error alert-row", role: "alert",
                    div {
                        strong { "No se pudo cargar la configuración" }
                        p { "{mensaje}" }
                    }
                    button {
                        class: "btn btn-ghost btn-small",
                        r#type: "button",
                        onclick: move |_| recarga.set(recarga() + 1),
                        "Reintentar"
                    }
                }
            } else {
                if let Some(mensaje) = error_form() {
                    {alerta_error(&mensaje)}
                }
                if let Some(mensaje) = mensaje_exito() {
                    {crate::ui::alerta_ok(&mensaje)}
                }

                form { class: "stack-form settings-form", onsubmit: guardar,
                    section { class: "panel", aria_label: "Datos de la tienda",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Datos de la tienda" }
                                p { class: "panel-sub", "Identidad, contacto y fiscalidad que ve el cliente." }
                            }
                        }
                        div { class: "form-grid",
                            div { class: "field span-2",
                                label { r#for: "set-nombre", "Nombre de la tienda *" }
                                input {
                                    id: "set-nombre",
                                    class: "input",
                                    r#type: "text",
                                    required: true,
                                    value: "{nombre}",
                                    oninput: move |e| nombre.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-tagline", "Frase corta (tagline)" }
                                input {
                                    id: "set-tagline",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "Ej. Ropones de bautizo hechos a mano",
                                    value: "{tagline}",
                                    oninput: move |e| tagline.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-descripcion", "Descripción" }
                                textarea {
                                    id: "set-descripcion",
                                    class: "input",
                                    rows: "4",
                                    value: "{descripcion}",
                                    oninput: move |e| descripcion.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-logo", "Logo (URL o ruta)" }
                                div { class: "logo-field",
                                    input {
                                        id: "set-logo",
                                        class: "input",
                                        r#type: "text",
                                        placeholder: "/media/… o https://…",
                                        value: "{logo_url}",
                                        oninput: move |e| logo_url.set(e.value()),
                                    }
                                    if tiene_logo {
                                        div { class: "logo-preview",
                                            img { src: "{logo_actual}", alt: "Logo actual de la tienda" }
                                        }
                                    }
                                }
                                span { class: "field-hint", "Puedes pegar la ruta de una imagen subida en Productos o una URL externa." }
                            }
                            div { class: "field",
                                label { r#for: "set-email", "Correo de contacto" }
                                input {
                                    id: "set-email",
                                    class: "input",
                                    r#type: "email",
                                    autocomplete: "email",
                                    value: "{email}",
                                    oninput: move |e| email.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-telefono", "Teléfono" }
                                input {
                                    id: "set-telefono",
                                    class: "input",
                                    r#type: "tel",
                                    value: "{telefono}",
                                    oninput: move |e| telefono.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-whatsapp", "WhatsApp (número)" }
                                input {
                                    id: "set-whatsapp",
                                    class: "input",
                                    r#type: "tel",
                                    placeholder: "+521234567890",
                                    value: "{whatsapp}",
                                    oninput: move |e| whatsapp.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-direccion", "Dirección" }
                                input {
                                    id: "set-direccion",
                                    class: "input",
                                    r#type: "text",
                                    value: "{direccion}",
                                    oninput: move |e| direccion.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-anuncio", "Anuncio (barra superior)" }
                                input {
                                    id: "set-anuncio",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "Ej. Envío gratis a todo México desde $1,500",
                                    value: "{anuncio}",
                                    oninput: move |e| anuncio.set(e.value()),
                                }
                            }
                            label { class: "check-field",
                                input {
                                    r#type: "checkbox",
                                    checked: tax_included(),
                                    onchange: move |e| tax_included.set(e.checked()),
                                }
                                span {
                                    strong { "IVA incluido en precios" }
                                    span { class: "field-hint", " Si está desactivado, el IVA se suma en el checkout." }
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-tasa", "Tasa de IVA (fracción)" }
                                input {
                                    id: "set-tasa",
                                    class: "input",
                                    r#type: "text",
                                    inputmode: "decimal",
                                    placeholder: "0.16",
                                    value: "{tax_rate}",
                                    oninput: move |e| tax_rate.set(e.value()),
                                }
                                span { class: "field-hint", "Ej. 0.16 para 16%." }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Métodos de envío",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Métodos de envío" }
                                p { class: "panel-sub", "Precios en MXN; el umbral de envío gratis es opcional." }
                            }
                            button {
                                class: "btn btn-ghost btn-small",
                                r#type: "button",
                                onclick: agregar_envio,
                                "Agregar método"
                            }
                        }
                        if envios().is_empty() {
                            {vacio("Sin métodos de envío", "Agrega al menos uno para que los clientes puedan completar su compra.")}
                        } else {
                            div { class: "shipping-list",
                                for fila in envios() {
                                    ShippingRowEditor { key: "{fila.uid}", fila: fila, envios: envios }
                                }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Redes sociales",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Redes sociales" }
                                p { class: "panel-sub", "Enlaces públicos que se muestran en la tienda." }
                            }
                        }
                        div { class: "form-grid",
                            div { class: "field",
                                label { r#for: "set-facebook", "Facebook" }
                                input {
                                    id: "set-facebook",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "https://www.facebook.com/…",
                                    value: "{facebook}",
                                    oninput: move |e| facebook.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-instagram", "Instagram" }
                                input {
                                    id: "set-instagram",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "https://www.instagram.com/…",
                                    value: "{instagram}",
                                    oninput: move |e| instagram.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-wa-link", "Enlace de WhatsApp" }
                                input {
                                    id: "set-wa-link",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "https://wa.me/521234567890",
                                    value: "{whatsapp_link}",
                                    oninput: move |e| whatsapp_link.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-tiktok", "TikTok" }
                                input {
                                    id: "set-tiktok",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "https://www.tiktok.com/@…",
                                    value: "{tiktok}",
                                    oninput: move |e| tiktok.set(e.value()),
                                }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Políticas de la tienda",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Políticas" }
                                p { class: "panel-sub", "Textos legales y de operación que se muestran en la tienda." }
                            }
                        }
                        div { class: "form-grid",
                            div { class: "field span-2",
                                label { r#for: "set-pol-envios", "Política de envíos" }
                                textarea {
                                    id: "set-pol-envios",
                                    class: "input",
                                    rows: "4",
                                    value: "{politica_envios}",
                                    oninput: move |e| politica_envios.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-pol-devoluciones", "Política de devoluciones" }
                                textarea {
                                    id: "set-pol-devoluciones",
                                    class: "input",
                                    rows: "4",
                                    value: "{politica_devoluciones}",
                                    oninput: move |e| politica_devoluciones.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-pol-privacidad", "Aviso de privacidad" }
                                textarea {
                                    id: "set-pol-privacidad",
                                    class: "input",
                                    rows: "4",
                                    value: "{politica_privacidad}",
                                    oninput: move |e| politica_privacidad.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-pol-terminos", "Términos y condiciones" }
                                textarea {
                                    id: "set-pol-terminos",
                                    class: "input",
                                    rows: "4",
                                    value: "{politica_terminos}",
                                    oninput: move |e| politica_terminos.set(e.value()),
                                }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Publicación automática en redes",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Publicación automática" }
                                p { class: "panel-sub", "Conexión con Meta y webhooks al publicar productos." }
                            }
                        }
                        {alerta_info("Los tokens de Meta, Stripe y Resend se configuran en las variables de entorno del servidor; aquí solo se guardan los identificadores públicos.")}
                        div { class: "form-grid",
                            div { class: "field",
                                label { r#for: "set-fb-page", "Facebook Page ID" }
                                input {
                                    id: "set-fb-page",
                                    class: "input mono",
                                    r#type: "text",
                                    value: "{facebook_page_id}",
                                    oninput: move |e| facebook_page_id.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "set-ig-business", "Instagram Business ID" }
                                input {
                                    id: "set-ig-business",
                                    class: "input mono",
                                    r#type: "text",
                                    value: "{instagram_business_id}",
                                    oninput: move |e| instagram_business_id.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "set-webhook", "Webhook URL (Make / Zapier / n8n)" }
                                input {
                                    id: "set-webhook",
                                    class: "input",
                                    r#type: "url",
                                    inputmode: "url",
                                    placeholder: "https://…",
                                    value: "{webhook_url}",
                                    oninput: move |e| webhook_url.set(e.value()),
                                }
                            }
                            label { class: "check-field span-2",
                                input {
                                    r#type: "checkbox",
                                    checked: auto_share(),
                                    onchange: move |e| auto_share.set(e.checked()),
                                }
                                span {
                                    strong { "Compartir automáticamente al publicar" }
                                    span { class: "field-hint", " Al publicar un producto se disparan las redes configuradas." }
                                }
                            }
                        }
                    }

                    if let Some(mensaje) = error_form() {
                        {alerta_error(&mensaje)}
                    }
                    if let Some(mensaje) = mensaje_exito() {
                        {crate::ui::alerta_ok(&mensaje)}
                    }
                    div { class: "form-actions form-actions-sticky",
                        button {
                            class: "btn btn-ghost",
                            r#type: "button",
                            disabled: guardando(),
                            onclick: move |_| {
                                error_form.set(None);
                                mensaje_exito.set(None);
                                recarga.set(recarga() + 1);
                            },
                            "Descartar cambios"
                        }
                        button {
                            class: "btn btn-primary",
                            r#type: "submit",
                            disabled: guardando(),
                            if guardando() { "Guardando…" } else { "Guardar configuración" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ShippingRowEditor(fila: ShippingRow, mut envios: Signal<Vec<ShippingRow>>) -> Element {
    let uid = fila.uid;
    rsx! {
        div { class: "shipping-row",
            div { class: "field",
                label { r#for: format!("envio-id-{uid}"), "Identificador *" }
                input {
                    id: format!("envio-id-{uid}"),
                    class: "input mono",
                    r#type: "text",
                    placeholder: "estandar",
                    value: "{fila.id}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.id = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("envio-nombre-{uid}"), "Nombre *" }
                input {
                    id: format!("envio-nombre-{uid}"),
                    class: "input",
                    r#type: "text",
                    placeholder: "Envío estándar",
                    value: "{fila.nombre}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.nombre = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("envio-desc-{uid}"), "Descripción" }
                input {
                    id: format!("envio-desc-{uid}"),
                    class: "input",
                    r#type: "text",
                    placeholder: "Paquetería nacional",
                    value: "{fila.descripcion}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.descripcion = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("envio-precio-{uid}"), "Precio MXN *" }
                input {
                    id: format!("envio-precio-{uid}"),
                    class: "input",
                    r#type: "text",
                    inputmode: "decimal",
                    placeholder: "180.00",
                    value: "{fila.precio}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.precio = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("envio-umbral-{uid}"), "Envío gratis desde (MXN)" }
                input {
                    id: format!("envio-umbral-{uid}"),
                    class: "input",
                    r#type: "text",
                    inputmode: "decimal",
                    placeholder: "Sin umbral",
                    value: "{fila.umbral}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.umbral = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("envio-dias-{uid}"), "Días estimados" }
                input {
                    id: format!("envio-dias-{uid}"),
                    class: "input",
                    r#type: "text",
                    placeholder: "3 a 6 días hábiles",
                    value: "{fila.dias}",
                    oninput: move |e| {
                        let valor = e.value();
                        envios.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.dias = valor;
                            }
                        });
                    },
                }
            }
            button {
                class: "btn btn-danger-ghost btn-small shipping-remove",
                r#type: "button",
                aria_label: "Quitar método de envío",
                onclick: move |_| {
                    envios.with_mut(|lista| lista.retain(|registro| registro.uid != uid));
                },
                "Quitar"
            }
        }
    }
}
