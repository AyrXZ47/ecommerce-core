//! Pedidos: listado con filtros y detalle con actualización de estado,
//! fulfillment (guía de paquetería) y nota interna.

use dioxus::prelude::*;

use crate::api::{self, Address, AdminOrder};
use crate::ui::{alerta_error, alerta_info, alerta_ok, alerta_warn, cargando, insignia_estado, vacio};
use crate::{NavCtx, SessionCtx, Vista};

const ESTADOS_PEDIDO: [&str; 6] = [
    "pending_payment",
    "paid",
    "processing",
    "shipped",
    "delivered",
    "cancelled",
];

fn filtrar_pedidos(items: &[AdminOrder], busqueda: &str, estado: &str) -> Vec<AdminOrder> {
    let q = busqueda.trim().to_lowercase();
    items
        .iter()
        .filter(|pedido| estado == "todos" || pedido.status == estado)
        .filter(|pedido| {
            if q.is_empty() {
                return true;
            }
            pedido.order_number.to_lowercase().contains(&q)
                || pedido.customer.name.to_lowercase().contains(&q)
                || pedido.customer.email.to_lowercase().contains(&q)
                || pedido.status.to_lowercase().contains(&q)
                || pedido.estado_pago().to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

#[component]
pub fn OrdersPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let mut recarga = use_signal(|| 0u32);
    let mut busqueda = use_signal(String::new);
    let mut filtro = use_signal(|| "todos".to_string());

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_orders_admin()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    let estado = datos();
    let filtrados: Option<Vec<AdminOrder>> = match &estado {
        Some(Ok(lista)) => Some(filtrar_pedidos(&lista.items, &busqueda(), &filtro())),
        _ => None,
    };
    let total = match &estado {
        Some(Ok(lista)) => lista.items.len(),
        _ => 0,
    };
    let filtrados_len = filtrados.as_ref().map(Vec::len).unwrap_or(0);

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Ventas" }
                    h1 { "Pedidos" }
                    p { class: "lead", "Da seguimiento a cada compra: pago, preparación, envío y entrega." }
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

            section { class: "panel filters-panel", aria_label: "Filtros de pedidos",
                div { class: "filters-row",
                    div { class: "field field-grow",
                        label { r#for: "pedido-buscar", "Buscar" }
                        input {
                            id: "pedido-buscar",
                            class: "input",
                            r#type: "search",
                            placeholder: "Número de pedido, cliente o correo…",
                            value: "{busqueda}",
                            oninput: move |e| busqueda.set(e.value()),
                        }
                    }
                    div { class: "field field-select",
                        label { r#for: "pedido-estado", "Estado" }
                        select {
                            id: "pedido-estado",
                            class: "input",
                            value: "{filtro}",
                            onchange: move |e| filtro.set(e.value()),
                            option { value: "todos", "Todos" }
                            for estado_pedido in ESTADOS_PEDIDO {
                                option {
                                    value: estado_pedido,
                                    "{api::etiqueta_pedido(estado_pedido)}"
                                }
                            }
                        }
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| {
                            busqueda.set(String::new());
                            filtro.set("todos".to_string());
                        },
                        "Limpiar"
                    }
                }
                p { class: "filters-count muted small", role: "status",
                    "{filtrados_len} de {total} pedido(s)"
                }
            }

            match estado {
                None => rsx! { {cargando("Cargando pedidos…")} },
                Some(Err(mensaje)) => rsx! {
                    div { class: "alert error alert-row", role: "alert",
                        div {
                            strong { "No se pudieron cargar los pedidos" }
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
                        {vacio("Todavía no hay pedidos", "Cuando alguien compre en la tienda, el pedido aparecerá aquí.")}
                    } else if filtrados_len == 0 {
                        {vacio("Sin resultados", "Ningún pedido coincide con la búsqueda o el estado elegido.")}
                    } else {
                        div { class: "order-list",
                            for pedido in filtrados.clone().unwrap_or_default() {
                                OrderRow { key: "{pedido.order_number}", pedido: pedido }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn OrderRow(pedido: AdminOrder) -> Element {
    let navegacion = use_context::<NavCtx>();
    let id_destino = if pedido.id.trim().is_empty() {
        pedido.order_number.clone()
    } else {
        pedido.id.clone()
    };
    let etiqueta_estado = api::etiqueta_pedido(&pedido.status);
    let etiqueta_pago = api::etiqueta_pago(pedido.estado_pago());
    let clase_pago = api::clase_badge(pedido.estado_pago());
    rsx! {
        article { class: "order-row",
            div { class: "order-main",
                div { class: "order-head",
                    strong { class: "order-number", "{pedido.order_number}" }
                    {insignia_estado(&etiqueta_estado, &pedido.status)}
                }
                div { class: "order-customer",
                    strong { "{pedido.customer.name}" }
                    span { class: "muted", "{pedido.customer.email}" }
                }
                div { class: "order-meta",
                    span { class: "muted small", "{api::fmt_fecha(&pedido.created_at)}" }
                    if !pedido.items.is_empty() {
                        span { class: "meta-sep", "·" }
                        span { class: "muted small", "{pedido.items.len()} artículo(s)" }
                    }
                    span { class: "meta-sep", "·" }
                    span { class: format!("badge {clase_pago}"), "Pago: {etiqueta_pago}" }
                }
            }
            div { class: "order-side",
                strong { class: "order-total", "{api::fmt_mxn(pedido.total_cents)}" }
                button {
                    class: "btn btn-primary btn-small",
                    r#type: "button",
                    aria_label: "Ver detalle del pedido {pedido.order_number}",
                    onclick: move |_| navegacion.ir_limpio(Vista::PedidoDetalle(id_destino.clone())),
                    "Ver detalle"
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Detalle de pedido
// ---------------------------------------------------------------------------

fn lineas_direccion(direccion: &Address) -> Vec<String> {
    let mut lineas = Vec::new();
    let linea1 = direccion.line1.trim();
    if !linea1.is_empty() {
        lineas.push(linea1.to_string());
    }
    if let Some(linea2) = direccion.line2.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        lineas.push(linea2.to_string());
    }
    let ciudad_estado = format!(
        "{} {}, {}",
        direccion.postal_code.trim(),
        direccion.city.trim(),
        direccion.state.trim()
    );
    let ciudad_estado = ciudad_estado.trim_matches(|c: char| c == ',' || c.is_whitespace());
    if !ciudad_estado.is_empty() {
        lineas.push(ciudad_estado.to_string());
    }
    let pais = direccion.country.trim();
    if !pais.is_empty() && !pais.eq_ignore_ascii_case("MX") {
        lineas.push(pais.to_string());
    }
    if let Some(referencias) = direccion
        .references
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        lineas.push(format!("Referencias: {referencias}"));
    }
    if lineas.is_empty() {
        lineas.push("Sin dirección capturada".to_string());
    }
    lineas
}

fn texto_opcional(valor: Option<&String>) -> String {
    valor
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("—")
        .to_string()
}

#[component]
pub fn OrderDetailPage(id: String) -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();

    let mut recarga = use_signal(|| 0u32);
    let mut cargando_datos = use_signal(|| true);
    let mut error_carga = use_signal(|| Option::<String>::None);
    let mut pedido = use_signal(|| Option::<AdminOrder>::None);

    let mut estado = use_signal(|| "pending_payment".to_string());
    let mut estado_guardado = use_signal(|| "pending_payment".to_string());
    let mut carrier = use_signal(String::new);
    let mut tracking_number = use_signal(String::new);
    let mut tracking_url = use_signal(String::new);
    let mut tracking_note = use_signal(String::new);
    let mut admin_note = use_signal(String::new);

    let mut guardando = use_signal(|| false);
    let mut error_form = use_signal(|| Option::<String>::None);
    let mut mensaje_exito = use_signal(|| Option::<String>::None);

    let id_carga = id.clone();
    use_effect(move || {
        let _ = recarga();
        let id_actual = id_carga.clone();
        let sesion = sesion;
        cargando_datos.set(true);
        error_carga.set(None);
        spawn(async move {
            match api::get_order_admin(&id_actual).await {
                Ok(detalle) => {
                    estado.set(detalle.status.clone());
                    estado_guardado.set(detalle.status.clone());
                    carrier.set(detalle.fulfillment.carrier.clone().unwrap_or_default());
                    tracking_number.set(
                        detalle.fulfillment.tracking_number.clone().unwrap_or_default(),
                    );
                    tracking_url.set(detalle.fulfillment.tracking_url.clone().unwrap_or_default());
                    tracking_note.set(
                        detalle.fulfillment.tracking_note.clone().unwrap_or_default(),
                    );
                    admin_note.set(detalle.admin_note.clone().unwrap_or_default());
                    pedido.set(Some(detalle));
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
        let Some(actual) = pedido() else {
            return;
        };
        let id_pedido = if actual.id.trim().is_empty() {
            actual.order_number.clone()
        } else {
            actual.id.clone()
        };
        let estado_anterior = estado_guardado();
        let nuevo_estado = estado();
        let body = serde_json::json!({
            "status": nuevo_estado,
            "admin_note": admin_note().trim(),
            "fulfillment": {
                "carrier": carrier().trim(),
                "tracking_number": tracking_number().trim(),
                "tracking_url": tracking_url().trim(),
                "tracking_note": tracking_note().trim(),
            }
        });
        guardando.set(true);
        error_form.set(None);
        mensaje_exito.set(None);
        let sesion = sesion;
        spawn(async move {
            match api::patch_order_admin(&id_pedido, body).await {
                Ok(actualizado) => {
                    guardando.set(false);
                    estado.set(actualizado.status.clone());
                    estado_guardado.set(actualizado.status.clone());
                    carrier.set(actualizado.fulfillment.carrier.clone().unwrap_or_default());
                    tracking_number.set(
                        actualizado
                            .fulfillment
                            .tracking_number
                            .clone()
                            .unwrap_or_default(),
                    );
                    tracking_url.set(
                        actualizado
                            .fulfillment
                            .tracking_url
                            .clone()
                            .unwrap_or_default(),
                    );
                    tracking_note.set(
                        actualizado
                            .fulfillment
                            .tracking_note
                            .clone()
                            .unwrap_or_default(),
                    );
                    admin_note.set(actualizado.admin_note.clone().unwrap_or_default());
                    pedido.set(Some(actualizado.clone()));
                    let mensaje = if actualizado.status == "shipped"
                        && estado_anterior != "shipped"
                    {
                        "Pedido marcado como enviado. Se envió un correo al cliente con la guía de rastreo."
                            .to_string()
                    } else if actualizado.status == "cancelled" && estado_anterior != "cancelled" {
                        "Pedido cancelado. Si estaba pagado, el stock se devolvió; el reembolso en Stripe se gestiona aparte."
                            .to_string()
                    } else {
                        "Cambios guardados correctamente.".to_string()
                    };
                    mensaje_exito.set(Some(mensaje));
                }
                Err(error) => {
                    guardando.set(false);
                    let mensaje = sesion.manejar_error(&error);
                    error_form.set(Some(mensaje));
                }
            }
        });
    };

    let titulo_pedido = pedido()
        .map(|p| format!("Pedido {}", p.order_number))
        .unwrap_or_else(|| "Detalle de pedido".to_string());

    rsx! {
        div { class: "page order-detail-page",
            header { class: "page-head",
                div {
                    button {
                        class: "back-link",
                        r#type: "button",
                        onclick: move |_| navegacion.ir_limpio(Vista::Pedidos),
                        "← Pedidos"
                    }
                    p { class: "eyebrow", "Ventas" }
                    h1 { "{titulo_pedido}" }
                    if let Some(actual) = pedido() {
                        div { class: "order-subline",
                            {insignia_estado(&api::etiqueta_pedido(&actual.status), &actual.status)}
                            span { class: "muted", "Creado {api::fmt_fecha(&actual.created_at)}" }
                        }
                    }
                }
                div { class: "page-actions",
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| recarga.set(recarga() + 1),
                        "Recargar"
                    }
                }
            }

            if cargando_datos() {
                {cargando("Cargando pedido…")}
            } else if let Some(mensaje) = error_carga() {
                div { class: "alert error alert-row", role: "alert",
                    div {
                        strong { "No se pudo cargar el pedido" }
                        p { "{mensaje}" }
                    }
                    div { class: "row-actions",
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| recarga.set(recarga() + 1),
                            "Reintentar"
                        }
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| navegacion.ir_limpio(Vista::Pedidos),
                            "Volver a pedidos"
                        }
                    }
                }
            } else if let Some(actual) = pedido() {
                if let Some(mensaje) = error_form() {
                    {alerta_error(&mensaje)}
                }
                if let Some(mensaje) = mensaje_exito() {
                    {alerta_ok(&mensaje)}
                }
                div { class: "detail-grid",
                    div { class: "detail-main",
                        section { class: "panel", aria_label: "Artículos del pedido",
                            div { class: "panel-head",
                                div {
                                    h2 { class: "panel-title", "Artículos" }
                                    p { class: "panel-sub", "{actual.items.len()} producto(s) en este pedido" }
                                }
                            }
                            if actual.items.is_empty() {
                                p { class: "muted", "Este pedido no tiene artículos registrados." }
                            } else {
                                div { class: "table-wrap",
                                    table { class: "table items-table",
                                        thead {
                                            tr {
                                                th { "Producto" }
                                                th { class: "num", "Precio unit." }
                                                th { class: "num", "Cant." }
                                                th { class: "num", "Importe" }
                                            }
                                        }
                                        tbody {
                                            for (indice, articulo) in actual.items.iter().enumerate() {
                                                tr { key: "{indice}",
                                                    td {
                                                        div { class: "order-item-product",
                                                            if let Some(imagen) = articulo.image.as_ref().filter(|i| !i.trim().is_empty()) {
                                                                img {
                                                                    class: "order-item-thumb",
                                                                    src: "{api::media_url(imagen)}",
                                                                    alt: "Imagen de {articulo.name}",
                                                                    loading: "lazy",
                                                                }
                                                            } else {
                                                                span { class: "order-item-thumb thumb-placeholder", aria_hidden: "true", "•" }
                                                            }
                                                            div { class: "cell-stack",
                                                                strong { "{articulo.name}" }
                                                                if let Some(variante) = articulo.variant_name.as_ref().filter(|v| !v.trim().is_empty()) {
                                                                    span { class: "muted small", "{variante}" }
                                                                }
                                                                if let Some(sku) = articulo.sku.as_ref().filter(|s| !s.trim().is_empty()) {
                                                                    span { class: "mono muted small", "SKU {sku}" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    td { class: "num nowrap", "{api::fmt_mxn(articulo.unit_price_cents)}" }
                                                    td { class: "num", "{articulo.quantity}" }
                                                    td { class: "num nowrap", "{api::fmt_mxn(articulo.line_total_cents)}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "totals",
                                dl { class: "totals-list",
                                    div { class: "totals-row",
                                        dt { "Subtotal" }
                                        dd { "{api::fmt_mxn(actual.subtotal_cents)}" }
                                    }
                                    if actual.discount_cents > 0 || actual.discount_code.is_some() {
                                        div { class: "totals-row",
                                            dt {
                                                "Descuento"
                                                if let Some(codigo) = actual.discount_code.as_ref().filter(|c| !c.trim().is_empty()) {
                                                    span { class: "mono muted small", " ({codigo})" }
                                                }
                                            }
                                            dd { class: "discount", "−{api::fmt_mxn(actual.discount_cents)}" }
                                        }
                                    }
                                    div { class: "totals-row",
                                        dt { "Envío" }
                                        dd { "{api::fmt_mxn(actual.shipping_cents)}" }
                                    }
                                    div { class: "totals-row",
                                        dt {
                                            "IVA"
                                            span { class: "muted small", " ({actual.currency})" }
                                        }
                                        dd { "{api::fmt_mxn(actual.tax_cents)}" }
                                    }
                                    div { class: "totals-row totals-total",
                                        dt { "Total" }
                                        dd { "{api::fmt_mxn(actual.total_cents)}" }
                                    }
                                }
                            }
                        }

                        div { class: "info-grid",
                            section { class: "panel", aria_label: "Cliente y envío",
                                div { class: "panel-head",
                                    div {
                                        h2 { class: "panel-title", "Cliente y envío" }
                                    }
                                }
                                dl { class: "kv",
                                    div { dt { "Cliente" } dd { strong { "{actual.customer.name}" } } }
                                    div { dt { "Correo" }
                                        dd {
                                            if actual.customer.email.trim().is_empty() {
                                                "—"
                                            } else {
                                                a { href: "mailto:{actual.customer.email}", "{actual.customer.email}" }
                                            }
                                        }
                                    }
                                    if let Some(telefono) = actual.customer.phone.as_ref().filter(|t| !t.trim().is_empty()) {
                                        div { dt { "Teléfono" } dd { "{telefono}" } }
                                    }
                                    div { dt { "Dirección" }
                                        dd {
                                            for linea in lineas_direccion(&actual.shipping_address) {
                                                div { "{linea}" }
                                            }
                                        }
                                    }
                                    div { dt { "Método de envío" }
                                        dd {
                                            {
                                                actual
                                                    .shipping_method
                                                    .as_ref()
                                                    .map(|m| m.name.clone())
                                                    .filter(|n| !n.trim().is_empty())
                                                    .or_else(|| actual.shipping_method_id.clone())
                                                    .unwrap_or_else(|| "—".to_string())
                                            }
                                        }
                                    }
                                    if let Some(nota) = actual.customer_note.as_ref().filter(|n| !n.trim().is_empty()) {
                                        div { dt { "Nota del cliente" } dd { "{nota}" } }
                                    }
                                }
                            }

                            section { class: "panel", aria_label: "Pago",
                                div { class: "panel-head",
                                    div {
                                        h2 { class: "panel-title", "Pago" }
                                    }
                                }
                                dl { class: "kv",
                                    div { dt { "Estado del pago" }
                                        dd {
                                            {insignia_estado(&api::etiqueta_pago(actual.estado_pago()), actual.estado_pago())}
                                        }
                                    }
                                    div { dt { "Proveedor" }
                                        dd { "{texto_opcional(actual.payment.provider.as_ref())}" }
                                    }
                                    div { dt { "Estado (proveedor)" }
                                        dd { "{texto_opcional(actual.payment.status.as_ref())}" }
                                    }
                                    if let Some(pagado) = actual.paid_at.as_ref().or(actual.payment.paid_at.as_ref()) {
                                        div { dt { "Pagado" } dd { "{api::fmt_fecha(pagado)}" } }
                                    }
                                    div { dt { "Sesión Stripe" }
                                        dd { code { class: "mono small break", "{texto_opcional(actual.payment.stripe_session_id.as_ref())}" } }
                                    }
                                    div { dt { "Payment Intent" }
                                        dd { code { class: "mono small break", "{texto_opcional(actual.payment.stripe_payment_intent.as_ref())}" } }
                                    }
                                    div { dt { "Pedido" }
                                        dd { code { class: "mono small break",
                                            if actual.id.trim().is_empty() {
                                                "{actual.order_number}"
                                            } else {
                                                "{actual.id}"
                                            }
                                        } }
                                    }
                                }
                            }
                        }
                    }

                    aside { class: "detail-side",
                        section { class: "panel manage-panel", aria_label: "Gestionar pedido",
                            div { class: "panel-head",
                                div {
                                    h2 { class: "panel-title", "Gestionar pedido" }
                                    p { class: "panel-sub", "Estado, envío y nota interna" }
                                }
                            }
                            form { class: "stack-form", onsubmit: guardar,
                                div { class: "field",
                                    label { r#for: "detalle-estado", "Estado del pedido" }
                                    select {
                                        id: "detalle-estado",
                                        class: "input",
                                        value: "{estado}",
                                        onchange: move |e| estado.set(e.value()),
                                        for estado_pedido in ESTADOS_PEDIDO {
                                            option {
                                                value: estado_pedido,
                                                "{api::etiqueta_pedido(estado_pedido)}"
                                            }
                                        }
                                    }
                                    if estado() == "cancelled" && estado_guardado() != "cancelled" {
                                        {alerta_warn("Al cancelar un pedido pagado se devuelve el stock; el reembolso en Stripe se gestiona aparte.")}
                                    }
                                }

                                {alerta_info("El envío lo gestiona la tienda. Al guardar con estado «Enviado» se manda automáticamente un correo al cliente con la guía de rastreo.")}

                                if estado() == "shipped" && tracking_number().trim().is_empty() {
                                    {alerta_warn("Aún no capturas número de guía: el correo avisará el envío sin guía de rastreo.")}
                                }

                                fieldset { class: "fieldset",
                                    legend { "Datos de envío (fulfillment)" }
                                    div { class: "field",
                                        label { r#for: "detalle-carrier", "Paquetería" }
                                        input {
                                            id: "detalle-carrier",
                                            class: "input",
                                            r#type: "text",
                                            placeholder: "Ej. Estafeta, DHL, Correos de México",
                                            value: "{carrier}",
                                            oninput: move |e| carrier.set(e.value()),
                                        }
                                    }
                                    div { class: "field",
                                        label { r#for: "detalle-guia", "Número de guía" }
                                        input {
                                            id: "detalle-guia",
                                            class: "input",
                                            r#type: "text",
                                            placeholder: "Ej. 1234567890",
                                            value: "{tracking_number}",
                                            oninput: move |e| tracking_number.set(e.value()),
                                        }
                                    }
                                    div { class: "field",
                                        label { r#for: "detalle-url", "URL de rastreo" }
                                        input {
                                            id: "detalle-url",
                                            class: "input",
                                            r#type: "url",
                                            inputmode: "url",
                                            placeholder: "https://…",
                                            value: "{tracking_url}",
                                            oninput: move |e| tracking_url.set(e.value()),
                                        }
                                    }
                                    div { class: "field",
                                        label { r#for: "detalle-nota-envio", "Nota de envío" }
                                        textarea {
                                            id: "detalle-nota-envio",
                                            class: "input",
                                            rows: "2",
                                            placeholder: "Detalles para el cliente o el equipo (opcional)",
                                            value: "{tracking_note}",
                                            oninput: move |e| tracking_note.set(e.value()),
                                        }
                                    }
                                }

                                if actual.fulfillment.shipped_at.is_some() || actual.fulfillment.delivered_at.is_some() {
                                    dl { class: "kv compact",
                                        if let Some(enviado) = actual.fulfillment.shipped_at.as_ref() {
                                            div { dt { "Enviado" } dd { "{api::fmt_fecha(enviado)}" } }
                                        }
                                        if let Some(entregado) = actual.fulfillment.delivered_at.as_ref() {
                                            div { dt { "Entregado" } dd { "{api::fmt_fecha(entregado)}" } }
                                        }
                                    }
                                }

                                div { class: "field",
                                    label { r#for: "detalle-nota-admin", "Nota interna (admin)" }
                                    textarea {
                                        id: "detalle-nota-admin",
                                        class: "input",
                                        rows: "3",
                                        placeholder: "Solo visible para el equipo de la tienda",
                                        value: "{admin_note}",
                                        oninput: move |e| admin_note.set(e.value()),
                                    }
                                }

                                if let Some(mensaje) = error_form() {
                                    {alerta_error(&mensaje)}
                                }
                                button {
                                    class: "btn btn-primary btn-block",
                                    r#type: "submit",
                                    disabled: guardando(),
                                    if guardando() { "Guardando…" } else { "Guardar cambios" }
                                }
                            }
                        }
                    }
                }
            } else {
                {vacio("Pedido no encontrado", "El pedido solicitado no está disponible.")}
            }
        }
    }
}
