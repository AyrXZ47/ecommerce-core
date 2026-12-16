//! Publicaciones en redes sociales (solo lectura).

use dioxus::prelude::*;

use crate::api;
use crate::ui::{alerta_info, cargando, insignia_estado, vacio};
use crate::SessionCtx;

#[component]
pub fn SocialPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let mut recarga = use_signal(|| 0u32);

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_social_posts()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Comunicación" }
                    h1 { "Redes sociales" }
                    p { class: "lead", "Publicaciones generadas al compartir o publicar productos." }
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
            {alerta_info("Solo lectura. La configuración de Meta y webhooks se ajusta en Configuración; los tokens viven en el servidor.")}

            match datos() {
                None => rsx! { {cargando("Cargando publicaciones…")} },
                Some(Err(mensaje)) => rsx! {
                    div { class: "alert error alert-row", role: "alert",
                        div {
                            strong { "No se pudieron cargar las publicaciones" }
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
                    section { class: "panel list-panel", aria_label: "Publicaciones en redes sociales",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Últimas publicaciones" }
                                p { class: "panel-sub", "Mostrando {lista.items.len()} de {lista.total}" }
                            }
                        }
                        if lista.items.is_empty() {
                            {vacio("Sin publicaciones todavía", "Cuando compartas o publiques un producto se registrarán aquí los envíos a Facebook, Instagram y webhooks.")}
                        } else {
                            div { class: "table-wrap",
                                table { class: "table",
                                    thead {
                                        tr {
                                            th { "Fecha" }
                                            th { "Producto" }
                                            th { "Plataforma" }
                                            th { "Estado" }
                                            th { "Publicado" }
                                            th { "External ID" }
                                            th { "Error" }
                                        }
                                    }
                                    tbody {
                                        for post in lista.items.iter().cloned() {
                                            tr { key: "{post.id}",
                                                td { class: "muted nowrap small", "{api::fmt_fecha(&post.created_at)}" }
                                                td {
                                                    div { class: "cell-stack",
                                                        if let Some(nombre) = post.product_name.as_ref().filter(|n| !n.trim().is_empty()) {
                                                            strong { "{nombre}" }
                                                        } else {
                                                            span { class: "muted", "Producto no disponible" }
                                                        }
                                                        if let Some(product_id) = post.product_id.as_ref().filter(|p| !p.trim().is_empty()) {
                                                            code { class: "mono muted small", "{product_id}" }
                                                        }
                                                    }
                                                }
                                                td { class: "nowrap", "{api::etiqueta_plataforma(&post.platform)}" }
                                                td { class: "nowrap",
                                                    div { class: "cell-stack",
                                                        {insignia_estado(&api::etiqueta_generica(&post.status), &post.status)}
                                                        code { class: "mono muted small", "{post.status}" }
                                                    }
                                                }
                                                td { class: "muted nowrap small",
                                                    if let Some(publicado) = post.posted_at.as_deref().filter(|s| !s.trim().is_empty()) {
                                                        "{api::fmt_fecha(publicado)}"
                                                    } else {
                                                        "—"
                                                    }
                                                }
                                                td {
                                                    if let Some(externo) = post.external_id.as_ref().filter(|e| !e.trim().is_empty()) {
                                                        code { class: "mono small break", "{externo}" }
                                                    } else {
                                                        span { class: "muted", "—" }
                                                    }
                                                }
                                                td { class: "cell-desc",
                                                    if let Some(error) = post.error.as_ref().filter(|e| !e.trim().is_empty()) {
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
