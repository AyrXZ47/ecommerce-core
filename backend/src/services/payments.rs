use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::{AppError, AppResult};
use crate::models::{Order, Store};
use crate::Config;

type HmacSha256 = Hmac<Sha256>;

pub struct StripeSession {
    pub id: String,
    pub url: String,
}

pub fn active_provider(config: &Config) -> AppResult<String> {
    match config.payment_provider.as_str() {
        "sandbox" => Ok("sandbox".to_string()),
        "stripe" => {
            if config.stripe_secret_key.trim().is_empty() {
                return Err(AppError::Provider(
                    "Stripe no está configurado: falta STRIPE_SECRET_KEY.".to_string(),
                ));
            }
            Ok("stripe".to_string())
        }
        other => Err(AppError::Provider(format!(
            "Proveedor de pagos no soportado: {other}"
        ))),
    }
}

/// Verifica `Stripe-Signature: t=...,v1=...` (HMAC-SHA256 sobre `{t}.{payload}`).
pub fn verify_stripe_signature(
    payload: &[u8],
    signature_header: &str,
    secret: &str,
    now_unix: i64,
    tolerance_secs: i64,
) -> bool {
    if secret.trim().is_empty() || signature_header.trim().is_empty() {
        return false;
    }
    let mut timestamp: Option<i64> = None;
    let mut signatures: Vec<String> = Vec::new();
    for part in signature_header.split(',') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        match key.trim() {
            "t" => timestamp = value.trim().parse::<i64>().ok(),
            "v1" => signatures.push(value.trim().to_string()),
            _ => {}
        }
    }
    let Some(t) = timestamp else { return false };
    if t.abs_diff(now_unix) > tolerance_secs as u64 {
        return false;
    }
    if signatures.is_empty() {
        return false;
    }
    let mut mac = match HmacSha256::new_from_slice(secret.as_bytes()) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(t.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);
    for sig in signatures {
        let Ok(decoded) = hex::decode(&sig) else {
            continue;
        };
        if mac.clone().verify_slice(&decoded).is_ok() {
            return true;
        }
    }
    false
}

/// Crea una sesión de Stripe Checkout en MXN. El total ya viene calculado
/// (productos, envío y descuento) y se cobra como una línea del pedido para
/// que el monto coincida exactamente con el recibo de la tienda.
pub async fn create_stripe_checkout(
    config: &Config,
    store: &Store,
    order: &Order,
) -> AppResult<StripeSession> {
    if config.stripe_secret_key.trim().is_empty() {
        return Err(AppError::Provider(
            "Stripe no está configurado: falta STRIPE_SECRET_KEY.".to_string(),
        ));
    }
    let success_url = format!(
        "{}/checkout/exito?session_id={{CHECKOUT_SESSION_ID}}&order={}&token={}",
        config.storefront_base_url, order.order_number, order.order_token
    );
    let cancel_url = format!(
        "{}/carrito?pago=cancelado&order={}",
        config.storefront_base_url, order.order_number
    );
    let product_name = format!("Pedido {} · {}", order.order_number, store.name);
    let expires_minutes = config.order_reservation_minutes.clamp(30, 1440);
    let expires_at = (chrono::Utc::now() + chrono::Duration::minutes(expires_minutes)).timestamp();
    let mut params: Vec<(String, String)> = vec![
        ("client_reference_id".into(), order.id.clone()),
        ("expires_at".into(), expires_at.to_string()),
        ("mode".into(), "payment".into()),
        ("success_url".into(), success_url),
        ("cancel_url".into(), cancel_url),
        ("customer_email".into(), order.customer.email.clone()),
        ("locale".into(), "es".into()),
        ("metadata[order_id]".into(), order.id.clone()),
        ("metadata[order_number]".into(), order.order_number.clone()),
        (
            "line_items[0][price_data][currency]".into(),
            config.stripe_currency.clone(),
        ),
        (
            "line_items[0][price_data][product_data][name]".into(),
            product_name,
        ),
        (
            "line_items[0][price_data][product_data][description]".into(),
            format!(
                "{} · Envío {} · IVA incluido",
                store.name, order.shipping_method.name
            ),
        ),
        (
            "line_items[0][price_data][unit_amount]".into(),
            order.total_cents.to_string(),
        ),
        ("line_items[0][quantity]".into(), "1".into()),
        ("payment_method_types[0]".into(), "card".into()),
    ];
    // Opcional: permitir otros métodos configurados por entorno (oxxo, spei...).
    if let Ok(extra) = std::env::var("STRIPE_PAYMENT_METHODS") {
        for (idx, method) in extra
            .split(',')
            .map(|m| m.trim().to_lowercase())
            .filter(|m| !m.is_empty() && m != "card")
            .enumerate()
        {
            params.push((format!("payment_method_types[{}]", idx + 1), method));
        }
    }
    let client = reqwest::Client::new();
    let response = client
        .post("https://api.stripe.com/v1/checkout/sessions")
        .basic_auth(&config.stripe_secret_key, None::<&str>)
        .form(&params)
        .send()
        .await
        .map_err(|e| AppError::Provider(format!("Stripe no respondió: {e}")))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| AppError::Provider(e.to_string()))?;
    if !status.is_success() {
        let trimmed: String = body.chars().take(400).collect();
        return Err(AppError::Provider(format!(
            "Stripe rechazó la sesión ({status}): {trimmed}"
        )));
    }
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| AppError::Provider(format!("Respuesta inválida de Stripe: {e}")))?;
    let id = value
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Provider("Stripe no devolvió id de sesión.".to_string()))?
        .to_string();
    let url = value
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Provider("Stripe no devolvió URL de pago.".to_string()))?
        .to_string();
    Ok(StripeSession { id, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(payload: &[u8], timestamp: i64, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(timestamp.to_string().as_bytes());
        mac.update(b".");
        mac.update(payload);
        hex::encode(mac.finalize().into_bytes())
    }

    #[test]
    fn firma_valida_y_rechaza_manipulacion() {
        let payload = br#"{"id":"evt_1","type":"checkout.session.completed"}"#;
        let ts = 1_800_000_000i64;
        let sig = sign(payload, ts, "whsec_test");
        let header = format!("t={ts},v1={sig}");
        assert!(verify_stripe_signature(payload, &header, "whsec_test", ts + 10, 300));
        assert!(!verify_stripe_signature(payload, &header, "whsec_otro", ts + 10, 300));
        assert!(!verify_stripe_signature(payload, &header, "whsec_test", ts + 301, 300));
        let mut bad = header.clone();
        bad.push_str(",v1=deadbeef");
        assert!(verify_stripe_signature(payload, &bad, "whsec_test", ts + 10, 300));
        assert!(!verify_stripe_signature(b"{}", &header, "whsec_test", ts + 10, 300));
        assert!(!verify_stripe_signature(payload, "v1=abc", "whsec_test", ts + 10, 300));
        assert!(!verify_stripe_signature(payload, &header, "", ts + 10, 300));
    }

    #[test]
    fn multiples_v1_uno_valido() {
        let payload = b"p";
        let ts = 1000i64;
        let good = sign(payload, ts, "sec");
        let header = format!("t={ts},v1=00ff,v1={good}");
        assert!(verify_stripe_signature(payload, &header, "sec", ts, 300));
    }
}
