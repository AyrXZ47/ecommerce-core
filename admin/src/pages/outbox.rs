//! Outbox de correos transaccionales (solo lectura).

use dioxus::prelude::*;

use crate::api;
use crate::ui::{alerta_info, cargando, insignia_estado, vacio};
use crate::SessionCtx;

#[component]
pub fn OutboxPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let mut recarga = use_signal(|| 0u32);

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_outbox()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Comunicación" }
                    h1 { "Correos" }
                    p { class: "lead", "Registro de los correos transaccionales de la tienda (outbox)." }
                }
                div { class: "page-actions",
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| recarga.set(recarga() + 1),
                        "Actualizar"
                    }
                }
            }
            {alerta_info("Solo lectura. El estado indica si el correo se envió, quedó pendiente u omitido (por ejemplo, sin API key de Resend).")}

            match datos() {
                None => rsx! { {cargando("Cargando correos…")} },

                Some(Err(mensaje)) => rsx! {
                    div { class: "alert error alert-row", role: "alert",
                        div {
                            strong { "No se pudo cargar el outbox" }
                            p { "{mensaje}" }
                        }
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| recarga.set(recarga() + 1),
                            "Reintentar"
                        }
                    }
                },
                Some(Ok(lista)) => rsx! {
                    section { class: "panel list-panel", aria_label: "Outbox de correos",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Últimos correos" }
                                p { class: "panel-sub", "Mostrando {lista.items.len()} de {lista.total}" }
                            }
                        }
                        if lista.items.is_empty() {
                            {vacio("Sin correos en el outbox", "Aquí aparecerán las confirmaciones de pedido, avisos de envío y demás correos.")}
                        } else {
                            div { class: "table-wrap",
                                table { class: "table",
                                    thead {
                                        tr {
                                            th { "Fecha" }
                                            th { "Tipo" }
                                            th { "Destinatario" }
                                            th { "Asunto" }
                                            th { "Estado" }
                                            th { "Proveedor" }
                                            th { "Enviado" }
                                            th { "Detalle" }
                                        }
                                    }
                                    tbody {
                                        for correo in lista.items.iter().cloned() {
                                            tr { key: "{correo.id}",
                                                td { class: "muted nowrap small", "{api::fmt_fecha(&correo.created_at)}" }
                                                td {
                                                    div { class: "cell-stack",
                                                        span { "{api::humanizar(&correo.kind)}" }
                                                        if let Some(order_id) = correo.order_id.as_ref().filter(|o| !o.trim().is_empty()) {
                                                            code { class: "mono muted small", "{order_id}" }
                                                        }
                                                    }
                                                }
                                                td { class: "mono small break", "{correo.to}" }
                                                td { "{correo.subject}" }
                                                td { class: "nowrap",
                                                    div { class: "cell-stack",
                                                        {insignia_estado(&api::etiqueta_generica(&correo.status), &correo.status)}
                                                        code { class: "mono muted small", "{correo.status}" }
                                                    }
                                                }
                                                td { class: "small",
                                                    if correo.provider.trim().is_empty() {
                                                        "—"
                                                    } else {
                                                        "{correo.provider}"
                                                    }
                                                }
                                                td { class: "muted nowrap small",
                                                    if let Some(enviado) = correo.sent_at.as_deref().filter(|s| !s.trim().is_empty()) {
                                                        "{api::fmt_fecha(enviado)}"
                                                    } else {
                                                        "—"
                                                    }
                                                }
                                                td { class: "cell-desc",
                                                    if let Some(error) = correo.error.as_ref().filter(|e| !e.trim().is_empty()) {
                                                        span { class: "inline-error", role: "note", "{error}" }
                                                    } else {
                                                        span { class: "muted", "—" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}
