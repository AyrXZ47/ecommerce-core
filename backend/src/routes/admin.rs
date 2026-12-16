use std::collections::{HashMap, HashSet};

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::Engine;
use futures::TryStreamExt;
use mongodb::bson::doc;
use mongodb::options::ReturnDocument;
use serde::Deserialize;

use crate::auth::{self, AdminSession};
use crate::db;
use crate::error::{db_error, AppError, AppResult};
use crate::models::*;
use crate::models::MediaDoc;
use crate::routes::public::ListResponse;
use crate::services::{email, orders, social};
use crate::AppState;

const MAX_MEDIA_BYTES: usize = 5 * 1024 * 1024;
const LOW_STOCK_THRESHOLD: i64 = 1;

#[derive(Debug, Deserialize)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct AdminListQuery {
    pub q: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LimitQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct OrderPatchInput {
    pub status: Option<String>,
    pub admin_note: Option<String>,
    pub fulfillment: Option<FulfillmentPatch>,
}

#[derive(Debug, Deserialize)]
pub struct FulfillmentPatch {
    pub carrier: Option<String>,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub tracking_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SettingsInput {
    pub name: Option<String>,
    pub tagline: Option<String>,
    pub description: Option<String>,
    pub logo_url: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub whatsapp: Option<String>,
    pub address: Option<String>,
    pub announcement: Option<String>,
    pub tax_included: Option<bool>,
    pub tax_rate: Option<f64>,
    pub shipping_methods: Option<Vec<ShippingMethod>>,
    pub social_links: Option<SocialLinks>,
    pub policies: Option<Policies>,
    pub social_settings: Option<SocialSettings>,
}

#[derive(Debug, Deserialize)]
pub struct MediaUploadInput {
    pub filename: String,
    pub content_type: String,
    pub data_base64: String,
}

async fn load_store(state: &AppState, store_id: &str) -> AppResult<Store> {
    state
        .db
        .collection::<Store>(db::STORES)
        .find_one(doc! { "id": store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)
}

fn clean_opt(value: Option<&String>) -> Option<String> {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn clean_limited(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(max).collect())
    }
}

// ---------- Auth ----------

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> AppResult<Response> {
    let email = auth::normalize_email(&input.email)?;
    let ip_key = format!("login:{}", auth::client_key(&headers));
    if !state.action_limiter.allow(&ip_key, 30, 300) {
        return Err(AppError::TooManyRequests);
    }
    if state.login_limiter.is_blocked(&email) {
        return Err(AppError::TooManyRequests);
    }
    let admin = state
        .db
        .collection::<Admin>(db::ADMINS)
        .find_one(doc! { "email": &email, "active": true })
        .await
        .map_err(db_error)?;
    let Some(admin) = admin else {
        state.login_limiter.record_failure(&email);
        return Err(AppError::Unauthorized);
    };
    if !auth::verify_password(&input.password, &admin.password_hash) {
        state.login_limiter.record_failure(&email);
        return Err(AppError::Unauthorized);
    }
    state.login_limiter.clear(&email);
    let token = auth::create_session(&state.db, &state.config, &admin).await?;
    let store = load_store(&state, &admin.store_id).await?;
    let cookie = auth::cookie_session(
        &token,
        state.config.session_max_age_secs(),
        state.config.secure_cookies(),
    );
    let body = serde_json::json!({
        "admin": AdminView::from(&admin),
        "store": store,
    });
    let mut response = Json(body).into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    Ok(response)
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    if let Some(token) = auth::cookie_value(&headers, auth::COOKIE_NAME) {
        let _ = state
            .db
            .collection::<Session>(db::SESSIONS)
            .delete_one(doc! { "token": &token })
            .await;
    }
    let mut response = Json(serde_json::json!({ "ok": true })).into_response();
    if let Ok(value) = HeaderValue::from_str(&auth::clear_cookie(state.config.secure_cookies())) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

pub async fn me(
    State(state): State<AppState>,
    session: AdminSession,
) -> AppResult<Json<serde_json::Value>> {
    let store = load_store(&state, &session.store_id).await?;
    let admin = AdminView {
        id: session.admin_id,
        email: session.email,
        name: session.name,
        role: session.role,
    };
    Ok(Json(serde_json::json!({ "admin": admin, "store": store })))
}

pub async fn change_password(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<ChangePasswordInput>,
) -> AppResult<Json<serde_json::Value>> {
    let admin = state
        .db
        .collection::<Admin>(db::ADMINS)
        .find_one(doc! { "id": &session.admin_id, "store_id": &session.store_id, "active": true })
        .await
        .map_err(db_error)?
        .ok_or(AppError::Unauthorized)?;
    if !auth::verify_password(&input.current_password, &admin.password_hash) {
        return Err(AppError::InvalidData(
            "La contraseña actual no es correcta.".to_string(),
        ));
    }
    auth::validate_password(&input.new_password)?;
    if input.current_password == input.new_password {
        return Err(AppError::InvalidData(
            "La contraseña nueva debe ser diferente a la actual.".to_string(),
        ));
    }
    let hash = auth::hash_password(&input.new_password)?;
    state
        .db
        .collection::<Admin>(db::ADMINS)
        .update_one(
            doc! { "id": &session.admin_id, "store_id": &session.store_id },
            doc! { "$set": { "password_hash": hash } },
        )
        .await
        .map_err(db_error)?;
    // Invalida cualquier otra sesión viva del admin; conserva la actual.
    state
        .db
        .collection::<Session>(db::SESSIONS)
        .delete_many(doc! { "admin_id": &session.admin_id, "id": { "$ne": &session.session_id } })
        .await
        .map_err(db_error)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------- Dashboard ----------

pub async fn dashboard(
    State(state): State<AppState>,
    session: AdminSession,
) -> AppResult<Json<Dashboard>> {
    orders::expire_stale_orders(&state, &session.store_id).await?;
    let all_orders: Vec<Order> = state
        .db
        .collection::<Order>(db::ORDERS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    let products: Vec<Product> = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;

    let revenue_status = |status: &str| matches!(status, orders::PAID | orders::PROCESSING | orders::SHIPPED | orders::DELIVERED);
    let mut revenue_paid_cents = 0i64;
    let mut paid_orders_count = 0i64;
    let mut pending_orders_count = 0i64;
    let mut top_map: HashMap<String, (i64, i64)> = HashMap::new();
    let mut daily_map: HashMap<String, (i64, i64)> = HashMap::new();
    for order in &all_orders {
        if order.status == orders::PENDING_PAYMENT {
            pending_orders_count += 1;
        }
        if revenue_status(&order.status) {
            revenue_paid_cents += order.total_cents;
            paid_orders_count += 1;
            let date = order
                .paid_at
                .as_deref()
                .or(Some(order.created_at.as_str()))
                .unwrap_or("")
                .chars()
                .take(10)
                .collect::<String>();
            let entry = daily_map.entry(date).or_insert((0, 0));
            entry.0 += order.total_cents;
            entry.1 += 1;
            for item in &order.items {
                let entry = top_map.entry(item.name.clone()).or_insert((0, 0));
                entry.0 += item.quantity;
                entry.1 += item.line_total_cents;
            }
        }
    }
    let mut recent = all_orders.clone();
    recent.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let recent_orders: Vec<serde_json::Value> = recent
        .iter()
        .take(5)
        .map(|o| {
            serde_json::json!({
                "id": o.id,
                "order_number": o.order_number,
                "status": o.status,
                "total_cents": o.total_cents,
                "customer": { "name": o.customer.name, "email": o.customer.email },
                "created_at": o.created_at,
            })
        })
        .collect();
    let mut top_products: Vec<TopProduct> = top_map
        .into_iter()
        .map(|(name, (quantity, revenue_cents))| TopProduct {
            name,
            quantity,
            revenue_cents,
        })
        .collect();
    top_products.sort_by(|a, b| b.quantity.cmp(&a.quantity).then_with(|| b.revenue_cents.cmp(&a.revenue_cents)));
    top_products.truncate(5);

    let today = chrono::Utc::now().date_naive();
    let mut daily_sales = Vec::new();
    for i in (0..14).rev() {
        let date = (today - chrono::Duration::days(i)).format("%Y-%m-%d").to_string();
        let (revenue_cents, count) = daily_map.get(&date).copied().unwrap_or((0, 0));
        daily_sales.push(DailySale {
            date,
            revenue_cents,
            orders: count,
        });
    }

    let active_products = products.iter().filter(|p| p.status == "active").count() as i64;
    let low_stock_products = products
        .iter()
        .filter(|p| p.status == "active")
        .filter(|p| {
            p.stock <= LOW_STOCK_THRESHOLD
                || p.variants.iter().any(|v| v.stock <= LOW_STOCK_THRESHOLD)
        })
        .count() as i64;

    Ok(Json(Dashboard {
        revenue_paid_cents,
        orders_count: all_orders.len() as i64,
        paid_orders_count,
        pending_orders_count,
        active_products,
        low_stock_products,
        recent_orders,
        top_products,
        daily_sales,
    }))
}

// ---------- Productos ----------

async fn validate_category(
    state: &AppState,
    store_id: &str,
    category_id: Option<&str>,
) -> AppResult<Option<(String, String, String)>> {
    let Some(id) = category_id.map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let category = state
        .db
        .collection::<Category>(db::CATEGORIES)
        .find_one(doc! { "id": id, "store_id": store_id })
        .await
        .map_err(db_error)?
        .ok_or_else(|| AppError::InvalidData("La categoría seleccionada no existe.".to_string()))?;
    Ok(Some((category.id, category.name, category.slug)))
}

async fn build_product(
    state: &AppState,
    store_id: &str,
    input: ProductInput,
    existing: Option<&Product>,
) -> AppResult<Product> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 160 {
        return Err(AppError::InvalidData("El nombre del producto es obligatorio (máximo 160 caracteres).".to_string()));
    }
    if input.price_cents <= 0 || input.price_cents > 100_000_000 {
        return Err(AppError::InvalidData("El precio debe ser mayor a cero.".to_string()));
    }
    if let Some(compare) = input.compare_at_price_cents {
        if compare <= 0 || compare < input.price_cents {
            return Err(AppError::InvalidData(
                "El precio comparativo debe ser mayor o igual al precio.".to_string(),
            ));
        }
    }
    if input.status != "draft" && input.status != "active" && input.status != "archived" {
        return Err(AppError::InvalidData("Estado de producto inválido.".to_string()));
    }
    let slug_source = input
        .slug
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(&name);
    let slug = normalize_slug(slug_source);
    let duplicate = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! {
            "store_id": store_id,
            "slug": &slug,
            "id": { "$ne": existing.map(|p| p.id.clone()).unwrap_or_default() }
        })
        .await
        .map_err(db_error)?;
    if duplicate.is_some() {
        return Err(AppError::Conflict(
            "Ya existe un producto con ese slug. Cambia el slug o el nombre.".to_string(),
        ));
    }

    let mut variants: Vec<Variant> = Vec::new();
    let mut seen_variant_ids = HashSet::new();
    for raw in input.variants {
        let vname = raw.name.trim().to_string();
        if vname.is_empty() {
            return Err(AppError::InvalidData("Cada variante necesita un nombre.".to_string()));
        }
        if raw.stock < 0 || raw.stock > 1_000_000 {
            return Err(AppError::InvalidData("El stock de una variante no es válido.".to_string()));
        }
        if let Some(price) = raw.price_cents {
            if price <= 0 || price > 100_000_000 {
                return Err(AppError::InvalidData("El precio de una variante debe ser mayor a cero y razonable.".to_string()));
            }
        }
        let mut vid = normalize_slug(if raw.id.trim().is_empty() { &vname } else { &raw.id });
        if !seen_variant_ids.insert(vid.clone()) {
            let mut n = 2;
            while !seen_variant_ids.insert(format!("{vid}-{n}")) {
                n += 1;
            }
            vid = format!("{vid}-{n}");
        }
        variants.push(Variant {
            id: vid,
            name: vname,
            sku: raw
                .sku
                .as_deref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            price_cents: raw.price_cents,
            stock: raw.stock,
        });
    }
    let stock = if variants.is_empty() {
        if input.stock < 0 || input.stock > 1_000_000 {
            return Err(AppError::InvalidData("El stock no es válido.".to_string()));
        }
        input.stock
    } else {
        variants.iter().map(|v| v.stock).sum()
    };
    let category = validate_category(state, store_id, input.category_id.as_deref()).await?;
    let images: Vec<String> = input
        .images
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(12)
        .collect();
    let tags: Vec<String> = input
        .tags
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .take(20)
        .collect();
    let now = db::now_iso();
    let active = input.status == "active";
    let (id, created_at, published_at) = if let Some(prev) = existing {
        let published = if active && prev.published_at.is_none() {
            Some(now.clone())
        } else {
            prev.published_at.clone()
        };
        (prev.id.clone(), prev.created_at.clone(), published)
    } else {
        (
            db::new_id(),
            now.clone(),
            if active { Some(now.clone()) } else { None },
        )
    };
    Ok(Product {
        id,
        store_id: store_id.to_string(),
        name,
        slug,
        description: input.description.trim().to_string(),
        story: input
            .story
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        price_cents: input.price_cents,
        compare_at_price_cents: input.compare_at_price_cents,
        sku: input
            .sku
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        stock,
        category_id: category.as_ref().map(|c| c.0.clone()),
        category_name: category.as_ref().map(|c| c.1.clone()),
        category_slug: category.as_ref().map(|c| c.2.clone()),
        images,
        tags,
        featured: input.featured,
        status: input.status,
        variants,
        created_at,
        updated_at: now,
        published_at,
    })
}

pub async fn list_products(
    State(state): State<AppState>,
    session: AdminSession,
    Query(query): Query<AdminListQuery>,
) -> AppResult<Json<ListResponse<Product>>> {
    let mut items: Vec<Product> = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    if let Some(status) = query.status.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        items.retain(|p| p.status == status);
    }
    if let Some(q) = query.q.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        items.retain(|p| {
            p.name.to_lowercase().contains(&q)
                || p.slug.to_lowercase().contains(&q)
                || p.sku.as_deref().unwrap_or("").to_lowercase().contains(&q)
        });
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.name.cmp(&b.name)));
    let total = items.len() as i64;
    Ok(Json(ListResponse { items, total }))
}

pub async fn get_product(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<Product>> {
    let product = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(product))
}

async fn store_for(state: &AppState, session: &AdminSession) -> AppResult<Store> {
    load_store(state, &session.store_id).await
}

async fn maybe_auto_share(state: &AppState, store: &Store, product: &Product, previous_status: Option<&str>) {
    if product.status == "active" && previous_status != Some("active") && store.social_settings.auto_share_on_publish {
        if let Err(err) = social::share_product(state, store, product).await {
            eprintln!("[social] no se pudo compartir {}: {err}", product.slug);
        }
    }
}

pub async fn create_product(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<ProductInput>,
) -> AppResult<(StatusCode, Json<Product>)> {
    let product = build_product(&state, &session.store_id, input, None).await?;
    state
        .db
        .collection::<Product>(db::PRODUCTS)
        .insert_one(&product)
        .await
        .map_err(db_error)?;
    let store = store_for(&state, &session).await?;
    maybe_auto_share(&state, &store, &product, None).await;
    Ok((StatusCode::CREATED, Json(product)))
}

pub async fn update_product(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
    Json(input): Json<ProductInput>,
) -> AppResult<Json<Product>> {
    let existing = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let product = build_product(&state, &session.store_id, input, Some(&existing)).await?;
    let result = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .replace_one(
            doc! { "id": &id, "store_id": &session.store_id, "stock": existing.stock },
            &product,
        )
        .await
        .map_err(db_error)?;
    if result.matched_count == 0 {
        return Err(AppError::Conflict(
            "El producto cambió mientras lo editabas (por ejemplo, una venta ajustó el stock). Recarga e intenta de nuevo.".to_string(),
        ));
    }
    let store = store_for(&state, &session).await?;
    maybe_auto_share(&state, &store, &product, Some(&existing.status)).await;
    Ok(Json(product))
}

pub async fn delete_product(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let result = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .update_one(
            doc! { "id": &id, "store_id": &session.store_id },
            doc! { "$set": { "status": "archived", "updated_at": db::now_iso() } },
        )
        .await
        .map_err(db_error)?;
    if result.matched_count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn publish_product(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let product = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let now = db::now_iso();
    let published_at = product.published_at.clone().unwrap_or_else(|| now.clone());
    let mut updated = product.clone();
    updated.status = "active".to_string();
    updated.published_at = Some(published_at);
    updated.updated_at = now;
    state
        .db
        .collection::<Product>(db::PRODUCTS)
        .update_one(
            doc! { "id": &id, "store_id": &session.store_id },
            doc! { "$set": {
                "status": "active",
                "published_at": &updated.published_at,
                "updated_at": &updated.updated_at,
            } },
        )
        .await
        .map_err(db_error)?;
    let store = store_for(&state, &session).await?;
    let mut posts = Vec::new();
    if store.social_settings.auto_share_on_publish {
        match social::share_product(&state, &store, &updated).await {
            Ok(p) => posts = p,
            Err(err) => eprintln!("[social] error al compartir: {err}"),
        }
    }
    Ok(Json(serde_json::json!({ "product": updated, "posts": posts })))
}

pub async fn share_product_now(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let product = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let store = store_for(&state, &session).await?;
    let posts = social::share_product(&state, &store, &product).await?;
    Ok(Json(serde_json::json!({ "product": product, "posts": posts })))
}

// ---------- Categorías ----------

pub async fn list_categories(
    State(state): State<AppState>,
    session: AdminSession,
) -> AppResult<Json<ListResponse<Category>>> {
    let mut items: Vec<Category> = state
        .db
        .collection::<Category>(db::CATEGORIES)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    items.sort_by(|a, b| a.position.cmp(&b.position).then_with(|| a.name.cmp(&b.name)));
    let total = items.len() as i64;
    Ok(Json(ListResponse { items, total }))
}

async fn validate_category_slug(
    state: &AppState,
    store_id: &str,
    slug: &str,
    existing_id: Option<&str>,
) -> AppResult<()> {
    let duplicate = state
        .db
        .collection::<Category>(db::CATEGORIES)
        .find_one(doc! {
            "store_id": store_id,
            "slug": slug,
            "id": { "$ne": existing_id.unwrap_or("") }
        })
        .await
        .map_err(db_error)?;
    if duplicate.is_some() {
        return Err(AppError::Conflict("Ya existe una categoría con ese slug.".to_string()));
    }
    Ok(())
}

pub async fn create_category(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<CategoryInput>,
) -> AppResult<(StatusCode, Json<Category>)> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(AppError::InvalidData("El nombre de la categoría es obligatorio.".to_string()));
    }
    let slug = normalize_slug(
        input
            .slug
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(&name),
    );
    validate_category_slug(&state, &session.store_id, &slug, None).await?;
    let now = db::now_iso();
    let category = Category {
        id: db::new_id(),
        store_id: session.store_id.clone(),
        name,
        slug,
        description: input
            .description
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        position: input.position.unwrap_or(0),
        active: input.active.unwrap_or(true),
        created_at: now.clone(),
        updated_at: now,
    };
    state
        .db
        .collection::<Category>(db::CATEGORIES)
        .insert_one(&category)
        .await
        .map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(category)))
}

pub async fn update_category(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<Category>> {
    let existing = state
        .db
        .collection::<Category>(db::CATEGORIES)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let name = input.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(AppError::InvalidData("El nombre de la categoría es obligatorio.".to_string()));
    }
    let slug = normalize_slug(
        input
            .slug
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(&name),
    );
    validate_category_slug(&state, &session.store_id, &slug, Some(&id)).await?;
    let updated = Category {
        id: existing.id.clone(),
        store_id: existing.store_id.clone(),
        name: name.clone(),
        slug: slug.clone(),
        description: input
            .description
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        position: input.position.unwrap_or(existing.position),
        active: input.active.unwrap_or(existing.active),
        created_at: existing.created_at.clone(),
        updated_at: db::now_iso(),
    };
    state
        .db
        .collection::<Category>(db::CATEGORIES)
        .replace_one(doc! { "id": &id, "store_id": &session.store_id }, &updated)
        .await
        .map_err(db_error)?;
    // Mantiene denormalizados nombre/slug de categoría en los productos.
    state
        .db
        .collection::<Product>(db::PRODUCTS)
        .update_many(
            doc! { "store_id": &session.store_id, "category_id": &id },
            doc! { "$set": { "category_name": &name, "category_slug": &slug } },
        )
        .await
        .map_err(db_error)?;
    Ok(Json(updated))
}

pub async fn delete_category(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let used = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .count_documents(doc! { "store_id": &session.store_id, "category_id": &id })
        .await
        .map_err(db_error)?;
    if used > 0 {
        return Err(AppError::Conflict(
            "Hay productos usando esta categoría. Reasígnalos antes de eliminarla.".to_string(),
        ));
    }
    let result = state
        .db
        .collection::<Category>(db::CATEGORIES)
        .delete_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?;
    if result.deleted_count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------- Media ----------

fn detect_image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8 && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return Some("image/gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" || brand == b"mif1" {
            return Some("image/avif");
        }
    }
    None
}

pub async fn upload_media(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<MediaUploadInput>,
) -> AppResult<(StatusCode, Json<serde_json::Value>)> {
    let declared = input.content_type.trim().to_lowercase();
    let allowed = ["image/jpeg", "image/jpg", "image/png", "image/webp", "image/gif", "image/avif"];
    if !allowed.contains(&declared.as_str()) {
        return Err(AppError::InvalidData(
            "Formato no permitido. Sube JPG, PNG, WebP, GIF o AVIF.".to_string(),
        ));
    }
    let raw = input.data_base64.trim();
    let raw = match raw.split_once(",") {
        Some((head, rest)) if head.starts_with("data:") => rest,
        _ => raw,
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.as_bytes())
        .map_err(|_| AppError::InvalidData("La imagen no está en base64 válido.".to_string()))?;
    if bytes.is_empty() {
        return Err(AppError::InvalidData("La imagen está vacía.".to_string()));
    }
    if bytes.len() > MAX_MEDIA_BYTES {
        return Err(AppError::InvalidData("La imagen supera el máximo de 5 MB.".to_string()));
    }
    let detected = detect_image_type(&bytes)
        .ok_or_else(|| AppError::InvalidData("El archivo no parece ser una imagen válida.".to_string()))?;
    let filename = input
        .filename
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect::<String>();
    let media = MediaDoc {
        id: db::new_id(),
        store_id: session.store_id.clone(),
        filename: if filename.is_empty() { "imagen".to_string() } else { filename },
        content_type: detected.to_string(),
        size: bytes.len() as i64,
        data_b64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        created_at: db::now_iso(),
    };
    let id = media.id.clone();
    let url = format!("/media/{id}");
    state
        .db
        .collection::<MediaDoc>(db::MEDIA)
        .insert_one(&media)
        .await
        .map_err(db_error)?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "id": media.id,
            "url": url,
            "filename": media.filename,
            "content_type": media.content_type,
            "size": media.size,
        })),
    ))
}

// ---------- Pedidos ----------

pub async fn list_orders(
    State(state): State<AppState>,
    session: AdminSession,
    Query(query): Query<AdminListQuery>,
) -> AppResult<Json<ListResponse<Order>>> {
    orders::expire_stale_orders(&state, &session.store_id).await?;
    let mut items: Vec<Order> = state
        .db
        .collection::<Order>(db::ORDERS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    if let Some(status) = query.status.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        items.retain(|o| o.status == status);
    }
    if let Some(q) = query.q.as_deref().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
        items.retain(|o| {
            o.order_number.to_lowercase().contains(&q)
                || o.customer.name.to_lowercase().contains(&q)
                || o.customer.email.to_lowercase().contains(&q)
        });
    }
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let total = items.len() as i64;
    Ok(Json(ListResponse { items, total }))
}

pub async fn get_order(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<Order>> {
    let order = state
        .db
        .collection::<Order>(db::ORDERS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(order))
}

pub async fn patch_order(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
    Json(input): Json<OrderPatchInput>,
) -> AppResult<Json<Order>> {
    let coll = state.db.collection::<Order>(db::ORDERS);
    let mut order = coll
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let old_status = order.status.clone();
    let new_status = input
        .status
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(status) = new_status.as_deref() {
        if !orders::valid_status(status) {
            return Err(AppError::InvalidData("Estado de pedido inválido.".to_string()));
        }
        if old_status == orders::CANCELLED && status != orders::CANCELLED {
            return Err(AppError::InvalidData(
                "Un pedido cancelado no se puede reabrir.".to_string(),
            ));
        }
        if status == orders::CANCELLED && old_status != orders::CANCELLED {
            order = orders::cancel_order(
                &state,
                &order,
                None,
                &[
                    orders::PENDING_PAYMENT,
                    orders::PAID,
                    orders::PROCESSING,
                    orders::SHIPPED,
                    orders::DELIVERED,
                ],
            )
            .await?;
        } else if status == orders::PAID && old_status == orders::PENDING_PAYMENT {
            order = orders::mark_order_paid(&state, &order.id, None, None).await?;
        } else if status != old_status {
            let now = db::now_iso();
            let mut set_doc = doc! { "status": status, "updated_at": &now };
            if status == orders::SHIPPED && old_status != orders::SHIPPED {
                set_doc.insert("fulfillment.shipped_at", &now);
            }
            if status == orders::DELIVERED && old_status != orders::DELIVERED {
                set_doc.insert("fulfillment.delivered_at", &now);
            }
            let updated = coll
                .find_one_and_update(
                    doc! { "id": &id, "store_id": &session.store_id, "status": &old_status },
                    doc! { "$set": set_doc },
                )
                .return_document(ReturnDocument::After)
                .await
                .map_err(db_error)?;
            let Some(updated) = updated else {
                return Err(AppError::Conflict(
                    "El pedido cambió de estado; recarga e intenta de nuevo.".to_string(),
                ));
            };
            order = updated;
        }
    }

    // Solo se actualizan los campos editados por el admin: nunca se reemplaza el
    // documento completo para no pisar pagos/stock concurrentes.
    let mut set_doc = doc! {};
    if let Some(note) = input.admin_note {
        set_doc.insert("admin_note", clean_limited(&note, 2000));
    }
    if let Some(patch) = input.fulfillment {
        if let Some(v) = patch.carrier {
            set_doc.insert("fulfillment.carrier", clean_limited(&v, 120));
        }
        if let Some(v) = patch.tracking_number {
            set_doc.insert("fulfillment.tracking_number", clean_limited(&v, 120));
        }
        if let Some(v) = patch.tracking_url {
            set_doc.insert("fulfillment.tracking_url", clean_limited(&v, 500));
        }
        if let Some(v) = patch.tracking_note {
            set_doc.insert("fulfillment.tracking_note", clean_limited(&v, 500));
        }
    }
    if !set_doc.is_empty() {
        set_doc.insert("updated_at", db::now_iso());
        if let Some(updated) = coll
            .find_one_and_update(
                doc! { "id": &id, "store_id": &session.store_id },
                doc! { "$set": set_doc },
            )
            .return_document(ReturnDocument::After)
            .await
            .map_err(db_error)?
        {
            order = updated;
        }
    }
    if order.status == orders::SHIPPED && old_status != orders::SHIPPED {
        let store = load_store(&state, &session.store_id).await?;
        if let Err(err) = email::send_shipping_notification(&state, &store, &order).await {
            eprintln!("[email] no se pudo avisar envío: {err}");
        }
    }
    Ok(Json(order))
}

// ---------- Descuentos ----------

fn validate_discount_input(input: &DiscountInput) -> AppResult<(String, Option<String>)> {
    let code = orders::validate_discount_code_shape(&input.code)?;
    let kind = input.kind.trim().to_lowercase();
    match kind.as_str() {
        "percent" => {
            if input.value < 1 || input.value > 100 {
                return Err(AppError::InvalidData(
                    "Un descuento porcentual debe estar entre 1 y 100.".to_string(),
                ));
            }
        }
        "fixed" => {
            if input.value <= 0 || input.value > 100_000_000 {
                return Err(AppError::InvalidData("El descuento fijo debe ser mayor a cero.".to_string()));
            }
        }
        _ => {
            return Err(AppError::InvalidData(
                "El tipo de descuento debe ser percent o fixed.".to_string(),
            ));
        }
    }
    if let Some(min) = input.min_subtotal_cents {
        if min < 0 {
            return Err(AppError::InvalidData("El mínimo de compra no puede ser negativo.".to_string()));
        }
    }
    if let Some(limit) = input.usage_limit {
        if limit <= 0 {
            return Err(AppError::InvalidData("El límite de usos debe ser mayor a cero.".to_string()));
        }
    }
    let expires_at = input
        .expires_at
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| {
            chrono::DateTime::parse_from_rfc3339(s)
                .map(|_| s.to_string())
                .map_err(|_| AppError::InvalidData("La fecha de expiración no es válida (RFC 3339).".to_string()))
        })
        .transpose()?;
    Ok((code, expires_at))
}

pub async fn list_discounts(
    State(state): State<AppState>,
    session: AdminSession,
) -> AppResult<Json<ListResponse<Discount>>> {
    let mut items: Vec<Discount> = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let total = items.len() as i64;
    Ok(Json(ListResponse { items, total }))
}

async fn discount_code_dup(state: &AppState, store_id: &str, code: &str, existing_id: Option<&str>) -> AppResult<bool> {
    let found = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .find_one(doc! {
            "store_id": store_id,
            "code": code,
            "id": { "$ne": existing_id.unwrap_or("") }
        })
        .await
        .map_err(db_error)?;
    Ok(found.is_some())
}

pub async fn create_discount(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<DiscountInput>,
) -> AppResult<(StatusCode, Json<Discount>)> {
    let (code, expires_at) = validate_discount_input(&input)?;
    if discount_code_dup(&state, &session.store_id, &code, None).await? {
        return Err(AppError::Conflict("Ya existe un descuento con ese código.".to_string()));
    }
    let now = db::now_iso();
    let discount = Discount {
        id: db::new_id(),
        store_id: session.store_id.clone(),
        code,
        kind: input.kind.trim().to_lowercase(),
        value: input.value,
        min_subtotal_cents: input.min_subtotal_cents,
        active: input.active.unwrap_or(true),
        expires_at,
        usage_limit: input.usage_limit,
        used_count: 0,
        created_at: now.clone(),
        updated_at: now,
    };
    state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .insert_one(&discount)
        .await
        .map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(discount)))
}

pub async fn update_discount(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
    Json(input): Json<DiscountInput>,
) -> AppResult<Json<Discount>> {
    let existing = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .find_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    let (code, expires_at) = validate_discount_input(&input)?;
    if discount_code_dup(&state, &session.store_id, &code, Some(&id)).await? {
        return Err(AppError::Conflict("Ya existe un descuento con ese código.".to_string()));
    }
    let now = db::now_iso();
    let set_doc = doc! {
        "code": &code,
        "kind": input.kind.trim().to_lowercase(),
        "value": input.value,
        "min_subtotal_cents": input.min_subtotal_cents,
        "active": input.active.unwrap_or(existing.active),
        "expires_at": &expires_at,
        "usage_limit": input.usage_limit,
        "updated_at": &now,
    };
    let updated = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .find_one_and_update(
            doc! { "id": &id, "store_id": &session.store_id },
            doc! { "$set": set_doc },
        )
        .return_document(ReturnDocument::After)
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(updated))
}

pub async fn delete_discount(
    State(state): State<AppState>,
    session: AdminSession,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    let result = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .delete_one(doc! { "id": &id, "store_id": &session.store_id })
        .await
        .map_err(db_error)?;
    if result.deleted_count == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

// ---------- Configuración ----------

pub async fn get_settings(
    State(state): State<AppState>,
    session: AdminSession,
) -> AppResult<Json<Store>> {
    Ok(Json(load_store(&state, &session.store_id).await?))
}

pub async fn put_settings(
    State(state): State<AppState>,
    session: AdminSession,
    Json(input): Json<SettingsInput>,
) -> AppResult<Json<Store>> {
    let mut store = load_store(&state, &session.store_id).await?;
    if let Some(name) = input.name {
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > 120 {
            return Err(AppError::InvalidData("El nombre de la tienda es obligatorio.".to_string()));
        }
        store.name = name;
    }
    if let Some(v) = input.tagline {
        store.tagline = v.trim().chars().take(200).collect();
    }
    if let Some(v) = input.description {
        store.description = v.trim().chars().take(4000).collect();
    }
    if let Some(v) = input.logo_url {
        store.logo_url = clean_opt(Some(&v));
    }
    if let Some(v) = input.email {
        let email = v.trim().to_lowercase();
        if !email.is_empty() && !email.contains('@') {
            return Err(AppError::InvalidData("El correo de la tienda no es válido.".to_string()));
        }
        store.email = email;
    }
    if let Some(v) = input.phone {
        store.phone = v.trim().to_string();
    }
    if let Some(v) = input.whatsapp {
        store.whatsapp = clean_opt(Some(&v));
    }
    if let Some(v) = input.address {
        store.address = v.trim().to_string();
    }
    if let Some(v) = input.announcement {
        store.announcement = clean_opt(Some(&v));
    }
    if let Some(v) = input.tax_included {
        store.tax_included = v;
    }
    if let Some(v) = input.tax_rate {
        if !(0.0..=1.0).contains(&v) {
            return Err(AppError::InvalidData("La tasa de IVA debe estar entre 0 y 1 (ej. 0.16).".to_string()));
        }
        store.tax_rate = v;
    }
    if let Some(methods) = input.shipping_methods {
        if methods.is_empty() {
            return Err(AppError::InvalidData("Debe haber al menos un método de envío.".to_string()));
        }
        let mut seen = HashSet::new();
        let mut cleaned = Vec::new();
        for m in methods {
            let id = normalize_slug(if m.id.trim().is_empty() { &m.name } else { &m.id });
            if !seen.insert(id.clone()) {
                return Err(AppError::InvalidData("Los métodos de envío no pueden repetir id.".to_string()));
            }
            let name = m.name.trim().to_string();
            if name.is_empty() {
                return Err(AppError::InvalidData("Cada método de envío necesita nombre.".to_string()));
            }
            if m.price_cents < 0 || m.free_threshold_cents.map(|v| v < 0).unwrap_or(false) {
                return Err(AppError::InvalidData("Los montos de envío no pueden ser negativos.".to_string()));
            }
            cleaned.push(ShippingMethod {
                id,
                name,
                description: m.description.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                price_cents: m.price_cents,
                free_threshold_cents: m.free_threshold_cents,
                estimated_days: m.estimated_days.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            });
        }
        store.shipping_methods = cleaned;
    }
    if let Some(v) = input.social_links {
        store.social_links = v;
    }
    if let Some(v) = input.policies {
        store.policies = v;
    }
    if let Some(mut v) = input.social_settings {
        if let Some(url) = v
            .webhook_url
            .as_deref()
            .map(|u| u.trim())
            .filter(|u| !u.is_empty())
        {
            social::validate_webhook_url(url)?;
            v.webhook_url = Some(url.to_string());
        } else {
            v.webhook_url = None;
        }
        v.facebook_page_id = v
            .facebook_page_id
            .as_deref()
            .and_then(|s| clean_limited(s, 80));
        v.instagram_business_id = v
            .instagram_business_id
            .as_deref()
            .and_then(|s| clean_limited(s, 80));
        store.social_settings = v;
    }
    store.updated_at = db::now_iso();
    state
        .db
        .collection::<Store>(db::STORES)
        .replace_one(doc! { "id": &store.id, "slug": &store.slug }, &store)
        .await
        .map_err(db_error)?;
    Ok(Json(store))
}

// ---------- Outbox y redes ----------

pub async fn list_outbox(
    State(state): State<AppState>,
    session: AdminSession,
    Query(query): Query<LimitQuery>,
) -> AppResult<Json<ListResponse<serde_json::Value>>> {
    let mut items: Vec<EmailOutbox> = state
        .db
        .collection::<EmailOutbox>(db::EMAIL_OUTBOX)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let total = items.len() as i64;
    let limit = query.limit.unwrap_or(50).clamp(1, 200) as usize;
    items.truncate(limit);
    let items: Vec<serde_json::Value> = items
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "kind": e.kind,
                "to": e.to,
                "subject": e.subject,
                "status": e.status,
                "provider": e.provider,
                "error": e.error,
                "order_id": e.order_id,
                "created_at": e.created_at,
                "sent_at": e.sent_at,
            })
        })
        .collect();
    Ok(Json(ListResponse { items, total }))
}

pub async fn list_social_posts(
    State(state): State<AppState>,
    session: AdminSession,
    Query(query): Query<LimitQuery>,
) -> AppResult<Json<ListResponse<SocialPost>>> {
    let mut items: Vec<SocialPost> = state
        .db
        .collection::<SocialPost>(db::SOCIAL_POSTS)
        .find(doc! { "store_id": &session.store_id })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let total = items.len() as i64;
    let limit = query.limit.unwrap_or(50).clamp(1, 200) as usize;
    items.truncate(limit);
    Ok(Json(ListResponse { items, total }))
}
