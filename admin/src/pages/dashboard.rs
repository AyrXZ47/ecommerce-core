//! Dashboard: KPIs, ventas diarias (14 días), últimos pedidos y top productos.

use dioxus::prelude::*;

use crate::api::{self, DailySale, RecentOrder};
use crate::ui::{cargando, insignia_estado, vacio};
use crate::{NavCtx, SessionCtx, Vista};

#[component]
pub fn DashboardPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let mut recarga = use_signal(|| 0u32);

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::get_dashboard()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    rsx! {
        div { class: "page dashboard-page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Resumen de la tienda" }
                    h1 { "Dashboard" }
                    p { class: "lead", "Lo que está pasando hoy en tu tienda, sin ruido." }
                }
                div { class: "page-actions",
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| recarga.set(recarga() + 1),
                        "Actualizar"
                    }
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| navegacion.ir_limpio(Vista::ProductoForm(None)),
                        "Nuevo producto"
                    }
                }
            }
            match datos() {
                None => rsx! { {cargando("Cargando el resumen de tu tienda…")} },
                Some(Err(mensaje)) => rsx! {
                    div { class: "alert error alert-row", role: "alert",
                        div {
                            strong { "No se pudo cargar el dashboard" }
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
                Some(Ok(data)) => rsx! {
                    div { class: "stats-grid",
                        article { class: "stat-card stat-primary",
                            span { class: "stat-label", "Ingresos pagados" }
                            strong { class: "stat-value", "{api::fmt_mxn(data.revenue_paid_cents)}" }
                            span { class: "stat-note",
                                "{data.paid_orders_count} pedido(s) pagado(s) de {data.orders_count}"
                            }
                        }
                        article { class: "stat-card",
                            span { class: "stat-label", "Pedidos" }
                            strong { class: "stat-value", "{data.orders_count}" }
                            span { class: "stat-note",
                                "{data.paid_orders_count} pagados · {data.pending_orders_count} pendientes"
                            }
                        }
                        article { class: "stat-card",
                            span { class: "stat-label", "Productos activos" }
                            strong { class: "stat-value", "{data.active_products}" }
                            span { class: "stat-note", "Publicados en la tienda" }
                        }
                        article { class: if data.low_stock_products > 0 { "stat-card stat-warn" } else { "stat-card" },
                            span { class: "stat-label", "Stock bajo" }
                            strong { class: "stat-value", "{data.low_stock_products}" }
                            span { class: "stat-note", "Productos activos por agotarse" }
                        }
                    }

                    div { class: "dash-grid",
                        section { class: "panel chart-panel", aria_label: "Ventas diarias",
                            div { class: "panel-head",
                                div {
                                    h2 { class: "panel-title", "Ventas últimos 14 días" }
                                    p { class: "panel-sub", "Ingresos pagados por día" }
                                }
                            }
                            if data.daily_sales.is_empty() {
                                {vacio("Sin ventas todavía", "Cuando recibas pedidos pagados verás la gráfica diaria aquí.")}
                            } else {
                                {
                                    let max = data.daily_sales.iter().map(|d| d.revenue_cents).max().unwrap_or(0);
                                    let total: i64 = data.daily_sales.iter().map(|d| d.revenue_cents).sum();
                                    let pedidos: i64 = data.daily_sales.iter().map(|d| d.orders).sum();
                                    rsx! {
                                        div { class: "chart-summary",
                                            span { strong { "{api::fmt_mxn(total)}" }, " en 14 días" }
                                            span { class: "muted", "{pedidos} pedidos" }
                                        }
                                        div {
                                            class: "chart",
                                            role: "img",
                                            aria_label: "Gráfica de ventas diarias de los últimos 14 días. Total {api::fmt_mxn(total)}.",
                                            for dia in data.daily_sales.iter().cloned() {
                                                BarraDia { key: "{dia.date}", dia: dia, max: max }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        section { class: "panel top-panel", aria_label: "Productos más vendidos",
                            div { class: "panel-head",
                                div {
                                    h2 { class: "panel-title", "Top productos" }
                                    p { class: "panel-sub", "Por ingresos pagados" }
                                }
                            }
                            if data.top_products.is_empty() {
                                {vacio("Aún no hay ventas pagadas", "Los productos más vendidos aparecerán cuando se paguen pedidos.")}
                            } else {
                                ol { class: "top-list",
                                    for (indice, producto) in data.top_products.iter().enumerate() {
                                        li { class: "top-item", key: "{producto.name}-{indice}",
                                            span { class: "top-rank", "{api::dos_digitos(indice + 1)}" }
                                            div { class: "top-info",
                                                strong { "{producto.name}" }
                                                span { class: "muted small", "{producto.quantity} vendidos" }
                                            }
                                            span { class: "top-revenue", "{api::fmt_mxn(producto.revenue_cents)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    section { class: "panel recent-panel", aria_label: "Últimos pedidos",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Últimos pedidos" }
                                p { class: "panel-sub", "Los pedidos más recientes de la tienda" }
                            }
                            button {
                                class: "btn btn-ghost btn-small",
                                r#type: "button",
                                onclick: move |_| navegacion.ir_limpio(Vista::Pedidos),
                                "Ver todos"
                            }
                        }
                        if data.recent_orders.is_empty() {
                            {vacio("Todavía no hay pedidos", "Cuando alguien compre en la tienda, el pedido aparecerá aquí.")}
                        } else {
                            div { class: "table-wrap",
                                table { class: "table",
                                    thead {
                                        tr {
                                            th { "Pedido" }
                                            th { "Cliente" }
                                            th { "Fecha" }
                                            th { class: "num", "Total" }
                                            th { "Estado" }
                                            th { span { class: "sr-only", "Acciones" } }
                                        }
                                    }
                                    tbody {
                                        for pedido in data.recent_orders.iter().cloned() {
                                            RecentOrderRow { key: "{pedido.order_number}", pedido: pedido }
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

#[component]
fn BarraDia(dia: DailySale, max: i64) -> Element {
    let pct = if max <= 0 || dia.revenue_cents <= 0 {
        2.0
    } else {
        (((dia.revenue_cents as f64 / max as f64) * 100.0).round()).clamp(6.0, 100.0)
    };
    let pct_txt = format!("{pct:.1}");
    let detalle = format!(
        "{}: {} · {} pedidos",
        dia.date,
        api::fmt_mxn(dia.revenue_cents),
        dia.orders
    );
    let numero = if dia.date.is_ascii() && dia.date.len() >= 10 {
        let d = dia.date[8..10].trim_start_matches('0');
        if d.is_empty() {
            "0".to_string()
        } else {
            d.to_string()
        }
    } else {
        dia.date.clone()
    };
    rsx! {
        div { class: "chart-col", title: "{detalle}",
            div { class: "chart-track",
                div {
                    class: if dia.revenue_cents > 0 { "chart-bar" } else { "chart-bar vacia" },
                    style: "height: {pct_txt}%;",
                    aria_hidden: "true",
                }
            }
            span { class: "chart-label", aria_hidden: "true", "{numero}" }
        }
    }
}

#[component]
fn RecentOrderRow(pedido: RecentOrder) -> Element {
    let navegacion = use_context::<NavCtx>();
    let id_destino = if pedido.id.trim().is_empty() {
        pedido.order_number.clone()
    } else {
        pedido.id.clone()
    };
    let etiqueta = api::etiqueta_pedido(&pedido.status);
    rsx! {
        tr {
            td { class: "nowrap", strong { class: "order-number", "{pedido.order_number}" } }
            td {
                div { class: "customer-cell",
                    strong { "{pedido.customer.name}" }
                    span { class: "muted small", "{pedido.customer.email}" }
                }
            }
            td { class: "muted nowrap", "{api::fmt_fecha(&pedido.created_at)}" }
            td { class: "num nowrap", "{api::fmt_mxn(pedido.total_cents)}" }
            td { {insignia_estado(&etiqueta, &pedido.status)} }
            td { class: "cell-action",
                button {
                    class: "btn btn-ghost btn-small",
                    r#type: "button",
                    aria_label: "Ver detalle del pedido {pedido.order_number}",
                    onclick: move |_| navegacion.ir_limpio(Vista::PedidoDetalle(id_destino.clone())),
                    "Ver"
                }
            }
        }
    }
}
