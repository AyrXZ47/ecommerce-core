pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod routes;
pub mod services;

use std::sync::Arc;

use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::routing::{get, post};
use axum::Router;
use mongodb::Database;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;

pub use config::Config;
pub use error::{AppError, AppResult};

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub config: Arc<Config>,
    pub login_limiter: auth::LoginLimiter,
    pub action_limiter: auth::ActionLimiter,
}

impl AppState {
    pub fn new(db: Database, config: Config) -> Self {
        Self {
            db,
            config: Arc::new(config),
            login_limiter: auth::LoginLimiter::new(),
            action_limiter: auth::ActionLimiter::new(),
        }
    }
}

pub fn app(state: AppState) -> Router {
    let origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            HeaderName::from_static("x-store"),
            HeaderName::from_static("stripe-signature"),
        ]);

    Router::new()
        .route("/health", get(routes::public::health))
        .route("/api/store", get(routes::public::get_store))
        .route("/api/categories", get(routes::public::list_categories))
        .route("/api/products", get(routes::public::list_products))
        .route("/api/products/{slug}", get(routes::public::get_product))
        .route("/api/discounts/validate", post(routes::public::validate_discount))
        .route("/api/checkout", post(routes::public::checkout))
        .route("/api/orders/track", post(routes::public::track_order))
        .route("/api/orders/{order_number}", get(routes::public::get_public_order))
        .route("/api/orders/{order_number}/pay-sandbox", post(routes::public::pay_sandbox))
        .route("/api/newsletter", post(routes::public::newsletter))
        .route("/media/{id}", get(routes::public::get_media))
        .route("/api/admin/login", post(routes::admin::login))
        .route("/api/admin/logout", post(routes::admin::logout))
        .route("/api/admin/me", get(routes::admin::me))
        .route("/api/admin/change-password", post(routes::admin::change_password))
        .route("/api/admin/dashboard", get(routes::admin::dashboard))
        .route(
            "/api/admin/products",
            get(routes::admin::list_products).post(routes::admin::create_product),
        )
        .route(
            "/api/admin/products/{id}",
            get(routes::admin::get_product)
                .put(routes::admin::update_product)
                .delete(routes::admin::delete_product),
        )
        .route("/api/admin/products/{id}/publish", post(routes::admin::publish_product))
        .route("/api/admin/products/{id}/share", post(routes::admin::share_product_now))
        .route(
            "/api/admin/categories",
            get(routes::admin::list_categories).post(routes::admin::create_category),
        )
        .route(
            "/api/admin/categories/{id}",
            axum::routing::put(routes::admin::update_category).delete(routes::admin::delete_category),
        )
        .route("/api/admin/media", post(routes::admin::upload_media))
        .route("/api/admin/orders", get(routes::admin::list_orders))
        .route(
            "/api/admin/orders/{id}",
            get(routes::admin::get_order).patch(routes::admin::patch_order),
        )
        .route(
            "/api/admin/discounts",
            get(routes::admin::list_discounts).post(routes::admin::create_discount),
        )
        .route(
            "/api/admin/discounts/{id}",
            axum::routing::put(routes::admin::update_discount).delete(routes::admin::delete_discount),
        )
        .route(
            "/api/admin/settings",
            get(routes::admin::get_settings).put(routes::admin::put_settings),
        )
        .route("/api/admin/outbox", get(routes::admin::list_outbox))
        .route("/api/admin/social-posts", get(routes::admin::list_social_posts))
        .route("/webhooks/stripe", post(routes::webhooks::stripe_webhook))
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(cors)
        .with_state(state)
}

/// Base aislada para pruebas de integración (se borra antes de conectar).
#[cfg(test)]
pub async fn test_state(db_name: &str) -> AppState {
    let config = Config::for_tests(db_name);
    let client = mongodb::Client::with_uri_str(&config.mongodb_uri)
        .await
        .expect("mongo de pruebas");
    let _ = client
        .database(&config.mongodb_db)
        .run_command(mongodb::bson::doc! { "dropDatabase": 1 })
        .await;
    let db = db::connect(&config).await.expect("mongo de pruebas");
    AppState::new(db, config)
}
