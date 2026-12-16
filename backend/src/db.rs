use mongodb::bson::{doc, Document};
use mongodb::options::{IndexOptions, ReturnDocument};
use mongodb::{Client, Database, IndexModel};

use crate::config::Config;
use crate::error::{db_error, AppError, AppResult};

pub const STORES: &str = "stores";
pub const ADMINS: &str = "admins";
pub const SESSIONS: &str = "sessions";
pub const CATEGORIES: &str = "categories";
pub const PRODUCTS: &str = "products";
pub const DISCOUNTS: &str = "discounts";
pub const ORDERS: &str = "orders";
pub const MEDIA: &str = "media";
pub const EMAIL_OUTBOX: &str = "email_outbox";
pub const SOCIAL_POSTS: &str = "social_posts";
pub const NEWSLETTER: &str = "newsletter";
pub const COUNTERS: &str = "counters";

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub fn new_id() -> String {
    mongodb::bson::oid::ObjectId::new().to_hex()
}

pub async fn connect(config: &Config) -> AppResult<Database> {
    let client = Client::with_uri_str(&config.mongodb_uri)
        .await
        .map_err(db_error)?;
    let database = client.database(&config.mongodb_db);
    ensure_indexes(&database).await?;
    Ok(database)
}

async fn unique(database: &Database, collection: &str, keys: Document) -> AppResult<()> {
    let options = IndexOptions::builder().unique(true).build();
    let model = IndexModel::builder().keys(keys).options(options).build();
    database
        .collection::<Document>(collection)
        .create_index(model)
        .await
        .map_err(db_error)?;
    Ok(())
}

async fn index(database: &Database, collection: &str, keys: Document) -> AppResult<()> {
    let model = IndexModel::builder().keys(keys).build();
    database
        .collection::<Document>(collection)
        .create_index(model)
        .await
        .map_err(db_error)?;
    Ok(())
}

async fn ensure_indexes(database: &Database) -> AppResult<()> {
    unique(database, STORES, doc! { "slug": 1 }).await?;
    unique(database, ADMINS, doc! { "email": 1 }).await?;
    unique(database, SESSIONS, doc! { "token": 1 }).await?;
    unique(database, CATEGORIES, doc! { "store_id": 1, "slug": 1 }).await?;
    unique(database, PRODUCTS, doc! { "store_id": 1, "slug": 1 }).await?;
    index(database, PRODUCTS, doc! { "store_id": 1, "status": 1 }).await?;
    unique(database, DISCOUNTS, doc! { "store_id": 1, "code": 1 }).await?;
    let _ = database
        .collection::<Document>(ORDERS)
        .drop_index("order_number_1")
        .await;
    unique(database, ORDERS, doc! { "store_id": 1, "order_number": 1 }).await?;
    index(database, ORDERS, doc! { "store_id": 1, "created_at": -1 }).await?;
    index(database, ORDERS, doc! { "store_id": 1, "status": 1, "expires_at": 1 }).await?;
    unique(database, NEWSLETTER, doc! { "store_id": 1, "email": 1 }).await?;
    index(database, EMAIL_OUTBOX, doc! { "store_id": 1, "created_at": -1 }).await?;
    index(database, SOCIAL_POSTS, doc! { "store_id": 1, "created_at": -1 }).await?;
    index(database, MEDIA, doc! { "store_id": 1 }).await?;
    Ok(())
}

pub async fn exists(database: &Database, collection: &str, filter: Document) -> AppResult<bool> {
    let found = database
        .collection::<Document>(collection)
        .find_one(filter)
        .await
        .map_err(db_error)?;
    Ok(found.is_some())
}

/// Siguiente número de pedido por tienda: `HP-2026-0001`.
pub async fn next_order_number(database: &Database, store: &crate::models::Store) -> AppResult<String> {
    let year = chrono::Utc::now().format("%Y").to_string();
    let key = format!("order:{}:{}", store.id, year);
    let result = database
        .collection::<Document>(COUNTERS)
        .find_one_and_update(
            doc! { "_id": &key },
            doc! { "$inc": { "seq": 1i64 } },
        )
        .upsert(true)
        .return_document(ReturnDocument::After)
        .await
        .map_err(db_error)?;
    let seq = result
        .and_then(|d| d.get_i64("seq").ok())
        .unwrap_or(1);
    let prefix: String = store
        .name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let prefix = if prefix.is_empty() { "EC".to_string() } else { prefix };
    Ok(format!("{prefix}-{year}-{seq:04}"))
}

pub fn parse_amount_input(value: i64, label: &str) -> AppResult<i64> {
    if value < 0 {
        return Err(AppError::InvalidData(format!("{label} no puede ser negativo.")));
    }
    Ok(value)
}
