//! Piezas visuales compartidas: estados de carga/error/vacío y badges.

use dioxus::prelude::*;

pub fn cargando(texto: &str) -> Element {
    rsx! {
        div { class: "state-box", role: "status", aria_live: "polite",
            span { class: "spinner", aria_hidden: "true" }
            span { "{texto}" }
        }
    }
}

pub fn alerta_error(mensaje: &str) -> Element {
    rsx! {
        div { class: "alert error", role: "alert", "{mensaje}" }
    }
}

pub fn alerta_ok(mensaje: &str) -> Element {
    rsx! {
        div { class: "alert ok", role: "status", "{mensaje}" }
    }
}

pub fn alerta_info(mensaje: &str) -> Element {
    rsx! {
        div { class: "alert info", role: "status", "{mensaje}" }
    }
}

pub fn alerta_warn(mensaje: &str) -> Element {
    rsx! {
        div { class: "alert warn", role: "status", "{mensaje}" }
    }
}

pub fn vacio(titulo: &str, detalle: &str) -> Element {
    rsx! {
        div { class: "empty-state",
            span { class: "empty-mark", aria_hidden: "true", "∅" }
            div {
                strong { "{titulo}" }
                p { "{detalle}" }
            }
        }
    }
}

pub fn badge(etiqueta: &str, clase: &str) -> Element {
    rsx! {
        span { class: format!("badge {clase}"), "{etiqueta}" }
    }
}

pub fn insignia_estado(etiqueta: &str, estado: &str) -> Element {
    let clase = crate::api::clase_badge(estado);
    badge(etiqueta, clase)
}
