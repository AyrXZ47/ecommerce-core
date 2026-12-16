use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use mongodb::bson::doc;

use crate::db;
use crate::error::{db_error, AppError, AppResult};
use crate::models::Order;
use crate::services::orders;
use crate::services::payments;
use crate::AppState;

async fn resolve_order_id(
    state: &AppState,
    object: &serde_json::Value,
    session_id: Option<&str>,
) -> AppResult<Option<String>> {
    if let Some(id) = object
        .get("metadata")
        .and_then(|m| m.get("order_id"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return Ok(Some(id.to_string()));
    }
    if let Some(session_id) = session_id {
        let found = state
            .db
            .collection::<Order>(db::ORDERS)
            .find_one(doc! { "payment.stripe_session_id": session_id })
            .await
            .map_err(db_error)?;
        return Ok(found.map(|o| o.id));
    }
    Ok(None)
}

pub async fn stripe_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<serde_json::Value>> {
    if state.config.stripe_webhook_secret.trim().is_empty() {
        return Err(AppError::Provider(
            "Webhook de Stripe no configurado (falta STRIPE_WEBHOOK_SECRET).".to_string(),
        ));
    }
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let now = chrono::Utc::now().timestamp();
    if !payments::verify_stripe_signature(
        &body,
        signature,
        &state.config.stripe_webhook_secret,
        now,
        300,
    ) {
        return Err(AppError::InvalidData("Firma de Stripe inválida.".to_string()));
    }
    let event: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| AppError::InvalidData("Evento de Stripe inválido.".to_string()))?;
    let event_type = event.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let object = event
        .get("data")
        .and_then(|d| d.get("object"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let session_id = object.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
    let payment_intent = object
        .get("payment_intent")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    match event_type {
        "checkout.session.completed" => {
            let paid = object
                .get("payment_status")
                .and_then(|v| v.as_str())
                .map(|s| s == "paid")
                .unwrap_or(false);
            if paid {
                if let Some(order_id) = resolve_order_id(&state, &object, session_id.as_deref()).await? {
                    match orders::mark_order_paid(
                        &state,
                        &order_id,
                        session_id.as_deref(),
                        payment_intent.as_deref(),
                    )
                    .await
                    {
                        Ok(_) => {}
                        Err(AppError::Conflict(_)) => {
                            orders::mark_late_payment(
                                &state,
                                &order_id,
                                session_id.as_deref(),
                                payment_intent.as_deref(),
                            )
                            .await?;
                        }
                        Err(err) => return Err(err),
                    }
                }
            }
        }
        "checkout.session.async_payment_succeeded" => {
            if let Some(order_id) = resolve_order_id(&state, &object, session_id.as_deref()).await? {
                match orders::mark_order_paid(
                    &state,
                    &order_id,
                    session_id.as_deref(),
                    payment_intent.as_deref(),
                )
                .await
                {
                    Ok(_) => {}
                    Err(AppError::Conflict(_)) => {
                        orders::mark_late_payment(
                            &state,
                            &order_id,
                            session_id.as_deref(),
                            payment_intent.as_deref(),
                        )
                        .await?;
                    }
                    Err(err) => return Err(err),
                }
            }
        }
        "checkout.session.async_payment_failed" => {
            if let Some(order_id) = resolve_order_id(&state, &object, session_id.as_deref()).await? {
                if let Some(order) = state
                    .db
                    .collection::<Order>(db::ORDERS)
                    .find_one(doc! { "id": &order_id })
                    .await
                    .map_err(db_error)?
                {
                    if order.status == orders::PENDING_PAYMENT {
                        orders::cancel_order(&state, &order, Some("failed"), &[orders::PENDING_PAYMENT])
                            .await?;
                    }
                }
            }
        }
        "checkout.session.expired" => {
            if let Some(order_id) = resolve_order_id(&state, &object, session_id.as_deref()).await? {
                orders::expire_pending_order(&state, &order_id).await?;
            }
        }
        other => {
            eprintln!("[stripe] evento ignorado: {other}");
        }
    }
    Ok(Json(serde_json::json!({ "received": true })))
}
