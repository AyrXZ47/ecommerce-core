use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}
fn default_currency() -> String {
    "MXN".to_string()
}
fn default_tax_rate() -> f64 {
    0.16
}
fn default_status() -> String {
    "draft".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShippingMethod {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub free_threshold_cents: Option<i64>,
    #[serde(default)]
    pub estimated_days: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SocialLinks {
    #[serde(default)]
    pub facebook: Option<String>,
    #[serde(default)]
    pub instagram: Option<String>,
    #[serde(default)]
    pub whatsapp: Option<String>,
    #[serde(default)]
    pub tiktok: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Policies {
    #[serde(default)]
    pub shipping: String,
    #[serde(default)]
    pub returns: String,
    #[serde(default)]
    pub privacy: String,
    #[serde(default)]
    pub terms: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocialSettings {
    #[serde(default)]
    pub facebook_page_id: Option<String>,
    #[serde(default)]
    pub instagram_business_id: Option<String>,
    #[serde(default)]
    pub webhook_url: Option<String>,
    #[serde(default = "default_true")]
    pub auto_share_on_publish: bool,
}

impl Default for SocialSettings {
    fn default() -> Self {
        Self {
            facebook_page_id: None,
            instagram_business_id: None,
            webhook_url: None,
            auto_share_on_publish: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub logo_url: Option<String>,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub whatsapp: Option<String>,
    #[serde(default)]
    pub address: String,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default = "default_true")]
    pub tax_included: bool,
    #[serde(default = "default_tax_rate")]
    pub tax_rate: f64,
    #[serde(default)]
    pub announcement: Option<String>,
    #[serde(default)]
    pub shipping_methods: Vec<ShippingMethod>,
    #[serde(default)]
    pub social_links: SocialLinks,
    #[serde(default)]
    pub policies: Policies,
    #[serde(default)]
    pub social_settings: SocialSettings,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

/// Vista pública de la tienda (sin datos operativos del admin).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StorePublic {
    pub slug: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub logo_url: Option<String>,
    pub email: String,
    pub phone: String,
    pub whatsapp: Option<String>,
    pub address: String,
    pub currency: String,
    pub tax_included: bool,
    pub tax_rate: f64,
    pub announcement: Option<String>,
    pub shipping_methods: Vec<ShippingMethod>,
    pub social_links: SocialLinks,
    pub policies: Policies,
}

impl From<&Store> for StorePublic {
    fn from(s: &Store) -> Self {
        Self {
            slug: s.slug.clone(),
            name: s.name.clone(),
            tagline: s.tagline.clone(),
            description: s.description.clone(),
            logo_url: s.logo_url.clone(),
            email: s.email.clone(),
            phone: s.phone.clone(),
            whatsapp: s.whatsapp.clone(),
            address: s.address.clone(),
            currency: s.currency.clone(),
            tax_included: s.tax_included,
            tax_rate: s.tax_rate,
            announcement: s.announcement.clone(),
            shipping_methods: s.shipping_methods.clone(),
            social_links: s.social_links.clone(),
            policies: s.policies.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Admin {
    pub id: String,
    pub store_id: String,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub role: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdminView {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl From<&Admin> for AdminView {
    fn from(a: &Admin) -> Self {
        Self {
            id: a.id.clone(),
            email: a.email.clone(),
            name: a.name.clone(),
            role: a.role.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub token: String,
    pub admin_id: String,
    pub store_id: String,
    pub expires_at: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CategoryInput {
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub position: Option<i64>,
    #[serde(default)]
    pub active: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variant {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub price_cents: Option<i64>,
    pub stock: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    pub store_id: String,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub story: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub compare_at_price_cents: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub stock: i64,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub category_name: Option<String>,
    #[serde(default)]
    pub category_slug: Option<String>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    pub status: String,
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductInput {
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub story: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub compare_at_price_cents: Option<i64>,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub stock: i64,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Discount {
    pub id: String,
    pub store_id: String,
    pub code: String,
    pub kind: String,
    /// percent: 1..=100; fixed: centavos.
    pub value: i64,
    #[serde(default)]
    pub min_subtotal_cents: Option<i64>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub usage_limit: Option<i64>,
    #[serde(default)]
    pub used_count: i64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscountInput {
    pub code: String,
    pub kind: String,
    pub value: i64,
    #[serde(default)]
    pub min_subtotal_cents: Option<i64>,
    #[serde(default)]
    pub active: Option<bool>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub usage_limit: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderCustomer {
    pub name: String,
    pub email: String,
    #[serde(default)]
    pub phone: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShippingAddress {
    pub line1: String,
    #[serde(default)]
    pub line2: Option<String>,
    pub city: String,
    pub state: String,
    pub postal_code: String,
    #[serde(default = "default_country")]
    pub country: String,
    #[serde(default)]
    pub references: Option<String>,
}

fn default_country() -> String {
    "MX".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderItem {
    pub product_id: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub variant_name: Option<String>,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub sku: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
    pub unit_price_cents: i64,
    pub quantity: i64,
    pub line_total_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderShippingMethod {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrderPayment {
    pub provider: String,
    pub status: String,
    #[serde(default)]
    pub stripe_session_id: Option<String>,
    #[serde(default)]
    pub stripe_payment_intent: Option<String>,
    #[serde(default)]
    pub paid_at: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fulfillment {
    #[serde(default)]
    pub carrier: Option<String>,
    #[serde(default)]
    pub tracking_number: Option<String>,
    #[serde(default)]
    pub tracking_url: Option<String>,
    #[serde(default)]
    pub tracking_note: Option<String>,
    #[serde(default)]
    pub shipped_at: Option<String>,
    #[serde(default)]
    pub delivered_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub id: String,
    pub store_id: String,
    pub order_number: String,
    pub order_token: String,
    pub customer: OrderCustomer,
    pub shipping_address: ShippingAddress,
    pub items: Vec<OrderItem>,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    #[serde(default)]
    pub discount_code: Option<String>,
    pub shipping_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub currency: String,
    pub shipping_method: OrderShippingMethod,
    #[serde(default)]
    pub shipping_method_id: String,
    pub status: String,
    pub payment: OrderPayment,
    #[serde(default)]
    pub fulfillment: Fulfillment,
    #[serde(default)]
    pub customer_note: Option<String>,
    #[serde(default)]
    pub admin_note: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub paid_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub stock_reserved: bool,
    #[serde(default)]
    pub stock_restored: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicOrder {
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
    pub customer: PublicCustomer,
    pub shipping_address: ShippingAddress,
    pub shipping_method: OrderShippingMethod,
    pub items: Vec<OrderItem>,
    pub fulfillment: Fulfillment,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicCustomer {
    pub name: String,
    pub email: String,
}

impl From<&Order> for PublicOrder {
    fn from(o: &Order) -> Self {
        Self {
            order_number: o.order_number.clone(),
            status: o.status.clone(),
            payment_status: o.payment.status.clone(),
            created_at: o.created_at.clone(),
            paid_at: o.paid_at.clone(),
            subtotal_cents: o.subtotal_cents,
            discount_cents: o.discount_cents,
            shipping_cents: o.shipping_cents,
            tax_cents: o.tax_cents,
            total_cents: o.total_cents,
            currency: o.currency.clone(),
            customer: PublicCustomer {
                name: o.customer.name.clone(),
                email: o.customer.email.clone(),
            },
            shipping_address: o.shipping_address.clone(),
            shipping_method: o.shipping_method.clone(),
            items: o.items.clone(),
            fulfillment: o.fulfillment.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckoutItemInput {
    pub product_id: String,
    #[serde(default)]
    pub variant_id: Option<String>,
    pub quantity: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckoutInput {
    pub customer: OrderCustomer,
    pub shipping_address: ShippingAddress,
    pub items: Vec<CheckoutItemInput>,
    pub shipping_method_id: String,
    #[serde(default)]
    pub discount_code: Option<String>,
    #[serde(default)]
    pub customer_note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CheckoutResponse {
    pub order_number: String,
    pub order_token: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub currency: String,
    pub payment_provider: String,
    pub redirect_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmailOutbox {
    pub id: String,
    pub store_id: String,
    pub kind: String,
    pub to: String,
    pub subject: String,
    pub html: String,
    pub status: String,
    pub provider: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub sent_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SocialPost {
    pub id: String,
    pub store_id: String,
    pub product_id: String,
    #[serde(default)]
    pub product_name: String,
    pub platform: String,
    pub status: String,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub posted_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaDoc {
    pub id: String,
    pub store_id: String,
    pub filename: String,
    pub content_type: String,
    pub size: i64,
    pub data_b64: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewsletterSubscriber {
    pub id: String,
    pub store_id: String,
    pub email: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TopProduct {
    pub name: String,
    pub quantity: i64,
    pub revenue_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DailySale {
    pub date: String,
    pub revenue_cents: i64,
    pub orders: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dashboard {
    pub revenue_paid_cents: i64,
    pub orders_count: i64,
    pub paid_orders_count: i64,
    pub pending_orders_count: i64,
    pub active_products: i64,
    pub low_stock_products: i64,
    pub recent_orders: Vec<serde_json::Value>,
    pub top_products: Vec<TopProduct>,
    pub daily_sales: Vec<DailySale>,
}

pub fn normalize_slug(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.trim().chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' => Some('u'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        };
        match mapped {
            Some(c) => {
                out.push(c);
                last_dash = false;
            }
            None => {
                if !last_dash && !out.is_empty() {
                    out.push('-');
                    last_dash = true;
                }
            }
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}
