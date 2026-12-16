use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub mongodb_uri: String,
    pub mongodb_db: String,
    pub bind_addr: String,
    pub allowed_origins: Vec<String>,
    pub default_store_slug: String,
    pub storefront_base_url: String,
    pub public_api_url: String,
    pub admin_base_url: String,
    pub session_ttl_hours: i64,
    pub order_reservation_minutes: i64,
    pub payment_provider: String,
    pub stripe_secret_key: String,
    pub stripe_webhook_secret: String,
    pub stripe_currency: String,
    pub resend_api_key: String,
    pub email_from: String,
    pub notify_email: String,
    pub meta_page_id: String,
    pub meta_page_access_token: String,
    pub meta_graph_version: String,
    pub instagram_business_id: String,
    pub social_webhook_url: String,
    pub social_webhook_secret: String,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            mongodb_uri: env_nonempty("MONGODB_URI")
                .unwrap_or_else(|| "mongodb://127.0.0.1:27017".to_string()),
            mongodb_db: env_nonempty("MONGODB_DB").unwrap_or_else(|| "ecommerce_core".to_string()),
            bind_addr: env_nonempty("BIND_ADDR").unwrap_or_else(|| "127.0.0.1:3000".to_string()),
            allowed_origins: env_nonempty("ALLOWED_ORIGINS")
                .unwrap_or_else(|| {
                    "http://127.0.0.1:8080,http://localhost:8080,http://127.0.0.1:8081,http://localhost:8081".to_string()
                })
                .split(',')
                .map(|s| s.trim().trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            default_store_slug: env_nonempty("DEFAULT_STORE_SLUG")
                .unwrap_or_else(|| "homeritos-pingos".to_string()),
            storefront_base_url: env_nonempty("STOREFRONT_BASE_URL")
                .unwrap_or_else(|| "http://127.0.0.1:8080".to_string())
                .trim_end_matches('/')
                .to_string(),
            public_api_url: env_nonempty("PUBLIC_API_URL")
                .unwrap_or_else(|| "http://127.0.0.1:3000".to_string())
                .trim_end_matches('/')
                .to_string(),
            admin_base_url: env_nonempty("ADMIN_BASE_URL")
                .unwrap_or_else(|| "http://127.0.0.1:8081".to_string())
                .trim_end_matches('/')
                .to_string(),
            session_ttl_hours: env_nonempty("SESSION_TTL_HOURS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(168),
            order_reservation_minutes: env_nonempty("ORDER_RESERVATION_MINUTES")
                .and_then(|v| v.parse().ok())
                .unwrap_or(60),
            payment_provider: env_nonempty("PAYMENT_PROVIDER")
                .unwrap_or_else(|| "sandbox".to_string())
                .to_lowercase(),
            stripe_secret_key: env_nonempty("STRIPE_SECRET_KEY").unwrap_or_default(),
            stripe_webhook_secret: env_nonempty("STRIPE_WEBHOOK_SECRET").unwrap_or_default(),
            stripe_currency: env_nonempty("STRIPE_CURRENCY")
                .unwrap_or_else(|| "mxn".to_string())
                .to_lowercase(),
            resend_api_key: env_nonempty("RESEND_API_KEY").unwrap_or_default(),
            email_from: env_nonempty("EMAIL_FROM")
                .unwrap_or_else(|| "Homerito's Pingos <hola@ejemplo.mx>".to_string()),
            notify_email: env_nonempty("NOTIFY_EMAIL").unwrap_or_default(),
            meta_page_id: env_nonempty("META_PAGE_ID").unwrap_or_default(),
            meta_page_access_token: env_nonempty("META_PAGE_ACCESS_TOKEN").unwrap_or_default(),
            meta_graph_version: env_nonempty("META_GRAPH_VERSION")
                .unwrap_or_else(|| "v27.0".to_string()),
            instagram_business_id: env_nonempty("INSTAGRAM_BUSINESS_ID").unwrap_or_default(),
            social_webhook_url: env_nonempty("SOCIAL_WEBHOOK_URL").unwrap_or_default(),
            social_webhook_secret: env_nonempty("SOCIAL_WEBHOOK_SECRET").unwrap_or_default(),
        }
    }

    /// Configuración aislada para pruebas: base propia y proveedor sandbox.
    pub fn for_tests(db_name: &str) -> Self {
        Self {
            mongodb_uri: env_nonempty("MONGODB_URI")
                .unwrap_or_else(|| "mongodb://127.0.0.1:27017".to_string()),
            mongodb_db: db_name.to_string(),
            bind_addr: "127.0.0.1:0".to_string(),
            allowed_origins: vec![
                "http://127.0.0.1:8080".to_string(),
                "http://127.0.0.1:8081".to_string(),
            ],
            default_store_slug: "homeritos-pingos".to_string(),
            storefront_base_url: "http://127.0.0.1:8080".to_string(),
            public_api_url: "http://127.0.0.1:3000".to_string(),
            admin_base_url: "http://127.0.0.1:8081".to_string(),
            session_ttl_hours: 168,
            order_reservation_minutes: 60,
            payment_provider: "sandbox".to_string(),
            stripe_secret_key: String::new(),
            stripe_webhook_secret: "whsec_test_secret".to_string(),
            stripe_currency: "mxn".to_string(),
            resend_api_key: String::new(),
            email_from: "Homerito's Pingos <hola@ejemplo.mx>".to_string(),
            notify_email: "dueno@ejemplo.mx".to_string(),
            meta_page_id: String::new(),
            meta_page_access_token: String::new(),
            meta_graph_version: "v23.0".to_string(),
            instagram_business_id: String::new(),
            social_webhook_url: String::new(),
            social_webhook_secret: String::new(),
        }
    }

    pub fn secure_cookies(&self) -> bool {
        self.storefront_base_url.starts_with("https://")
            || self.admin_base_url.starts_with("https://")
    }

    pub fn session_max_age_secs(&self) -> i64 {
        self.session_ttl_hours * 3600
    }

    pub fn stripe_enabled(&self) -> bool {
        self.payment_provider == "stripe" && !self.stripe_secret_key.is_empty()
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}
