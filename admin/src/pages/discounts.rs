//! Descuentos: CRUD de códigos porcentuales o de monto fijo.

use dioxus::prelude::*;

use crate::api::{self, Discount};
use crate::ui::{alerta_error, cargando, insignia_estado, vacio};
use crate::{NavCtx, SessionCtx};

#[derive(Clone, Copy)]
struct DiscountFormCtx {
    editando_id: Signal<Option<String>>,
    codigo: Signal<String>,
    tipo: Signal<String>,
    valor: Signal<String>,
    minimo: Signal<String>,
    activo: Signal<bool>,
    expira: Signal<String>,
    limite: Signal<String>,
    error_form: Signal<Option<String>>,
    recarga: Signal<u32>,
}

fn valor_descuento(d: &Discount) -> String {
    match d.kind.as_str() {
        "fixed" => api::fmt_mxn(d.value.round() as i64),
        _ => {
            if d.value.fract() == 0.0 {
                format!("{}%", d.value as i64)
            } else {
                format!("{}%", d.value)
            }
        }
    }
}

#[component]
pub fn DiscountsPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();

    let mut recarga = use_signal(|| 0u32);
    let mut editando_id = use_signal(|| Option::<String>::None);
    let mut codigo = use_signal(String::new);
    let mut tipo = use_signal(|| "percent".to_string());
    let mut valor = use_signal(String::new);
    let mut minimo = use_signal(String::new);
    let mut activo = use_signal(|| true);
    let mut expira = use_signal(String::new);
    let mut limite = use_signal(String::new);
    let mut error_form = use_signal(|| Option::<String>::None);
    let mut guardando = use_signal(|| false);

    use_context_provider(|| DiscountFormCtx {
        editando_id,
        codigo,
        tipo,
        valor,
        minimo,
        activo,
        expira,
        limite,
        error_form,
        recarga,
    });

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_discounts_admin()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    let mut limpiar_formulario = move || {
        editando_id.set(None);
        codigo.set(String::new());
        tipo.set("percent".to_string());
        valor.set(String::new());
        minimo.set(String::new());
        activo.set(true);
        expira.set(String::new());
        limite.set(String::new());
        error_form.set(None);
    };

    let guardar = move |evento: FormEvent| {
        evento.prevent_default();
        if guardando() {
            return;
        }
        let codigo_val = codigo().trim().to_uppercase();
        if codigo_val.is_empty() {
            error_form.set(Some("El código del descuento es obligatorio.".to_string()));
            return;
        }
        let tipo_val = tipo();
        let valor_num: i64 = match tipo_val.as_str() {
            "percent" => match api::parse_i64_campo(&valor(), "porcentaje") {
                Ok(n) if (1..=100).contains(&n) => n,
                Ok(_) => {
                    error_form.set(Some(
                        "El porcentaje debe ser un número entero entre 1 y 100.".to_string(),
                    ));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(error));
                    return;
                }
            },
            "fixed" => match api::parse_mxn_to_cents(&valor()) {
                Ok(cents) if cents > 0 => cents,
                Ok(_) => {
                    error_form.set(Some("El monto fijo debe ser mayor a 0.".to_string()));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(format!("Valor: {error}")));
                    return;
                }
            },
            _ => {
                error_form.set(Some("Elige un tipo de descuento válido.".to_string()));
                return;
            }
        };
        let minimo_val = if minimo().trim().is_empty() {
            None
        } else {
            match api::parse_mxn_to_cents(&minimo()) {
                Ok(cents) => Some(cents),
                Err(error) => {
                    error_form.set(Some(format!("Compra mínima: {error}")));
                    return;
                }
            }
        };
        let limite_val = if limite().trim().is_empty() {
            None
        } else {
            match api::parse_i64_campo(&limite(), "límite de usos") {
                Ok(n) if n >= 1 => Some(n),
                Ok(_) => {
                    error_form.set(Some(
                        "El límite de usos debe ser un entero mayor o igual a 1 (o déjalo vacío)."
                            .to_string(),
                    ));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(error));
                    return;
                }
            }
        };
        let expira_val = api::datetime_local_a_rfc(&expira());
        let body = serde_json::json!({
            "code": codigo_val,
            "kind": tipo_val,
            "value": valor_num,
            "min_subtotal_cents": minimo_val,
            "active": activo(),
            "expires_at": expira_val,
            "usage_limit": limite_val,
        });

        error_form.set(None);
        guardando.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        let id_actual = editando_id();
        let es_actualizacion = id_actual.is_some();
        spawn(async move {
            let resultado = match id_actual {
                Some(id) => api::update_discount(&id, body).await,
                None => api::create_discount(body).await,
            };
            match resultado {
                Ok(descuento) => {
                    guardando.set(false);
                    let mensaje = if es_actualizacion {
                        format!("Descuento actualizado: {}.", descuento.code)
                    } else {
                        format!("Descuento creado: {}.", descuento.code)
                    };
                    editando_id.set(None);
                    codigo.set(String::new());
                    tipo.set("percent".to_string());
                    valor.set(String::new());
                    minimo.set(String::new());
                    activo.set(true);
                    expira.set(String::new());
                    limite.set(String::new());
                    error_form.set(None);
                    recarga.set(recarga() + 1);
                    navegacion.aviso(mensaje);
                }
                Err(error) => {
                    guardando.set(false);
                    let mensaje = sesion.manejar_error(&error);
                    error_form.set(Some(mensaje));
                }
            }
        });
    };

    let editando = editando_id().is_some();
    let es_porcentaje = tipo() == "percent";

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Ventas" }
                    h1 { "Descuentos" }
                    p { class: "lead", "Crea códigos promocionales por porcentaje o monto fijo." }
                }
            }

            div { class: "two-col",
                section { class: "panel form-panel", aria_label: if editando { "Editar descuento" } else { "Nuevo descuento" },
                    div { class: "panel-head",
                        div {
                            h2 { class: "panel-title", if editando { "Editar descuento" } else { "Nuevo descuento" } }
                            p { class: "panel-sub", "El cliente lo captura al pagar en la tienda." }
                        }
                    }
                    if let Some(mensaje) = error_form() {
                        {alerta_error(&mensaje)}
                    }
                    form { class: "stack-form", onsubmit: guardar,
                        div { class: "field",
                            label { r#for: "desc-codigo", "Código *" }
                            input {
                                id: "desc-codigo",
                                class: "input mono",
                                r#type: "text",
                                placeholder: "BAUTIZO10",
                                required: true,
                                value: "{codigo}",
                                oninput: move |e| codigo.set(e.value().to_uppercase()),
                            }
                            span { class: "field-hint", "Se normaliza a mayúsculas y sin espacios al guardar." }
                        }
                        div { class: "form-grid form-grid-tight",
                            div { class: "field",
                                label { r#for: "desc-tipo", "Tipo *" }
                                select {
                                    id: "desc-tipo",
                                    class: "input",
                                    value: "{tipo}",
                                    onchange: move |e| tipo.set(e.value()),
                                    option { value: "percent", "Porcentaje (%)" }
                                    option { value: "fixed", "Monto fijo (MXN)" }
                                }
                            }
                            div { class: "field",
                                label { r#for: "desc-valor",
                                    if es_porcentaje { "Valor (%) *" } else { "Valor (MXN) *" }
                                }
                                input {
                                    id: "desc-valor",
                                    class: "input",
                                    r#type: "text",
                                    inputmode: if es_porcentaje { "numeric" } else { "decimal" },
                                    placeholder: if es_porcentaje { "10" } else { "100.00" },
                                    required: true,
                                    value: "{valor}",
                                    oninput: move |e| valor.set(e.value()),
                                }
                                span { class: "field-hint",
                                    if es_porcentaje {
                                        "Porcentaje entero del 1 al 100."
                                    } else {
                                        "Pesos con dos decimales; se guarda en centavos."
                                    }
                                }
                            }
                        }
                        div { class: "form-grid form-grid-tight",
                            div { class: "field",
                                label { r#for: "desc-minimo", "Compra mínima (MXN)" }
                                input {
                                    id: "desc-minimo",
                                    class: "input",
                                    r#type: "text",
                                    inputmode: "decimal",
                                    placeholder: "0.00",
                                    value: "{minimo}",
                                    oninput: move |e| minimo.set(e.value()),
                                }
                                span { class: "field-hint", "Opcional; vacío = sin mínimo." }
                            }
                            div { class: "field",
                                label { r#for: "desc-limite", "Límite de usos" }
                                input {
                                    id: "desc-limite",
                                    class: "input",
                                    r#type: "number",
                                    min: "1",
                                    step: "1",
                                    inputmode: "numeric",
                                    placeholder: "Sin límite",
                                    value: "{limite}",
                                    oninput: move |e| limite.set(e.value()),
                                }
                                span { class: "field-hint", "Opcional; vacío = ilimitado." }
                            }
                        }
                        div { class: "field",
                            label { r#for: "desc-expira", "Expira (UTC)" }
                            input {
                                id: "desc-expira",
                                class: "input",
                                r#type: "datetime-local",
                                value: "{expira}",
                                oninput: move |e| expira.set(e.value()),
                            }
                            span { class: "field-hint", "Opcional; vacío = no expira. Hora UTC." }
                        }
                        label { class: "check-field",
                            input {
                                r#type: "checkbox",
                                checked: activo(),
                                onchange: move |e| activo.set(e.checked()),
                            }
                            span {
                                strong { "Descuento activo" }
                                span { class: "field-hint", " Si lo desactivas, el código deja de aplicarse." }
                            }
                        }
                        div { class: "form-actions",
                            if editando {
                                button {
                                    class: "btn btn-ghost",
                                    r#type: "button",
                                    disabled: guardando(),
                                    onclick: move |_| limpiar_formulario(),
                                    "Cancelar"
                                }
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                disabled: guardando(),
                                if guardando() {
                                    "Guardando…"
                                } else if editando {
                                    "Guardar cambios"
                                } else {
                                    "Crear descuento"
                                }
                            }
                        }
                    }
                }

                section { class: "panel list-panel", aria_label: "Listado de descuentos",
                    div { class: "panel-head",
                        div {
                            h2 { class: "panel-title", "Códigos" }
                            p { class: "panel-sub", "Descuentos configurados en la tienda" }
                        }
                    }
                    match datos() {
                        None => rsx! { {cargando("Cargando descuentos…")} },
                        Some(Err(mensaje)) => rsx! {
                            div { class: "alert error alert-row", role: "alert",
                                div {
                                    strong { "No se pudieron cargar los descuentos" }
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
                            if lista.items.is_empty() {
                                {vacio("Aún no hay descuentos", "Crea un código promocional para tus clientes.")}
                            } else {
                                div { class: "table-wrap",
                                    table { class: "table",
                                        thead {
                                            tr {
                                                th { "Código" }
                                                th { "Valor" }
                                                th { class: "num", "Mínimo" }
                                                th { "Usos" }
                                                th { "Vigencia" }
                                                th { "Estado" }
                                                th { span { class: "sr-only", "Acciones" } }
                                            }
                                        }
                                        tbody {
                                            for descuento in lista.items.iter().cloned() {
                                                DiscountRow { key: "{descuento.id}", descuento: descuento }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DiscountRow(descuento: Discount) -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let mut form = use_context::<DiscountFormCtx>();
    let mut eliminando = use_signal(|| false);
    let mut error_borrar = use_signal(|| Option::<String>::None);

    let show_code = descuento.code.clone();
    let show_kind = api::etiqueta_descuento(&descuento.kind);
    let show_valor = valor_descuento(&descuento);
    let show_minimo = descuento
        .min_subtotal_cents
        .map(api::fmt_mxn)
        .unwrap_or_else(|| "—".to_string());
    let show_usos = match descuento.usage_limit {
        Some(limite) => format!("{} / {}", descuento.used_count, limite),
        None => format!("{} / ∞", descuento.used_count),
    };
    let show_vigencia = descuento
        .expires_at
        .as_deref()
        .map(api::fmt_fecha)
        .unwrap_or_else(|| "No expira".to_string());
    let show_activo = if descuento.active { "Activo" } else { "Inactivo" };
    let show_estado_clave = if descuento.active { "active" } else { "archived" };

    // Datos propios de la acción Editar (para no capturar `descuento`).
    let e_id = descuento.id.clone();
    let e_code = descuento.code.clone();
    let e_kind = if descuento.kind == "fixed" { "fixed" } else { "percent" };
    let e_valor = if descuento.kind == "fixed" {
        api::cents_to_input(Some(descuento.value.round() as i64))
    } else if descuento.value.fract() == 0.0 {
        format!("{}", descuento.value as i64)
    } else {
        format!("{}", descuento.value)
    };
    let e_minimo = api::cents_to_input(descuento.min_subtotal_cents);
    let e_activo = descuento.active;
    let e_expira = api::rfc_a_datetime_local(descuento.expires_at.as_deref());
    let e_limite = descuento
        .usage_limit
        .map(|l| l.to_string())
        .unwrap_or_default();

    // Datos propios de la acción Eliminar.
    let d_id = descuento.id.clone();
    let d_code = descuento.code.clone();

    rsx! {
        tr {
            td {
                div { class: "cell-stack",
                    strong { class: "mono", "{show_code}" }
                    span { class: "muted small", "{show_kind}" }
                }
            }
            td { class: "nowrap", strong { "{show_valor}" } }
            td { class: "num nowrap", "{show_minimo}" }
            td { class: "nowrap", "{show_usos}" }
            td { class: "nowrap", span { class: "muted small", "{show_vigencia}" } }
            td { {insignia_estado(show_activo, show_estado_clave)} }
            td { class: "cell-actions",
                div { class: "row-actions",
                    button {
                        class: "btn btn-ghost btn-small",
                        r#type: "button",
                        disabled: eliminando(),
                        onclick: move |_| {
                            form.editando_id.set(Some(e_id.clone()));
                            form.codigo.set(e_code.clone());
                            form.tipo.set(e_kind.to_string());
                            form.valor.set(e_valor.clone());
                            form.minimo.set(e_minimo.clone());
                            form.activo.set(e_activo);
                            form.expira.set(e_expira.clone());
                            form.limite.set(e_limite.clone());
                            form.error_form.set(None);
                            error_borrar.set(None);
                        },
                        "Editar"
                    }
                    button {
                        class: "btn btn-danger-ghost btn-small",
                        r#type: "button",
                        disabled: eliminando(),
                        onclick: move |_| {
                            if eliminando() {
                                return;
                            }
                            let pregunta = format!("¿Eliminar el descuento «{}»?", d_code);
                            if !api::confirmar(&pregunta) {
                                return;
                            }
                            eliminando.set(true);
                            error_borrar.set(None);
                            let id = d_id.clone();
                            let codigo = d_code.clone();
                            let sesion = sesion;
                            let navegacion = navegacion;
                            let mut recarga = form.recarga;
                            spawn(async move {
                                match api::delete_discount(&id).await {
                                    Ok(_) => {
                                        eliminando.set(false);
                                        navegacion.aviso(format!("Descuento eliminado: {codigo}."));
                                        if (form.editando_id)() == Some(id.clone()) {
                                            form.editando_id.set(None);
                                            form.codigo.set(String::new());
                                            form.tipo.set("percent".to_string());
                                            form.valor.set(String::new());
                                            form.minimo.set(String::new());
                                            form.activo.set(true);
                                            form.expira.set(String::new());
                                            form.limite.set(String::new());
                                            form.error_form.set(None);
                                        }
                                        recarga.set(recarga() + 1);
                                    }
                                    Err(error) => {
                                        eliminando.set(false);
                                        error_borrar.set(Some(sesion.manejar_error(&error)));
                                    }
                                }
                            });
                        },
                        if eliminando() { "Eliminando…" } else { "Eliminar" }
                    }
                }
                if let Some(mensaje) = error_borrar() {
                    p { class: "inline-error", role: "alert", "{mensaje}" }
                }
            }
        }
    }
}
