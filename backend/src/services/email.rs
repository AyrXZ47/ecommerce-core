use std::time::Duration;

use mongodb::bson::doc;

use crate::db;
use crate::error::{db_error, AppResult};
use crate::models::{EmailOutbox, Order, OrderItem, Store};
use crate::AppState;

pub fn format_mxn(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.abs();
    let pesos = abs / 100;
    let centavos = abs % 100;
    let mut s = pesos.to_string();
    let mut out = String::new();
    while s.len() > 3 {
        let split = s.len() - 3;
        let tail = s.split_off(split);
        if !out.is_empty() {
            out = format!("{tail},{out}");
        } else {
            out = tail;
        }
    }
    if !out.is_empty() {
        out = format!("{s},{out}");
    } else {
        out = s;
    }
    format!("{}${}.{:02}", if negative { "-" } else { "" }, out, centavos)
}

pub fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn items_rows(items: &[OrderItem]) -> String {
    items
        .iter()
        .map(|item| {
            let name = escape_html(&item.name);
            let variant = item
                .variant_name
                .as_ref()
                .map(|v| format!("<span style=\"color:#6b6257\"> · {}</span>", escape_html(v)))
                .unwrap_or_default();
            format!(
                "<tr><td style=\"padding:10px 0;border-bottom:1px solid #e8dfcf;\">{name}{variant}<br><span style=\"color:#6b6257\">Cantidad: {qty}</span></td><td style=\"padding:10px 0;border-bottom:1px solid #e8dfcf;text-align:right;white-space:nowrap;\">{total}</td></tr>",
                qty = item.quantity,
                total = format_mxn(item.line_total_cents)
            )
        })
        .collect::<Vec<_>>()
        .join("")
}

fn email_shell(store: &Store, title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}</title></head>
<body style="margin:0;padding:0;background:#f4ead8;font-family:Georgia,'Times New Roman',serif;color:#2a211b;">
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="background:#f4ead8;padding:24px 12px;"><tr><td align="center">
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="max-width:600px;background:#fffaf0;border:1px solid #e1d3ba;">
<tr><td style="background:#14251f;color:#f4ead8;padding:22px 28px;">
<div style="font-size:13px;letter-spacing:2px;text-transform:uppercase;color:#b68a4e;">{store}</div>
<div style="font-size:26px;margin-top:6px;">{title}</div>
</td></tr>
<tr><td style="padding:26px 28px;font-family:Arial,Helvetica,sans-serif;font-size:15px;line-height:1.6;color:#2a211b;">{body}</td></tr>
<tr><td style="padding:18px 28px;background:#f0e4cf;font-family:Arial,Helvetica,sans-serif;font-size:12px;color:#6b6257;">
Este correo se envió automáticamente por la tienda en línea. La tienda se encarga del empaque, la paquetería y la entrega de tu pedido.
</td></tr>
</table></td></tr></table></body></html>"#,
        store = escape_html(&store.name),
        title = escape_html(title),
        body = body
    )
}

pub fn customer_confirmation_html(store: &Store, order: &Order) -> String {
    let body = format!(
        r#"<p style="margin:0 0 14px;">Hola {name}, gracias por tu compra. Estamos preparando tu pedido con mucho cuidado.</p>
<p style="margin:0 0 14px;"><strong>Pedido:</strong> {number}<br><strong>Total pagado:</strong> {total} {currency}<br><strong>Envío:</strong> {shipping}</p>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="margin:16px 0;">{items}</table>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="font-size:14px;">
<tr><td style="padding:3px 0;">Subtotal</td><td style="text-align:right;">{subtotal}</td></tr>
<tr><td style="padding:3px 0;">Descuento</td><td style="text-align:right;">-{discount}</td></tr>
<tr><td style="padding:3px 0;">Envío ({shipping_name})</td><td style="text-align:right;">{shipping_cost}</td></tr>
<tr><td style="padding:3px 0;">IVA incluido</td><td style="text-align:right;">{tax}</td></tr>
<tr><td style="padding:9px 0 0;font-weight:bold;border-top:1px solid #14251f;">Total</td><td style="padding:9px 0 0;text-align:right;font-weight:bold;border-top:1px solid #14251f;">{total}</td></tr>
</table>
<div style="margin-top:22px;padding:16px;background:#f4ead8;border-left:3px solid #b68a4e;">
<strong>Entrega</strong><br>{shipping_name} · {days}<br>{address}
</div>
<p style="margin:18px 0 0;color:#6b6257;">Cuando la tienda te envíe tu paquete, recibirás otro correo con el número de guía para rastrearlo. Si tienes dudas, responde a este correo o escríbenos por WhatsApp.</p>"#,
        name = escape_html(&order.customer.name),
        number = escape_html(&order.order_number),
        total = format_mxn(order.total_cents),
        currency = escape_html(&order.currency),
        shipping = escape_html(&order.shipping_method.name),
        items = items_rows(&order.items),
        subtotal = format_mxn(order.subtotal_cents),
        discount = format_mxn(order.discount_cents),
        shipping_name = escape_html(&order.shipping_method.name),
        shipping_cost = format_mxn(order.shipping_cents),
        tax = format_mxn(order.tax_cents),
        days = "Te avisaremos con la guía de rastreo",
        address = escape_html(&format!(
            "{}, {}{}, {}, {} {}",
            order.shipping_address.line1,
            order.shipping_address.line2.as_deref().map(|s| format!("{s}, ")).unwrap_or_default(),
            order.shipping_address.city,
            order.shipping_address.state,
            order.shipping_address.postal_code,
            order.shipping_address.country
        ))
    );
    email_shell(store, "Gracias por tu compra", &body)
}

pub fn owner_notification_html(store: &Store, order: &Order, admin_url: &str) -> String {
    let body = format!(
        r#"<p style="margin:0 0 14px;"><strong>Nueva venta pagada.</strong> Revisa el pedido y prepáralo para envío. La tienda es responsable del empaque y la paquetería.</p>
<p style="margin:0 0 14px;"><strong>Pedido:</strong> {number}<br><strong>Cliente:</strong> {customer} · {email} · {phone}<br><strong>Total:</strong> {total} {currency}<br><strong>Pago:</strong> {provider} ({payment_status})</p>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="margin:16px 0;">{items}</table>
<div style="margin-top:16px;padding:16px;background:#f4ead8;border-left:3px solid #b68a4e;">
<strong>Enviar a</strong><br>{address}<br><strong>Método:</strong> {shipping}
{notes}
</div>
<p style="margin:18px 0 0;"><a href="{admin_url}" style="display:inline-block;background:#14251f;color:#f4ead8;text-decoration:none;padding:11px 18px;border-radius:999px;">Ver pedido en el panel</a></p>"#,
        number = escape_html(&order.order_number),
        customer = escape_html(&order.customer.name),
        email = escape_html(&order.customer.email),
        phone = escape_html(&order.customer.phone),
        total = format_mxn(order.total_cents),
        currency = escape_html(&order.currency),
        provider = escape_html(&order.payment.provider),
        payment_status = escape_html(&order.payment.status),
        items = items_rows(&order.items),
        address = escape_html(&format!(
            "{}, {}{}, {}, {} {}",
            order.shipping_address.line1,
            order.shipping_address.line2.as_deref().map(|s| format!("{s}, ")).unwrap_or_default(),
            order.shipping_address.city,
            order.shipping_address.state,
            order.shipping_address.postal_code,
            order.shipping_address.country
        )),
        shipping = escape_html(&order.shipping_method.name),
        notes = order
            .customer_note
            .as_ref()
            .map(|n| format!("<br><strong>Nota del cliente:</strong> {}", escape_html(n)))
            .unwrap_or_default(),
        admin_url = escape_html(&format!("{admin_url}/pedidos/{}", order.id))
    );
    email_shell(store, "Nueva venta", &body)
}

pub fn shipping_notification_html(store: &Store, order: &Order) -> String {
    let tracking = match (&order.fulfillment.carrier, &order.fulfillment.tracking_number) {
        (carrier, Some(number)) => format!(
            "<p style=\"margin:0 0 14px;\"><strong>Paquetería:</strong> {}<br><strong>Número de guía:</strong> {}</p>",
            escape_html(carrier.as_deref().unwrap_or("Paquetería")),
            escape_html(number)
        ),
        _ => "<p style=\"margin:0 0 14px;\">La tienda te compartirá los datos de rastreo por este medio.</p>".to_string(),
    };
    let link = order
        .fulfillment
        .tracking_url
        .as_ref()
        .map(|u| {
            format!(
                "<p style=\"margin:0 0 14px;\"><a href=\"{}\" style=\"color:#14251f;\">Rastrear mi pedido</a></p>",
                escape_html(u)
            )
        })
        .unwrap_or_default();
    let body = format!(
        r#"<p style="margin:0 0 14px;">Hola {name}, tu pedido <strong>{number}</strong> ya salió.</p>
{tracking}{link}
<p style="margin:0 0 14px;">Total: {total} {currency}</p>
<p style="margin:0;color:#6b6257;">Gracias por confiar en {store}.</p>"#,
        name = escape_html(&order.customer.name),
        number = escape_html(&order.order_number),
        tracking = tracking,
        link = link,
        total = format_mxn(order.total_cents),
        currency = escape_html(&order.currency),
        store = escape_html(&store.name)
    );
    email_shell(store, "Tu pedido va en camino", &body)
}

pub async fn enqueue_and_send(
    state: &AppState,
    store: &Store,
    kind: &str,
    to: &str,
    subject: &str,
    html: &str,
    order_id: Option<&str>,
) -> AppResult<EmailOutbox> {
    let now = db::now_iso();
    let mut entry = EmailOutbox {
        id: db::new_id(),
        store_id: store.id.clone(),
        kind: kind.to_string(),
        to: to.to_string(),
        subject: subject.to_string(),
        html: html.to_string(),
        status: "pending".to_string(),
        provider: if state.config.resend_api_key.is_empty() {
            "none".to_string()
        } else {
            "resend".to_string()
        },
        error: None,
        order_id: order_id.map(|s| s.to_string()),
        created_at: now.clone(),
        sent_at: None,
    };
    let coll = state.db.collection::<EmailOutbox>(db::EMAIL_OUTBOX);
    coll.insert_one(&entry).await.map_err(db_error)?;

    if state.config.resend_api_key.is_empty() {
        entry.status = "skipped".to_string();
        entry.error = Some("RESEND_API_KEY no configurado; correo guardado en outbox (modo demo).".to_string());
    } else {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| crate::error::AppError::Provider(e.to_string()))?;
        let payload = serde_json::json!({
            "from": state.config.email_from,
            "to": [to],
            "subject": subject,
            "html": html,
        });
        let response = client
            .post("https://api.resend.com/emails")
            .bearer_auth(&state.config.resend_api_key)
            .json(&payload)
            .send()
            .await;
        match response {
            Ok(resp) if resp.status().is_success() => {
                entry.status = "sent".to_string();
                entry.sent_at = Some(db::now_iso());
            }
            Ok(resp) => {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                entry.status = "failed".to_string();
                entry.error = Some(format!("Resend respondió {status}: {}", text.chars().take(240).collect::<String>()));
            }
            Err(err) => {
                entry.status = "failed".to_string();
                entry.error = Some(err.to_string().chars().take(240).collect());
            }
        }
    }
    coll.update_one(
        doc! { "id": &entry.id },
        doc! { "$set": {
            "status": &entry.status,
            "provider": &entry.provider,
            "error": &entry.error,
            "sent_at": &entry.sent_at,
        } },
    )
    .await
    .map_err(db_error)?;
    Ok(entry)
}

pub async fn send_new_order_notifications(state: &AppState, store: &Store, order: &Order) -> AppResult<()> {
    let owner_to = if !state.config.notify_email.is_empty() {
        state.config.notify_email.clone()
    } else {
        store.email.clone()
    };
    if !owner_to.is_empty() {
        let html = owner_notification_html(store, order, &state.config.admin_base_url);
        let subject = format!("Nueva venta {} · {}", order.order_number, store.name);
        if let Err(err) = enqueue_and_send(state, store, "owner_new_sale", &owner_to, &subject, &html, Some(&order.id)).await {
            eprintln!("[email] no se pudo registrar aviso al dueño: {err}");
        }
    }
    let html = customer_confirmation_html(store, order);
    let subject = format!("Gracias por tu compra en {} · {}", store.name, order.order_number);
    if let Err(err) = enqueue_and_send(state, store, "customer_confirmation", &order.customer.email, &subject, &html, Some(&order.id)).await {
        eprintln!("[email] no se pudo registrar confirmación al cliente: {err}");
    }
    Ok(())
}

pub async fn send_shipping_notification(state: &AppState, store: &Store, order: &Order) -> AppResult<()> {
    let html = shipping_notification_html(store, order);
    let subject = format!("Tu pedido {} va en camino · {}", order.order_number, store.name);
    if let Err(err) = enqueue_and_send(state, store, "shipping_update", &order.customer.email, &subject, &html, Some(&order.id)).await {
        eprintln!("[email] no se pudo registrar aviso de envío: {err}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formato_mxn_con_miles_y_centavos() {
        assert_eq!(format_mxn(0), "$0.00");
        assert_eq!(format_mxn(189900), "$1,899.00");
        assert_eq!(format_mxn(123456789), "$1,234,567.89");
        assert_eq!(format_mxn(-500), "-$5.00");
    }

    #[test]
    fn escapa_html_de_usuario() {
        let escaped = escape_html("<script>alert('x')</script> & \"hola\"");
        assert!(!escaped.contains('<'));
        assert!(escaped.contains("&lt;script&gt;"));
        assert!(escaped.contains("&#39;"));
        assert!(escaped.contains("&quot;"));
        assert!(escaped.contains("&amp;"));
    }
}
