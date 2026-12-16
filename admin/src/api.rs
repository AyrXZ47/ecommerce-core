//! Cliente HTTP del panel admin, modelos del contrato (`docs/API.md`) y
//! utilidades de formato/validación.
//!
//! Todas las peticiones salen con `credentials: include` para que el navegador
//! mande la cookie HttpOnly `ec_session` (CORS con credenciales). No se guarda
//! ningún token en JavaScript.

#![allow(dead_code)]

use dioxus::html::FileData;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::sync::OnceLock;

/// URL del backend: inyectable en build (`API_BASE=... cargo build`),
/// default desarrollo local.
pub const API_BASE: &str = match option_env!("API_BASE") {
    Some(url) => url,
    None => "http://127.0.0.1:3000",
};

fn null_to_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

// ---------------------------------------------------------------------------
// Error HTTP
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    /// 0 = error de red o de parseo local; 401 = sesión inválida.
    pub status: u16,
    pub message: String,
}

impl ApiError {
    fn red(message: impl Into<String>) -> Self {
        Self {
            status: 0,
            message: message.into(),
        }
    }
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

async fn request_json(
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, ApiError> {
    let mut rb = http_client().request(method, format!("{API_BASE}{path}"));
    #[cfg(target_arch = "wasm32")]
    {
        rb = rb.fetch_credentials_include();
    }
    if let Some(body) = body {
        rb = rb.json(&body);
    }
    let response = rb
        .send()
        .await
        .map_err(|e| ApiError::red(format!("Sin conexión con el servidor: {e}")))?;
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    let value: Value = if text.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    };
    if (200..300).contains(&status) {
        Ok(value)
    } else {
        let server_message = value
            .get("error")
            .and_then(Value::as_str)
            .or_else(|| value.get("message").and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let message = server_message.unwrap_or_else(|| match status {
            401 => "Tu sesión expiró. Inicia sesión de nuevo.".to_string(),
            403 => "No tienes permiso para realizar esta acción.".to_string(),
            404 => "No se encontró el recurso solicitado.".to_string(),
            413 => "El archivo es demasiado grande.".to_string(),
            _ => format!("Error del servidor (HTTP {status})."),
        });
        Err(ApiError { status, message })
    }
}

fn parse_response<T: DeserializeOwned>(value: Value) -> Result<T, ApiError> {
    serde_json::from_value(value).map_err(|e| ApiError {
        status: 0,
        message: format!("Respuesta inesperada del servidor: {e}"),
    })
}

pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    parse_response(request_json(reqwest::Method::GET, path, None).await?)
}

pub async fn post<T: DeserializeOwned>(path: &str, body: Value) -> Result<T, ApiError> {
    parse_response(request_json(reqwest::Method::POST, path, Some(body)).await?)
}

pub async fn put<T: DeserializeOwned>(path: &str, body: Value) -> Result<T, ApiError> {
    parse_response(request_json(reqwest::Method::PUT, path, Some(body)).await?)
}

pub async fn patch<T: DeserializeOwned>(path: &str, body: Value) -> Result<T, ApiError> {
    parse_response(request_json(reqwest::Method::PATCH, path, Some(body)).await?)
}

pub async fn delete<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    parse_response(request_json(reqwest::Method::DELETE, path, None).await?)
}

// ---------------------------------------------------------------------------
// Modelos del contrato
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdminUser {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeResponse {
    pub admin: AdminUser,
    pub store: Store,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lista<T> {
    pub items: Vec<T>,
    pub total: i64,
}

impl<T> Default for Lista<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            total: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub position: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variant {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "null_to_default")]
    pub sku: String,
    pub price_cents: Option<i64>,
    pub stock: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct VariantInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    pub sku: String,
    pub price_cents: Option<i64>,
    pub stock: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(deserialize_with = "null_to_default")]
    pub description: String,
    #[serde(deserialize_with = "null_to_default")]
    pub story: String,
    pub price_cents: i64,
    pub compare_at_price_cents: Option<i64>,
    #[serde(deserialize_with = "null_to_default")]
    pub sku: String,
    pub stock: i64,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub category_slug: Option<String>,
    pub images: Vec<String>,
    pub tags: Vec<String>,
    pub featured: bool,
    #[serde(deserialize_with = "null_to_default")]
    pub status: String,
    pub variants: Vec<Variant>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ProductInput {
    pub name: String,
    pub slug: String,
    pub description: String,
    pub story: String,
    pub price_cents: i64,
    pub compare_at_price_cents: Option<i64>,
    pub sku: String,
    pub stock: i64,
    pub category_id: Option<String>,
    pub images: Vec<String>,
    pub tags: Vec<String>,
    pub featured: bool,
    pub status: String,
    pub variants: Vec<VariantInput>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PublishResponse {
    pub product: Product,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShareResponse {
    pub product: Product,
    pub posts: Vec<SocialPost>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaUpload {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub content_type: String,
    pub size: i64,
}

// --- Pedidos ---

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Customer {
    pub name: String,
    pub email: String,
    pub phone: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address {
    pub line1: String,
    pub line2: Option<String>,
    pub city: String,
    pub state: String,
    pub postal_code: String,
    pub country: String,
    pub references: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShippingRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderItem {
    pub name: String,
    pub variant_name: Option<String>,
    pub unit_price_cents: i64,
    pub quantity: i64,
    pub line_total_cents: i64,
    pub image: Option<String>,
    pub product_id: Option<String>,
    pub variant_id: Option<String>,
    pub slug: Option<String>,
    pub sku: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fulfillment {
    pub carrier: Option<String>,
    pub tracking_number: Option<String>,
    pub tracking_url: Option<String>,
    pub tracking_note: Option<String>,
    pub shipped_at: Option<String>,
    pub delivered_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaymentInfo {
    pub provider: Option<String>,
    pub status: Option<String>,
    pub stripe_session_id: Option<String>,
    pub stripe_payment_intent: Option<String>,
    pub paid_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdminOrder {
    pub id: String,
    pub order_number: String,
    pub status: String,
    pub payment_status: String,
    pub created_at: String,
    pub paid_at: Option<String>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub currency: String,
    pub customer: Customer,
    pub shipping_address: Address,
    pub shipping_method: Option<ShippingRef>,
    pub shipping_method_id: Option<String>,
    pub items: Vec<OrderItem>,
    pub fulfillment: Fulfillment,
    pub payment: PaymentInfo,
    pub admin_note: Option<String>,
    pub customer_note: Option<String>,
    pub discount_code: Option<String>,
    pub updated_at: Option<String>,
}

impl AdminOrder {
    /// El backend guarda el estado de pago dentro de `payment.status`; tolera
    /// también el campo plano `payment_status` si viene en la respuesta.
    pub fn estado_pago(&self) -> &str {
        if !self.payment_status.is_empty() {
            &self.payment_status
        } else {
            self.payment.status.as_deref().unwrap_or("pending")
        }
    }
}

// --- Dashboard ---

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentOrder {
    pub id: String,
    pub order_number: String,
    pub status: String,
    pub total_cents: i64,
    pub customer: Customer,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TopProduct {
    pub name: String,
    pub quantity: i64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DailySale {
    pub date: String,
    pub revenue_cents: i64,
    pub orders: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dashboard {
    pub revenue_paid_cents: i64,
    pub orders_count: i64,
    pub paid_orders_count: i64,
    pub pending_orders_count: i64,
    pub active_products: i64,
    pub low_stock_products: i64,
    pub recent_orders: Vec<RecentOrder>,
    pub top_products: Vec<TopProduct>,
    pub daily_sales: Vec<DailySale>,
}

// --- Descuentos ---

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Discount {
    pub id: String,
    pub code: String,
    pub kind: String,
    #[serde(deserialize_with = "null_to_default")]
    pub value: f64,
    pub min_subtotal_cents: Option<i64>,
    pub active: bool,
    pub expires_at: Option<String>,
    pub usage_limit: Option<i64>,
    pub used_count: i64,
    pub created_at: Option<String>,
}

// --- Configuración / tienda ---

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShippingMethod {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "null_to_default")]
    pub description: String,
    pub price_cents: i64,
    pub free_threshold_cents: Option<i64>,
    #[serde(deserialize_with = "null_to_default")]
    pub estimated_days: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialLinks {
    pub facebook: Option<String>,
    pub instagram: Option<String>,
    pub whatsapp: Option<String>,
    pub tiktok: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policies {
    pub shipping: String,
    pub returns: String,
    pub privacy: String,
    pub terms: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialSettings {
    pub facebook_page_id: Option<String>,
    pub instagram_business_id: Option<String>,
    pub webhook_url: Option<String>,
    pub auto_share_on_publish: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    #[serde(deserialize_with = "null_to_default")]
    pub logo_url: String,
    pub email: String,
    pub phone: String,
    #[serde(deserialize_with = "null_to_default")]
    pub whatsapp: String,
    pub address: String,
    pub currency: String,
    pub tax_included: bool,
    pub tax_rate: f64,
    #[serde(deserialize_with = "null_to_default")]
    pub announcement: String,
    pub shipping_methods: Vec<ShippingMethod>,
    pub social_links: SocialLinks,
    pub policies: Policies,
    pub active: bool,
    pub social_settings: SocialSettings,
    pub updated_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SettingsInput {
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub logo_url: String,
    pub email: String,
    pub phone: String,
    pub whatsapp: String,
    pub address: String,
    pub announcement: String,
    pub tax_included: bool,
    pub tax_rate: f64,
    pub shipping_methods: Vec<ShippingMethod>,
    pub social_links: SocialLinks,
    pub policies: Policies,
    pub social_settings: SocialSettings,
}

// --- Correos y redes ---

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailOutbox {
    pub id: String,
    pub kind: String,
    #[serde(deserialize_with = "null_to_default")]
    pub to: String,
    pub subject: String,
    pub status: String,
    pub provider: String,
    pub error: Option<String>,
    pub order_id: Option<String>,
    pub created_at: String,
    pub sent_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialPost {
    pub id: String,
    pub product_id: Option<String>,
    pub product_name: Option<String>,
    pub platform: String,
    pub status: String,
    pub external_id: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub posted_at: Option<String>,
}

// ---------------------------------------------------------------------------
// Endpoints
// ---------------------------------------------------------------------------

pub async fn login(email: &str, password: &str) -> Result<MeResponse, ApiError> {
    post(
        "/api/admin/login",
        json!({ "email": email.trim(), "password": password }),
    )
    .await
}

pub async fn logout() -> Result<Value, ApiError> {
    post("/api/admin/logout", json!({})).await
}

pub async fn get_me() -> Result<MeResponse, ApiError> {
    get("/api/admin/me").await
}

pub async fn change_password(current_password: &str, new_password: &str) -> Result<Value, ApiError> {
    post(
        "/api/admin/change-password",
        json!({
            "current_password": current_password,
            "new_password": new_password,
        }),
    )
    .await
}

pub async fn get_dashboard() -> Result<Dashboard, ApiError> {
    get("/api/admin/dashboard").await
}

pub async fn list_products_admin() -> Result<Lista<Product>, ApiError> {
    get("/api/admin/products").await
}

pub async fn get_product_admin(id: &str) -> Result<Product, ApiError> {
    get(&format!("/api/admin/products/{id}")).await
}

pub async fn create_product(input: &ProductInput) -> Result<Product, ApiError> {
    post("/api/admin/products", serde_json::to_value(input).unwrap_or_default()).await
}

pub async fn update_product(id: &str, input: &ProductInput) -> Result<Product, ApiError> {
    put(
        &format!("/api/admin/products/{id}"),
        serde_json::to_value(input).unwrap_or_default(),
    )
    .await
}

pub async fn delete_product(id: &str) -> Result<Value, ApiError> {
    delete(&format!("/api/admin/products/{id}")).await
}

pub async fn publish_product(id: &str) -> Result<PublishResponse, ApiError> {
    post(&format!("/api/admin/products/{id}/publish"), json!({})).await
}

pub async fn share_product(id: &str) -> Result<ShareResponse, ApiError> {
    post(&format!("/api/admin/products/{id}/share"), json!({})).await
}

pub async fn upload_media(file: FileData) -> Result<MediaUpload, ApiError> {
    const MAX_BYTES: u64 = 5 * 1024 * 1024;
    const ALLOWED: [&str; 5] = [
        "image/jpeg",
        "image/png",
        "image/webp",
        "image/gif",
        "image/avif",
    ];
    let filename = file.name();
    let content_type = file.content_type().unwrap_or_default();
    let mime = content_type.to_lowercase();
    if !ALLOWED.contains(&mime.as_str()) {
        return Err(ApiError::red(
            "Formato no permitido. Usa JPEG, PNG, WebP, GIF o AVIF.",
        ));
    }
    if file.size() == 0 {
        return Err(ApiError::red("La imagen está vacía."));
    }
    if file.size() > MAX_BYTES {
        return Err(ApiError::red(
            "La imagen supera el máximo de 5 MB. Elige una más ligera.",
        ));
    }
    let bytes = file
        .read_bytes()
        .await
        .map_err(|_| ApiError::red("No se pudo leer la imagen seleccionada."))?;
    use base64::Engine as _;
    let raw: &[u8] = bytes.as_ref();
    let data_base64 = base64::engine::general_purpose::STANDARD.encode(raw);
    post(
        "/api/admin/media",
        json!({
            "filename": filename,
            "content_type": content_type,
            "data_base64": data_base64,
        }),
    )
    .await
}

// --- Categorías ---

pub async fn list_categories_admin() -> Result<Lista<Category>, ApiError> {
    get("/api/admin/categories").await
}

pub async fn create_category(body: Value) -> Result<Category, ApiError> {
    post("/api/admin/categories", body).await
}

pub async fn update_category(id: &str, body: Value) -> Result<Category, ApiError> {
    put(&format!("/api/admin/categories/{id}"), body).await
}

pub async fn delete_category(id: &str) -> Result<Value, ApiError> {
    delete(&format!("/api/admin/categories/{id}")).await
}

// --- Pedidos ---

pub async fn list_orders_admin() -> Result<Lista<AdminOrder>, ApiError> {
    get("/api/admin/orders").await
}

pub async fn get_order_admin(id: &str) -> Result<AdminOrder, ApiError> {
    get(&format!("/api/admin/orders/{id}")).await
}

pub async fn patch_order_admin(id: &str, body: Value) -> Result<AdminOrder, ApiError> {
    patch(&format!("/api/admin/orders/{id}"), body).await
}

// --- Descuentos ---

pub async fn list_discounts_admin() -> Result<Lista<Discount>, ApiError> {
    get("/api/admin/discounts").await
}

pub async fn create_discount(body: Value) -> Result<Discount, ApiError> {
    post("/api/admin/discounts", body).await
}

pub async fn update_discount(id: &str, body: Value) -> Result<Discount, ApiError> {
    put(&format!("/api/admin/discounts/{id}"), body).await
}

pub async fn delete_discount(id: &str) -> Result<Value, ApiError> {
    delete(&format!("/api/admin/discounts/{id}")).await
}

// --- Configuración ---

pub async fn get_settings_admin() -> Result<Store, ApiError> {
    get("/api/admin/settings").await
}

pub async fn update_settings_admin(input: &SettingsInput) -> Result<Store, ApiError> {
    put(
        "/api/admin/settings",
        serde_json::to_value(input).unwrap_or_default(),
    )
    .await
}

// --- Correos y redes ---

pub async fn list_outbox() -> Result<Lista<EmailOutbox>, ApiError> {
    get("/api/admin/outbox?limit=50").await
}

pub async fn list_social_posts() -> Result<Lista<SocialPost>, ApiError> {
    get("/api/admin/social-posts?limit=50").await
}

// ---------------------------------------------------------------------------
// Formato, validación y helpers
// ---------------------------------------------------------------------------

/// Formatea centavos de MXN: `129900` -> `$1,299.00 MXN`.
pub fn fmt_mxn(cents: i64) -> String {
    let abs = (cents as i128).abs();
    let signo = if cents < 0 { "-" } else { "" };
    let pesos = abs / 100;
    let centavos = abs % 100;
    let digitos = pesos.to_string();
    let mut agrupado = String::new();
    for (i, ch) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i) % 3 == 0 {
            agrupado.push(',');
        }
        agrupado.push(ch);
    }
    format!("{signo}${agrupado}.{centavos:02} MXN")
}

/// Convierte un texto de precio en pesos (`1899.00` o `$1,899`) a centavos.
pub fn parse_mxn_to_cents(input: &str) -> Result<i64, String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '$' && *c != ',')
        .collect();
    if cleaned.is_empty() {
        return Err("Escribe un monto válido.".to_string());
    }
    if cleaned.starts_with('-') {
        return Err("El monto no puede ser negativo.".to_string());
    }
    let mut partes = cleaned.split('.');
    let enteros = partes.next().unwrap_or("");
    let fraccion = partes.next();
    if partes.next().is_some() {
        return Err("Usa un solo punto decimal.".to_string());
    }
    let enteros_ok = !enteros.is_empty() && enteros.chars().all(|c| c.is_ascii_digit());
    let solo_punto = enteros.is_empty() && fraccion.is_none();
    if solo_punto || (!enteros_ok && !enteros.is_empty()) {
        return Err("Escribe un monto válido, por ejemplo 1899.00.".to_string());
    }
    let pesos: i64 = if enteros.is_empty() {
        0
    } else {
        enteros
            .parse::<i64>()
            .map_err(|_| "El monto es demasiado grande.".to_string())?
    };
    let centavos = match fraccion {
        None => 0,
        Some(f) if f.is_empty() => {
            return Err("Escribe los centavos o quita el punto decimal.".to_string())
        }
        Some(f) if f.len() > 2 || !f.chars().all(|c| c.is_ascii_digit()) => {
            return Err("Usa dos decimales como máximo (ej. 1899.00).".to_string())
        }
        Some(f) if f.len() == 1 => {
            f.parse::<i64>()
                .map_err(|_| "Revisa los centavos.".to_string())?
                * 10
        }
        Some(f) => f
            .parse::<i64>()
            .map_err(|_| "Revisa los centavos.".to_string())?,
    };
    pesos
        .checked_mul(100)
        .and_then(|v| v.checked_add(centavos))
        .ok_or_else(|| "El monto es demasiado grande.".to_string())
}

pub fn cents_to_input(cents: Option<i64>) -> String {
    match cents {
        None => String::new(),
        Some(c) => format!("{}.{:02}", c / 100, c.abs() % 100),
    }
}

pub fn parse_i64_campo(input: &str, campo: &str) -> Result<i64, String> {
    let texto = input.trim();
    if texto.is_empty() {
        return Err(format!("El campo {campo} es obligatorio."));
    }
    texto
        .parse::<i64>()
        .map_err(|_| format!("El campo {campo} debe ser un número entero."))
}

/// URL visible de una imagen: antepone `API_BASE` a las rutas relativas
/// (`/media/...`) porque el admin se sirve desde otro origen.
pub fn media_url(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() {
        return String::new();
    }
    if url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("data:")
        || url.starts_with("blob:")
    {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{API_BASE}{url}")
    } else {
        format!("{API_BASE}/{url}")
    }
}

fn transliterar(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}

/// Slug URL-friendly a partir de un nombre (el backend también lo deriva si
/// se manda vacío; esto es para el botón "Generar" y como vista previa).
pub fn slugify(texto: &str) -> String {
    let mut out = String::new();
    let mut guion = false;
    for ch in texto.trim().to_lowercase().chars() {
        let ch = transliterar(ch);
        if ch.is_ascii_alphanumeric() {
            if guion && !out.is_empty() {
                out.push('-');
            }
            out.push(ch);
            guion = false;
        } else if ch.is_whitespace() || ch == '-' || ch == '_' || ch == '/' {
            guion = true;
        }
    }
    out
}

pub fn capitalizar(texto: &str) -> String {
    let mut chars = texto.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

pub fn dos_digitos(numero: usize) -> String {
    format!("{numero:02}")
}

pub fn humanizar(texto: &str) -> String {
    capitalizar(&texto.replace('_', " "))
}

pub fn fmt_fecha(rfc: &str) -> String {
    let s = rfc.trim();
    if s.is_empty() {
        return "—".to_string();
    }
    if !s.is_ascii() || s.len() < 16 {
        return s.to_string();
    }
    let fecha = &s[..10];
    let hora = &s[11..16];
    let mut partes = fecha.split('-');
    let (Some(y), Some(m), Some(d)) = (partes.next(), partes.next(), partes.next()) else {
        return s.to_string();
    };
    let mes = match m {
        "01" => "ene",
        "02" => "feb",
        "03" => "mar",
        "04" => "abr",
        "05" => "may",
        "06" => "jun",
        "07" => "jul",
        "08" => "ago",
        "09" => "sep",
        "10" => "oct",
        "11" => "nov",
        "12" => "dic",
        _ => m,
    };
    let dia = d.trim_start_matches('0');
    let dia = if dia.is_empty() { "0" } else { dia };
    format!("{dia} {mes} {y} · {hora} UTC")
}

/// Etiqueta corta para el eje de la gráfica (`2026-12-16` -> `16 dic`).
pub fn fmt_dia_corto(fecha: &str) -> String {
    let s = fecha.trim();
    if !s.is_ascii() || s.len() < 10 {
        return s.to_string();
    }
    let mut partes = s[..10].split('-');
    let (Some(_y), Some(m), Some(d)) = (partes.next(), partes.next(), partes.next()) else {
        return s.to_string();
    };
    let mes = match m {
        "01" => "ene",
        "02" => "feb",
        "03" => "mar",
        "04" => "abr",
        "05" => "may",
        "06" => "jun",
        "07" => "jul",
        "08" => "ago",
        "09" => "sep",
        "10" => "oct",
        "11" => "nov",
        "12" => "dic",
        _ => return s.to_string(),
    };
    let dia = d.trim_start_matches('0');
    let dia = if dia.is_empty() { "0" } else { dia };
    format!("{dia} {mes}")
}

/// Convierte `datetime-local` (`2026-12-16T18:30`) a RFC 3339 UTC.
pub fn datetime_local_a_rfc(valor: &str) -> Option<String> {
    let v = valor.trim();
    if v.is_empty() {
        return None;
    }
    if v.ends_with('Z') || v.contains('+') || v.matches('-').count() > 2 {
        return Some(v.to_string());
    }
    match v.len() {
        16 => Some(format!("{v}:00Z")),
        19 => Some(format!("{v}Z")),
        _ => Some(v.to_string()),
    }
}

/// RFC 3339 (`2026-12-16T18:30:00Z`) al formato de `datetime-local`.
pub fn rfc_a_datetime_local(valor: Option<&str>) -> String {
    match valor.map(str::trim) {
        Some(v) if v.len() >= 16 && v.is_ascii() => v[..16].to_string(),
        _ => String::new(),
    }
}

pub fn etiqueta_producto(status: &str) -> &'static str {
    match status {
        "active" => "Activo",
        "archived" => "Archivado",
        _ => "Borrador",
    }
}

pub fn etiqueta_pedido(status: &str) -> String {
    match status {
        "pending_payment" => "Pago pendiente".to_string(),
        "paid" => "Pagado".to_string(),
        "processing" => "En preparación".to_string(),
        "shipped" => "Enviado".to_string(),
        "delivered" => "Entregado".to_string(),
        "cancelled" => "Cancelado".to_string(),
        _ => humanizar(status),
    }
}

pub fn etiqueta_pago(status: &str) -> String {
    match status {
        "pending" => "Pendiente".to_string(),
        "paid" => "Pagado".to_string(),
        "failed" => "Fallido".to_string(),
        "refunded" => "Reembolsado".to_string(),
        "cancelled" => "Cancelado".to_string(),
        _ => humanizar(status),
    }
}

pub fn etiqueta_generica(status: &str) -> String {
    match status {
        "sent" | "posted" | "published" | "delivered" | "ok" | "completed" => {
            "Completado".to_string()
        }
        "pending" | "queued" | "scheduled" => "Pendiente".to_string(),
        "failed" | "error" => "Falló".to_string(),
        "skipped" | "disabled" => "Omitido".to_string(),
        "processing" => "Procesando".to_string(),
        _ => humanizar(status),
    }
}

pub fn clase_badge(status: &str) -> &'static str {
    match status.to_lowercase().as_str() {
        "active" | "paid" | "sent" | "posted" | "published" | "delivered" | "ok"
        | "completed" => "ok",
        "draft" | "pending_payment" | "pending" | "queued" | "scheduled" => "warn",
        "processing" => "gold",
        "shipped" => "info",
        "archived" | "cancelled" | "skipped" | "disabled" | "refunded" => "muted",
        "failed" | "error" => "danger",
        _ => "muted",
    }
}

pub fn etiqueta_plataforma(platform: &str) -> String {
    match platform {
        "facebook" => "Facebook".to_string(),
        "instagram" => "Instagram".to_string(),
        "webhook" => "Webhook".to_string(),
        _ => capitalizar(platform),
    }
}

pub fn etiqueta_descuento(kind: &str) -> &'static str {
    match kind {
        "percent" => "Porcentaje",
        "fixed" => "Monto fijo",
        _ => "Descuento",
    }
}

pub fn resumen_posts(posts: &[SocialPost]) -> String {
    if posts.is_empty() {
        return "Producto compartido, pero no hay redes configuradas (0 publicaciones)."
            .to_string();
    }
    let partes: Vec<String> = posts
        .iter()
        .map(|p| format!("{}: {}", etiqueta_plataforma(&p.platform), p.status))
        .collect();
    format!("Compartido en redes — {}", partes.join(" · "))
}

/// Confirmación nativa del navegador (true en host para no bloquear checks).
pub fn confirmar(mensaje: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.confirm_with_message(mensaje).ok())
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = mensaje;
        true
    }
}
