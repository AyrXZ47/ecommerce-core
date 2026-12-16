use std::time::Duration;

use crate::db;
use crate::error::{db_error, AppResult};
use crate::models::{Product, SocialPost, Store};
use crate::services::email::{escape_html, format_mxn};
use crate::AppState;

pub fn product_public_url(state: &AppState, product: &Product) -> String {
    format!(
        "{}/producto/{}",
        state.config.storefront_base_url, product.slug
    )
}

pub fn absolute_media_url(state: &AppState, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("data:") {
        url.to_string()
    } else if url.starts_with('/') {
        format!("{}{}", state.config.public_api_url, url)
    } else {
        format!("{}/{}", state.config.public_api_url, url)
    }
}

/// Valida una URL de webhook definida por una tienda: solo https pública y sin
/// hosts internos/loopback/link-local (evita SSRF).
pub fn validate_webhook_url(raw: &str) -> AppResult<()> {
    let url = reqwest::Url::parse(raw.trim())
        .map_err(|_| crate::error::AppError::InvalidData("La URL del webhook no es válida.".to_string()))?;
    if url.scheme() != "https" {
        return Err(crate::error::AppError::InvalidData(
            "La URL del webhook debe usar https://.".to_string(),
        ));
    }
    if url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err(crate::error::AppError::InvalidData(
            "La URL del webhook no puede incluir credenciales ni host vacío.".to_string(),
        ));
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".localhost")
        || !host.contains('.')
    {
        return Err(crate::error::AppError::InvalidData(
            "La URL del webhook debe apuntar a un dominio público.".to_string(),
        ));
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        let blocked = match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
                    || v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
        if blocked {
            return Err(crate::error::AppError::InvalidData(
                "La URL del webhook apunta a una dirección no permitida.".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn share_text(_store: &Store, product: &Product, product_url: &str) -> String {
    let price = format_mxn(product.price_cents);
    let description = product
        .description
        .split_whitespace()
        .take(28)
        .collect::<Vec<_>>()
        .join(" ");
    let tags = if product.tags.is_empty() {
        String::new()
    } else {
        product
            .tags
            .iter()
            .take(4)
            .map(|t| format!("#{}", t.replace(' ', "")))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "{}\n\n{}\n\nPrecio: {}\n{}\n\n{}",
        product.name, description, price, product_url, tags
    )
    .trim()
    .to_string()
}

fn post_doc(
    _state: &AppState,
    store: &Store,
    product: &Product,
    platform: &str,
    status: &str,
    external_id: Option<String>,
    error: Option<String>,
) -> SocialPost {
    let now = db::now_iso();
    SocialPost {
        id: db::new_id(),
        store_id: store.id.clone(),
        product_id: product.id.clone(),
        product_name: product.name.clone(),
        platform: platform.to_string(),
        status: status.to_string(),
        external_id,
        error,
        created_at: now.clone(),
        posted_at: if status == "posted" { Some(now) } else { None },
    }
}

async fn share_facebook(state: &AppState, store: &Store, product: &Product, url: &str) -> SocialPost {
    let page_id = store
        .social_settings
        .facebook_page_id
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| state.config.meta_page_id.clone());
    let token = state.config.meta_page_access_token.clone();
    if page_id.trim().is_empty() || token.trim().is_empty() {
        return post_doc(
            state,
            store,
            product,
            "facebook_page",
            "skipped",
            None,
            Some("Facebook no configurado: faltan META_PAGE_ID y META_PAGE_ACCESS_TOKEN (o el ID de página en Ajustes).".to_string()),
        );
    }
    let endpoint = format!(
        "https://graph.facebook.com/{}/{}/feed",
        state.config.meta_graph_version, page_id
    );
    let message = share_text(store, product, url);
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return post_doc(state, store, product, "facebook_page", "failed", None, Some(e.to_string())),
    };
    let response = client
        .post(&endpoint)
        .form(&[("message", message.as_str()), ("link", url), ("access_token", token.as_str())])
        .send()
        .await;
    match response {
        Ok(resp) if resp.status().is_success() => {
            let value: serde_json::Value = resp.json().await.unwrap_or_default();
            let id = value.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
            post_doc(state, store, product, "facebook_page", "posted", id, None)
        }
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            post_doc(
                state,
                store,
                product,
                "facebook_page",
                "failed",
                None,
                Some(format!("Graph API respondió {status}: {}", text.chars().take(240).collect::<String>())),
            )
        }
        Err(e) => post_doc(state, store, product, "facebook_page", "failed", None, Some(e.to_string())),
    }
}

async fn share_instagram(state: &AppState, store: &Store, product: &Product, url: &str) -> SocialPost {
    let ig_id = store
        .social_settings
        .instagram_business_id
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| state.config.instagram_business_id.clone());
    let token = state.config.meta_page_access_token.clone();
    if ig_id.trim().is_empty() || token.trim().is_empty() {
        return post_doc(
            state,
            store,
            product,
            "instagram",
            "skipped",
            None,
            Some("Instagram no configurado: falta INSTAGRAM_BUSINESS_ID y META_PAGE_ACCESS_TOKEN.".to_string()),
        );
    }
    let Some(image) = product.images.first() else {
        return post_doc(state, store, product, "instagram", "skipped", None, Some("El producto no tiene imagen para Instagram.".to_string()));
    };
    let image_url = absolute_media_url(state, image);
    if !image_url.starts_with("https://") {
        return post_doc(
            state,
            store,
            product,
            "instagram",
            "skipped",
            None,
            Some("Instagram exige una URL de imagen pública HTTPS (configura PUBLIC_API_URL o una URL https).".to_string()),
        );
    }
    let caption = share_text(store, product, url);
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(12)).build() {
        Ok(c) => c,
        Err(e) => return post_doc(state, store, product, "instagram", "failed", None, Some(e.to_string())),
    };
    let create_url = format!(
        "https://graph.facebook.com/{}/{}/media",
        state.config.meta_graph_version, ig_id
    );
    let create = client
        .post(&create_url)
        .form(&[
            ("image_url", image_url.as_str()),
            ("caption", caption.as_str()),
            ("access_token", token.as_str()),
        ])
        .send()
        .await;
    let creation_id = match create {
        Ok(resp) if resp.status().is_success() => {
            let value: serde_json::Value = resp.json().await.unwrap_or_default();
            match value.get("id").and_then(|v| v.as_str()) {
                Some(id) => id.to_string(),
                None => {
                    return post_doc(state, store, product, "instagram", "failed", None, Some("Instagram no devolvió creation_id.".to_string()));
                }
            }
        }
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return post_doc(state, store, product, "instagram", "failed", None, Some(format!("Graph API respondió {status}: {}", text.chars().take(240).collect::<String>())));
        }
        Err(e) => return post_doc(state, store, product, "instagram", "failed", None, Some(e.to_string())),
    };
    let publish_url = format!(
        "https://graph.facebook.com/{}/{}/media_publish",
        state.config.meta_graph_version, ig_id
    );
    match client
        .post(&publish_url)
        .form(&[("creation_id", creation_id.as_str()), ("access_token", token.as_str())])
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            let value: serde_json::Value = resp.json().await.unwrap_or_default();
            let id = value.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
            post_doc(state, store, product, "instagram", "posted", id, None)
        }
        Ok(resp) => {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            post_doc(state, store, product, "instagram", "failed", None, Some(format!("Graph API respondió {status}: {}", text.chars().take(240).collect::<String>())))
        }
        Err(e) => post_doc(state, store, product, "instagram", "failed", None, Some(e.to_string())),
    }
}

async fn share_webhook(state: &AppState, store: &Store, product: &Product, url: &str) -> SocialPost {
    let target = store
        .social_settings
        .webhook_url
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| state.config.social_webhook_url.clone());
    if target.trim().is_empty() {
        return post_doc(
            state,
            store,
            product,
            "webhook",
            "skipped",
            None,
            Some("Webhook no configurado (Ajustes o SOCIAL_WEBHOOK_URL); puedes conectar Make, Zapier o n8n.".to_string()),
        );
    }
    if let Err(err) = validate_webhook_url(&target) {
        return post_doc(state, store, product, "webhook", "skipped", None, Some(err.message()));
    }
    let payload = serde_json::json!({
        "event": "product.published",
        "store": { "slug": store.slug, "name": store.name },
        "product": {
            "id": product.id,
            "name": product.name,
            "slug": product.slug,
            "description": product.description,
            "price_cents": product.price_cents,
            "price_formatted": format_mxn(product.price_cents),
            "currency": store.currency,
            "tags": product.tags,
            "image_url": product.images.first().map(|img| absolute_media_url(state, img)),
        },
        "product_url": url,
        "share_text": share_text(store, product, url),
        "published_at": db::now_iso(),
    });
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return post_doc(state, store, product, "webhook", "failed", None, Some(e.to_string())),
    };
    let mut request = client.post(&target).json(&payload);
    // El secreto global solo se manda al webhook configurado por entorno, nunca
    // a una URL arbitraria definida por una tienda (evita fuga del secreto).
    let trusted_env_webhook = !state.config.social_webhook_url.is_empty()
        && target.trim_end_matches('/') == state.config.social_webhook_url.trim_end_matches('/');
    if trusted_env_webhook && !state.config.social_webhook_secret.is_empty() {
        request = request.header("X-Webhook-Secret", &state.config.social_webhook_secret);
    }
    match request.send().await {
        Ok(resp) if resp.status().is_success() => post_doc(state, store, product, "webhook", "posted", Some(resp.status().as_u16().to_string()), None),
        Ok(resp) => post_doc(state, store, product, "webhook", "failed", None, Some(format!("El webhook respondió {}", resp.status()))),
        Err(e) => post_doc(state, store, product, "webhook", "failed", None, Some(e.to_string())),
    }
}

/// Comparte un producto en las redes configuradas. Nunca falla la petición
/// principal por un problema de una red: cada resultado queda en `social_posts`.
pub async fn share_product(state: &AppState, store: &Store, product: &Product) -> AppResult<Vec<SocialPost>> {
    let url = product_public_url(state, product);
    let posts = vec![
        share_facebook(state, store, product, &url).await,
        share_instagram(state, store, product, &url).await,
        share_webhook(state, store, product, &url).await,
    ];
    let coll = state.db.collection::<SocialPost>(db::SOCIAL_POSTS);
    for post in &posts {
        coll.insert_one(post).await.map_err(db_error)?;
    }
    Ok(posts)
}

pub fn share_links(state: &AppState, store: &Store, product: &Product) -> serde_json::Value {
    let url = product_public_url(state, product);
    let text = share_text(store, product, &url);
    serde_json::json!({
        "url": url,
        "facebook": format!("https://www.facebook.com/sharer/sharer.php?u={}", urlencoding::encode(&url)),
        "whatsapp": format!("https://wa.me/?text={}", urlencoding::encode(&text)),
    })
}

pub fn html_escape_short(input: &str) -> String {
    escape_html(input)
}
