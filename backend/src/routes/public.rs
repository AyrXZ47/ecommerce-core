use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine;
use futures::TryStreamExt;
use mongodb::bson::{doc, Regex};
use serde::{Deserialize, Serialize};

use crate::auth::{client_key, constant_time_eq, normalize_email, TenantStore};
use crate::db;
use crate::error::{db_error, AppError, AppResult};
use crate::models::{
    CheckoutInput, CheckoutResponse, Discount, MediaDoc, NewsletterSubscriber, Product, PublicOrder,
    StorePublic,
};
use crate::services::orders;
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct ListProductsQuery {
    pub category: Option<String>,
    pub q: Option<String>,
    pub featured: Option<bool>,
    pub sort: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ListResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
}

#[derive(Debug, Deserialize)]
pub struct DiscountValidateInput {
    pub code: String,
    pub subtotal_cents: i64,
}

#[derive(Debug, Serialize)]
pub struct DiscountValidateResponse {
    pub valid: bool,
    pub code: String,
    pub discount_cents: i64,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PaySandboxInput {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct OrderQuery {
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TrackInput {
    pub order_number: String,
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct NewsletterInput {
    pub email: String,
}

pub async fn health(State(state): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    state
        .db
        .run_command(doc! { "ping": 1 })
        .await
        .map_err(db_error)?;
    Ok(Json(serde_json::json!({ "ok": true, "db": "ok" })))
}

pub async fn get_store(TenantStore(store): TenantStore) -> Json<StorePublic> {
    Json(StorePublic::from(&store))
}

pub async fn list_categories(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
) -> AppResult<Json<ListResponse<crate::models::Category>>> {
    let mut items: Vec<crate::models::Category> = state
        .db
        .collection::<crate::models::Category>(db::CATEGORIES)
        .find(doc! { "store_id": &store.id, "active": true })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    items.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.name.cmp(&b.name)));
    let total = items.len() as i64;
    Ok(Json(ListResponse { items, total }))
}

fn escape_regex(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        if matches!(ch, '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub async fn list_products(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    Query(query): Query<ListProductsQuery>,
) -> AppResult<Json<ListResponse<Product>>> {
    let mut filter = doc! { "store_id": &store.id, "status": "active" };
    if let Some(slug) = query.category.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let category = state
            .db
            .collection::<crate::models::Category>(db::CATEGORIES)
            .find_one(doc! { "store_id": &store.id, "slug": slug, "active": true })
            .await
            .map_err(db_error)?;
        let Some(category) = category else {
            return Ok(Json(ListResponse { items: vec![], total: 0 }));
        };
        filter.insert("category_id", category.id);
    }
    if let Some(q) = query.q.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let pattern = escape_regex(q);
        let regex = Regex {
            pattern,
            options: "i".to_string(),
        };
        filter.insert(
            "$or",
            mongodb::bson::bson!([
                { "name": regex.clone() },
                { "description": regex.clone() },
                { "tags": regex.clone() },
                { "story": regex }
            ]),
        );
    }
    if query.featured == Some(true) {
        filter.insert("featured", true);
    }

    let mut items: Vec<Product> = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find(filter)
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    let sort = query.sort.as_deref().unwrap_or("featured");
    items.sort_by(|a, b| match sort {
        "newest" => b
            .published_at
            .cmp(&a.published_at)
            .then_with(|| b.created_at.cmp(&a.created_at)),
        "price_asc" => a.price_cents.cmp(&b.price_cents),
        "price_desc" => b.price_cents.cmp(&a.price_cents),
        "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        _ => b
            .featured
            .cmp(&a.featured)
            .then_with(|| b.created_at.cmp(&a.created_at)),
    });
    let total = items.len() as i64;
    let offset = query.offset.unwrap_or(0).max(0) as usize;
    let limit = query.limit.unwrap_or(24).clamp(1, 100) as usize;
    let paged: Vec<Product> = items.into_iter().skip(offset).take(limit).collect();
    Ok(Json(ListResponse { items: paged, total }))
}

pub async fn get_product(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    Path(slug): Path<String>,
) -> AppResult<Json<Product>> {
    let product = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "store_id": &store.id, "slug": &slug, "status": "active" })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(product))
}

pub async fn validate_discount(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Json(input): Json<DiscountValidateInput>,
) -> AppResult<Json<DiscountValidateResponse>> {
    let key = format!("discount:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 60, 60) {
        return Err(AppError::TooManyRequests);
    }
    let code = input.code.trim().to_uppercase();
    if input.subtotal_cents < 0 {
        return Err(AppError::InvalidData("Subtotal inválido.".to_string()));
    }
    let discount = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .find_one(doc! { "store_id": &store.id, "code": &code })
        .await
        .map_err(db_error)?;
    let Some(discount) = discount else {
        return Ok(Json(DiscountValidateResponse {
            valid: false,
            code,
            discount_cents: 0,
            message: Some("El código de descuento no es válido.".to_string()),
        }));
    };
    match orders::compute_discount(&discount, input.subtotal_cents) {
        Ok(discount_cents) => Ok(Json(DiscountValidateResponse {
            valid: true,
            code: discount.code,
            discount_cents,
            message: None,
        })),
        Err(err) => Ok(Json(DiscountValidateResponse {
            valid: false,
            code: discount.code,
            discount_cents: 0,
            message: Some(err.message()),
        })),
    }
}

pub async fn checkout(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Json(input): Json<CheckoutInput>,
) -> AppResult<Json<CheckoutResponse>> {
    let key = format!("checkout:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 20, 600) {
        return Err(AppError::TooManyRequests);
    }
    let response = orders::create_order(&state, &store, input).await?;
    Ok(Json(response))
}

pub async fn pay_sandbox(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Path(order_number): Path<String>,
    Json(input): Json<PaySandboxInput>,
) -> AppResult<Json<serde_json::Value>> {
    let key = format!("pay:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 40, 600) {
        return Err(AppError::TooManyRequests);
    }
    let order = orders::load_order_by_number_for_store(&state, &store.id, &order_number)
        .await?
        .ok_or(AppError::NotFound)?;
    if input.token.trim().is_empty() || !constant_time_eq(input.token.trim(), &order.order_token) {
        return Err(AppError::Unauthorized);
    }
    if order.payment.provider != "sandbox" {
        return Err(AppError::InvalidData(
            "Este pedido no usa el modo de pago de pruebas.".to_string(),
        ));
    }
    if order.status == orders::PAID {
        return Ok(Json(serde_json::json!({ "status": "paid", "order_number": order.order_number })));
    }
    if order.status != orders::PENDING_PAYMENT {
        return Err(AppError::Conflict(
            "Este pedido ya no se puede pagar.".to_string(),
        ));
    }
    let paid = orders::mark_order_paid(&state, &order.id, None, None).await?;
    Ok(Json(serde_json::json!({ "status": "paid", "order_number": paid.order_number })))
}

pub async fn get_public_order(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Path(order_number): Path<String>,
    Query(query): Query<OrderQuery>,
) -> AppResult<Json<PublicOrder>> {
    let key = format!("order:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 60, 60) {
        return Err(AppError::TooManyRequests);
    }
    let order = orders::load_order_by_number_for_store(&state, &store.id, &order_number)
        .await?
        .ok_or(AppError::NotFound)?;
    let token = query.token.unwrap_or_default();
    if token.is_empty() || !constant_time_eq(token.trim(), &order.order_token) {
        return Err(AppError::NotFound);
    }
    Ok(Json(PublicOrder::from(&order)))
}

pub async fn track_order(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Json(input): Json<TrackInput>,
) -> AppResult<Json<PublicOrder>> {
    let key = format!("track:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 30, 600) {
        return Err(AppError::TooManyRequests);
    }
    let email = normalize_email(&input.email)?;
    let order = orders::load_order_by_number_for_store(&state, &store.id, input.order_number.trim())
        .await?
        .ok_or(AppError::NotFound)?;
    if order.customer.email != email {
        return Err(AppError::NotFound);
    }
    Ok(Json(PublicOrder::from(&order)))
}

pub async fn newsletter(
    State(state): State<AppState>,
    TenantStore(store): TenantStore,
    headers: HeaderMap,
    Json(input): Json<NewsletterInput>,
) -> AppResult<Json<serde_json::Value>> {
    let key = format!("newsletter:{}:{}", store.id, client_key(&headers));
    if !state.action_limiter.allow(&key, 20, 600) {
        return Err(AppError::TooManyRequests);
    }
    let email = normalize_email(&input.email)?;
    let subscriber = NewsletterSubscriber {
        id: db::new_id(),
        store_id: store.id.clone(),
        email: email.clone(),
        created_at: db::now_iso(),
    };
    let result = state
        .db
        .collection::<NewsletterSubscriber>(db::NEWSLETTER)
        .insert_one(&subscriber)
        .await;
    if let Err(err) = result {
        if db::exists(&state.db, db::NEWSLETTER, doc! { "store_id": &store.id, "email": &email }).await? {
            return Ok(Json(serde_json::json!({ "ok": true })));
        }
        return Err(db_error(err));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}


pub async fn get_media(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Response> {
    let media = state
        .db
        .collection::<MediaDoc>(db::MEDIA)
        .find_one(doc! { "id": &id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(media.data_b64.as_bytes())
        .map_err(|_| AppError::NotFound)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        media
            .content_type
            .parse()
            .unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    Ok((StatusCode::OK, headers, bytes).into_response())
}

