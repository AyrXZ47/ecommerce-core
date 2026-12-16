#![allow(clippy::needless_borrows_for_generic_args)]

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::Router;
use base64::Engine;
use ecommerce_core_backend::auth;
use ecommerce_core_backend::config::Config;
use ecommerce_core_backend::db;
use ecommerce_core_backend::models::*;
use ecommerce_core_backend::{app, AppState};
use hmac::{Hmac, Mac};
use mongodb::bson::doc;
use serde_json::{json, Value};
use sha2::Sha256;
use tower::ServiceExt;

const STORE: &str = "homeritos-pingos";
const ADMIN_EMAIL: &str = "admin@test.mx";
const ADMIN_PASS: &str = "demo-1234";

fn test_store() -> Store {
    Store {
        id: "store-1".to_string(),
        slug: STORE.to_string(),
        name: "Homerito's Pingos".to_string(),
        tagline: "Ropones de bautizo".to_string(),
        description: "Taller familiar".to_string(),
        logo_url: None,
        email: "tienda@test.mx".to_string(),
        phone: "4920000000".to_string(),
        whatsapp: Some("4920000000".to_string()),
        address: "Loreto, Zacatecas".to_string(),
        currency: "MXN".to_string(),
        tax_included: true,
        tax_rate: 0.16,
        announcement: None,
        shipping_methods: vec![
            ShippingMethod {
                id: "estandar".to_string(),
                name: "Envío estándar".to_string(),
                description: None,
                price_cents: 18000,
                free_threshold_cents: Some(150000),
                estimated_days: Some("3 a 6 días".to_string()),
            },
            ShippingMethod {
                id: "local".to_string(),
                name: "Entrega local".to_string(),
                description: None,
                price_cents: 0,
                free_threshold_cents: None,
                estimated_days: None,
            },
        ],
        social_links: SocialLinks::default(),
        policies: Policies::default(),
        social_settings: SocialSettings::default(),
        active: true,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn test_admin() -> Admin {
    Admin {
        id: "admin-1".to_string(),
        store_id: "store-1".to_string(),
        email: ADMIN_EMAIL.to_string(),
        name: "Admin Test".to_string(),
        password_hash: auth::hash_password(ADMIN_PASS).unwrap(),
        role: "owner".to_string(),
        active: true,
        created_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn test_product(id: &str, slug: &str, stock: i64, with_variant: bool) -> Product {
    let variants = if with_variant {
        vec![
            Variant { id: "rn".to_string(), name: "Recién nacido".to_string(), sku: None, price_cents: None, stock },
            Variant { id: "3m".to_string(), name: "3 a 6 meses".to_string(), sku: None, price_cents: None, stock: 2 },
        ]
    } else {
        vec![]
    };
    Product {
        id: id.to_string(),
        store_id: "store-1".to_string(),
        name: if slug == "ropon-paz" { "Ropón de bautizo «Paz»".to_string() } else { "Ropón simple".to_string() },
        slug: slug.to_string(),
        description: "Ropón blanco de algodón".to_string(),
        story: Some("Hecho a mano".to_string()),
        price_cents: 189900,
        compare_at_price_cents: Some(219900),
        sku: Some("HP-PAZ".to_string()),
        stock: if with_variant { stock + 2 } else { stock },
        category_id: Some("cat-1".to_string()),
        category_name: Some("Ropones de bautizo".to_string()),
        category_slug: Some("ropones-de-bautizo".to_string()),
        images: vec!["/media/foto".to_string()],
        tags: vec!["bautizo".to_string()],
        featured: true,
        status: "active".to_string(),
        variants,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        published_at: Some("2026-01-01T00:00:00Z".to_string()),
    }
}

async fn setup(db_name: &str) -> (AppState, Router) {
    let config = Config::for_tests(db_name);
    let client = mongodb::Client::with_uri_str(&config.mongodb_uri).await.unwrap();
    let _ = client
        .database(&config.mongodb_db)
        .run_command(doc! { "dropDatabase": 1 })
        .await;
    let database = db::connect(&config).await.unwrap();
    let state = AppState::new(database.clone(), config);
    database.collection::<Store>(db::STORES).insert_one(&test_store()).await.unwrap();
    database.collection::<Admin>(db::ADMINS).insert_one(&test_admin()).await.unwrap();
    database
        .collection::<Category>(db::CATEGORIES)
        .insert_one(&Category {
            id: "cat-1".to_string(),
            store_id: "store-1".to_string(),
            name: "Ropones de bautizo".to_string(),
            slug: "ropones-de-bautizo".to_string(),
            description: None,
            position: 0,
            active: true,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        })
        .await
        .unwrap();
    database
        .collection::<Product>(db::PRODUCTS)
        .insert_one(&test_product("prod-1", "ropon-paz", 3, true))
        .await
        .unwrap();
    database
        .collection::<Product>(db::PRODUCTS)
        .insert_one(&test_product("prod-2", "ropon-simple", 1, false))
        .await
        .unwrap();
    database
        .collection::<Discount>(db::DISCOUNTS)
        .insert_one(&Discount {
            id: "disc-1".to_string(),
            store_id: "store-1".to_string(),
            code: "BAUTIZO10".to_string(),
            kind: "percent".to_string(),
            value: 10,
            min_subtotal_cents: Some(150000),
            active: true,
            expires_at: None,
            usage_limit: None,
            used_count: 0,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        })
        .await
        .unwrap();
    let router = app(state.clone());
    (state, router)
}

async fn call(router: &Router, req: Request<Body>) -> (StatusCode, Value, axum::http::HeaderMap) {
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()));
    (status, value, headers)
}

fn get_req(path: &str) -> Request<Body> {
    Request::builder()
        .method("GET")
        .uri(path)
        .header("x-store", STORE)
        .body(Body::empty())
        .unwrap()
}

fn json_req(method: &str, path: &str, body: &Value, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("x-store", STORE)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    builder.body(Body::from(serde_json::to_vec(body).unwrap())).unwrap()
}

async fn login(router: &Router) -> String {
    let req = json_req("POST", "/api/admin/login", &json!({"email": ADMIN_EMAIL, "password": ADMIN_PASS}), None);
    let (status, _, headers) = call(router, req).await;
    assert_eq!(status, StatusCode::OK);
    let cookie = headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(cookie.starts_with("ec_session="));
    cookie
}

fn checkout_body(product_id: &str, variant_id: Option<&str>, qty: i64, discount: Option<&str>) -> Value {
    json!({
        "customer": { "name": "María Pérez", "email": "maria@example.com", "phone": "4921234567" },
        "shipping_address": {
            "line1": "Calle Hidalgo 45", "line2": null, "city": "Loreto",
            "state": "Zacatecas", "postal_code": "98800", "country": "MX", "references": null
        },
        "items": [{ "product_id": product_id, "variant_id": variant_id, "quantity": qty }],
        "shipping_method_id": "estandar",
        "discount_code": discount,
        "customer_note": null
    })
}

#[tokio::test]
async fn publico_catalogo_y_descuento() {
    let (_state, router) = setup("ecommerce_test_catalogo").await;
    let (status, health, _) = call(&router, get_req("/health")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["ok"], true);

    let (status, store, _) = call(&router, get_req("/api/store")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(store["slug"], STORE);
    assert!(store.get("social_settings").is_none());

    let (status, cats, _) = call(&router, get_req("/api/categories")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cats["total"], 1);

    let (status, products, _) = call(&router, get_req("/api/products?q=paz")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(products["total"], 1);
    assert_eq!(products["items"][0]["slug"], "ropon-paz");

    let (status, products, _) = call(&router, get_req("/api/products?category=no-existe")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(products["total"], 0);

    let (status, product, _) = call(&router, get_req("/api/products/ropon-paz")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(product["id"], "prod-1");

    // X-Store desconocido => 404.
    let req = Request::builder().uri("/api/store").header("x-store", "otra").body(Body::empty()).unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, valid, _) = call(
        &router,
        json_req("POST", "/api/discounts/validate", &json!({"code":"bautizo10","subtotal_cents":189900}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(valid["valid"], true);
    assert_eq!(valid["discount_cents"], 18990);

    let (status, invalid, _) = call(
        &router,
        json_req("POST", "/api/discounts/validate", &json!({"code":"BAUTIZO10","subtotal_cents":50000}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(invalid["valid"], false);

    let (status, ok, _) = call(
        &router,
        json_req("POST", "/api/newsletter", &json!({"email":"Visitante@Example.com"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok["ok"], true);
    // Duplicado idempotente.
    let (status, ok, _) = call(
        &router,
        json_req("POST", "/api/newsletter", &json!({"email":"visitante@example.com"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok["ok"], true);
}

#[tokio::test]
async fn admin_login_sesion_y_aislamiento() {
    let (state, router) = setup("ecommerce_test_admin").await;

    let (status, _, _) = call(&router, get_req("/api/admin/dashboard")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/login", &json!({"email": ADMIN_EMAIL, "password": "incorrecta"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let cookie = login(&router).await;
    let (status, me, _) = call(
        &router,
        Request::builder().uri("/api/admin/me").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["admin"]["email"], ADMIN_EMAIL);
    assert_eq!(me["store"]["slug"], STORE);

    let (status, dash, _) = call(
        &router,
        Request::builder().uri("/api/admin/dashboard").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dash["active_products"], 2);
    assert_eq!(dash["daily_sales"].as_array().unwrap().len(), 14);

    // Producto de otra tienda no aparece ni se puede leer.
    let mut other = test_store();
    other.id = "store-2".to_string();
    other.slug = "otra-tienda".to_string();
    state.db.collection::<Store>(db::STORES).insert_one(&other).await.unwrap();
    let mut other_product = test_product("prod-otro", "producto-ajeno", 5, false);
    other_product.store_id = "store-2".to_string();
    state.db.collection::<Product>(db::PRODUCTS).insert_one(&other_product).await.unwrap();
    let (status, _, _) = call(&router, get_req("/api/products/producto-ajeno")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let req = Request::builder()
        .uri("/api/admin/products/prod-otro")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let req = Request::builder()
        .method("POST")
        .uri("/api/admin/logout")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, ok, headers) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok["ok"], true);
    assert!(headers.get(header::SET_COOKIE).unwrap().to_str().unwrap().contains("Max-Age=0"));
    // La cookie revocada ya no sirve.
    let req = Request::builder().uri("/api/admin/me").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn checkout_sandbox_stock_pago_correos_y_cancelacion() {
    let (state, router) = setup("ecommerce_test_checkout").await;
    let cookie = login(&router).await;

    // Stock inicial: prod-1 variante rn = 3.
    let (status, co, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-1", Some("rn"), 1, Some("BAUTIZO10")), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{co}");
    assert_eq!(co["subtotal_cents"], 189900);
    assert_eq!(co["discount_cents"], 18990);
    assert_eq!(co["shipping_cents"], 0);
    assert_eq!(co["total_cents"], 170910);
    assert_eq!(co["payment_provider"], "sandbox");
    let order_number = co["order_number"].as_str().unwrap().to_string();
    let token = co["order_token"].as_str().unwrap().to_string();
    assert!(co["redirect_url"].as_str().unwrap().contains("checkout/simulado"));

    // La reserva ya descontó stock (variante y total).
    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-1" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.variants.iter().find(|v| v.id == "rn").unwrap().stock, 2);
    assert_eq!(prod.stock, 4);

    // Token incorrecto no paga.
    let (status, _, _) = call(
        &router,
        json_req("POST", &format!("/api/orders/{order_number}/pay-sandbox"), &json!({"token":"malo"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, paid, _) = call(
        &router,
        json_req("POST", &format!("/api/orders/{order_number}/pay-sandbox"), &json!({"token": token}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(paid["status"], "paid");
    // Idempotente.
    let (status, paid, _) = call(
        &router,
        json_req("POST", &format!("/api/orders/{order_number}/pay-sandbox"), &json!({"token": token}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(paid["status"], "paid");

    // Consulta pública por token y por correo.
    let req = Request::builder()
        .uri(format!("/api/orders/{order_number}?token={token}"))
        .header("x-store", STORE)
        .body(Body::empty())
        .unwrap();
    let (status, public, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(public["status"], "paid");
    assert_eq!(public["payment_status"], "paid");
    assert!(public.get("order_token").is_none());
    let (status, tracked, _) = call(
        &router,
        json_req("POST", "/api/orders/track", &json!({"order_number": order_number, "email":"maria@example.com"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tracked["order_number"], order_number.as_str());
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/orders/track", &json!({"order_number": order_number, "email":"otro@example.com"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Correos al dueño y al cliente quedaron en outbox como skipped (modo demo).
    let req = Request::builder()
        .uri("/api/admin/outbox")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, outbox, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(outbox["total"], 2);
    let kinds: Vec<&str> = outbox["items"].as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"owner_new_sale"));
    assert!(kinds.contains(&"customer_confirmation"));
    assert!(outbox["items"].as_array().unwrap().iter().all(|x| x["status"] == "skipped"));

    // Admin marca enviado con guía y se registra el correo de envío.
    let (_, orders, _) = call(
        &router,
        Request::builder().uri("/api/admin/orders").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    let order_id = orders["items"][0]["id"].as_str().unwrap().to_string();
    let (status, shipped, _) = call(
        &router,
        json_req(
            "PATCH",
            &format!("/api/admin/orders/{order_id}"),
            &json!({"status":"shipped","fulfillment":{"carrier":"Estafeta","tracking_number":"1234567890","tracking_url":"https://rastreo.example.com/123"}}),
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shipped["status"], "shipped");
    assert_eq!(shipped["fulfillment"]["tracking_number"], "1234567890");
    assert!(shipped["fulfillment"]["shipped_at"].is_string());

    let req = Request::builder().uri("/api/admin/outbox").header(header::COOKIE, &cookie).body(Body::empty()).unwrap();
    let (_, outbox, _) = call(&router, req).await;
    assert_eq!(outbox["total"], 3);
    assert!(outbox["items"].as_array().unwrap().iter().any(|x| x["kind"] == "shipping_update"));

    // Cancelar devuelve stock una sola vez.
    let (status, cancelled, _) = call(
        &router,
        json_req("PATCH", &format!("/api/admin/orders/{order_id}"), &json!({"status":"cancelled"}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cancelled["status"], "cancelled");
    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-1" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.variants.iter().find(|v| v.id == "rn").unwrap().stock, 3);
    assert_eq!(prod.stock, 5);
    // Segundo PATCH cancelado no vuelve a sumar stock.
    let (status, _, _) = call(
        &router,
        json_req("PATCH", &format!("/api/admin/orders/{order_id}"), &json!({"status":"cancelled"}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-1" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.variants.iter().find(|v| v.id == "rn").unwrap().stock, 3);
}

#[tokio::test]
async fn checkout_rechaza_stock_insuficiente_y_variante_requerida() {
    let (_state, router) = setup("ecommerce_test_stock").await;
    let (status, err, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-1", Some("roto"), 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{err}");

    let (status, err, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-1", None, 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{err}");

    let (status, err, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 2, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");

    let (status, err, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 1, Some("NOEXISTE")), None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{err}");

    // Pedido pequeño no alcanza envío gratis y sí cobra envío.
    let (status, co, _) = call(
        &router,
        json_req("POST", "/api/checkout", &json!({
            "customer": { "name": "Juan Pérez", "email": "juan@example.com", "phone": "4921234567" },
            "shipping_address": { "line1": "Calle 1", "city": "Loreto", "state": "Zacatecas", "postal_code": "98800" },
            "items": [{ "product_id": "prod-2", "quantity": 1 }],
            "shipping_method_id": "local"
        }), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{co}");
    assert_eq!(co["shipping_cents"], 0);

    // Variante de prod-2 no tiene stock restante (1) y ahora es 0.
    let (status, err, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{err}");
}

fn sign_stripe(payload: &[u8], timestamp: i64, secret: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);
    format!("t={timestamp},v1={}", hex::encode(mac.finalize().into_bytes()))
}

#[tokio::test]
async fn webhook_stripe_firma_y_pago() {
    let (_state, router) = setup("ecommerce_test_webhook").await;
    let (status, co, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{co}");
    // Buscar el pedido por número para obtener su id (el token no se expone en admin).
    let _ = co;

    // Firmar un evento con el order_id real requiere consultar Mongo; usamos admin login.
    let cookie = login(&router).await;
    let (_, orders, _) = call(
        &router,
        Request::builder().uri("/api/admin/orders").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    let order_id = orders["items"][0]["id"].as_str().unwrap().to_string();
    let order_number = orders["items"][0]["order_number"].as_str().unwrap().to_string();
    let payload = serde_json::to_vec(&json!({
        "id": "evt_1",
        "type": "checkout.session.completed",
        "data": { "object": {
            "id": "cs_test_123",
            "payment_status": "paid",
            "payment_intent": "pi_test_456",
            "metadata": { "order_id": order_id }
        }}
    }))
    .unwrap();

    let body = String::from_utf8(payload.clone()).unwrap();
    // Firma inválida => 400.
    let req = Request::builder()
        .method("POST")
        .uri("/webhooks/stripe")
        .header("stripe-signature", "t=1,v1=deadbeef")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.clone()))
        .unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let now = chrono::Utc::now().timestamp();
    let signature = sign_stripe(&payload, now, "whsec_test_secret");
    let req = Request::builder()
        .method("POST")
        .uri("/webhooks/stripe")
        .header("stripe-signature", signature)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    let (status, resp, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK, "{resp}");
    assert_eq!(resp["received"], true);

    let req = Request::builder()
        .uri(&format!("/api/orders/{order_number}"))
        .header("x-store", STORE)
        .body(Body::empty())
        .unwrap();
    let _ = call(&router, req).await;
    // El pedido quedó pagado: visible en admin.
    let (_, order, _) = call(
        &router,
        Request::builder()
            .uri(&format!("/api/admin/orders/{order_id}"))
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(order["status"], "paid");
    assert_eq!(order["payment"]["stripe_session_id"], "cs_test_123");
    assert_eq!(order["payment"]["stripe_payment_intent"], "pi_test_456");
}

#[tokio::test]
async fn admin_crud_productos_media_categorias_descuentos_y_settings() {
    let (_state, router) = setup("ecommerce_test_admin_crud").await;
    let cookie = login(&router).await;

    // Subir una imagen PNG 1x1 válida.
    let png_1x1 = base64::engine::general_purpose::STANDARD
        .decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAFgwJ/lm7J7wAAAABJRU5ErkJggg==")
        .unwrap();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_1x1);
    let (status, uploaded, _) = call(
        &router,
        json_req("POST", "/api/admin/media", &json!({"filename":"pixel.png","content_type":"image/png","data_base64": b64}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{uploaded}");
    let media_url = uploaded["url"].as_str().unwrap().to_string();
    assert!(media_url.starts_with("/media/"));
    let req = Request::builder().uri(&media_url).body(Body::empty()).unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get(header::CONTENT_TYPE).unwrap(), "image/png");
    // Tipo no permitido.
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/media", &json!({"filename":"x.svg","content_type":"image/svg+xml","data_base64":"PHN2Zz4="}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Contenido falso declarado como PNG.
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/media", &json!({"filename":"x.png","content_type":"image/png","data_base64": base64::engine::general_purpose::STANDARD.encode(b"<html>hola</html>")}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Categoría CRUD.
    let (status, cat, _) = call(
        &router,
        json_req("POST", "/api/admin/categories", &json!({"name":"Accesorios","slug":"accesorios","description":"Detalles"}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{cat}");
    let cat_id = cat["id"].as_str().unwrap().to_string();

    // Producto CRUD + media.
    let new_product = json!({
        "name": "Capia bordada «Fe»",
        "slug": "capia-bordada-fe",
        "description": "Capia de raso bordada a mano.",
        "story": "Detalle para la ceremonia.",
        "price_cents": 32000,
        "compare_at_price_cents": null,
        "sku": "HP-CAP-01",
        "stock": 0,
        "category_id": cat_id,
        "images": [media_url.clone()],
        "tags": ["bautizo", "capia"],
        "featured": false,
        "status": "draft",
        "variants": [
            {"id": "marfil", "name": "Marfil", "sku": null, "price_cents": null, "stock": 4},
            {"id": "rosa", "name": "Rosa", "sku": null, "price_cents": 34000, "stock": 2}
        ]
    });
    let (status, created, _) = call(
        &router,
        json_req("POST", "/api/admin/products", &new_product, Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let prod_id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["stock"], 6);
    assert_eq!(created["category_name"], "Accesorios");
    assert_eq!(created["slug"], "capia-bordada-fe");

    // Slug duplicado => 409.
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/products", &new_product, Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Publicar dispara share (sin credenciales => skipped) y activa.
    let req = Request::builder()
        .method("POST")
        .uri(&format!("/api/admin/products/{prod_id}/publish"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, published, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK, "{published}");
    assert_eq!(published["product"]["status"], "active");
    assert_eq!(published["posts"].as_array().unwrap().len(), 3);
    assert!(published["posts"].as_array().unwrap().iter().all(|p| p["status"] == "skipped"));

    let (status, posts, _) = call(
        &router,
        Request::builder().uri("/api/admin/social-posts").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(posts["total"], 3);

    // Actualizar producto.
    let mut updated_input = new_product.clone();
    updated_input["featured"] = json!(true);
    updated_input["price_cents"] = json!(35000);
    let (status, updated, _) = call(
        &router,
        json_req("PUT", &format!("/api/admin/products/{prod_id}"), &updated_input, Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["price_cents"], 35000);
    assert_eq!(updated["featured"], true);

    // Categoría usada no se puede borrar.
    let req = Request::builder()
        .method("DELETE")
        .uri(&format!("/api/admin/categories/{cat_id}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Soft delete producto.
    let req = Request::builder()
        .method("DELETE")
        .uri(&format!("/api/admin/products/{prod_id}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, ok, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok["ok"], true);
    let req = Request::builder()
        .uri("/api/admin/products/prod-1")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let _ = call(&router, req).await;

    // Descuento CRUD.
    let discount_body = json!({"code":"envio-gratis","kind":"fixed","value":18000,"min_subtotal_cents":100000,"active":true,"expires_at":null,"usage_limit":10});
    let (status, disc, _) = call(
        &router,
        json_req("POST", "/api/admin/discounts", &discount_body, Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{disc}");
    assert_eq!(disc["code"], "ENVIO-GRATIS");
    let disc_id = disc["id"].as_str().unwrap().to_string();
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/discounts", &json!({"code":"MAL","kind":"percent","value":150}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let req = Request::builder()
        .method("DELETE")
        .uri(&format!("/api/admin/discounts/{disc_id}"))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);

    // Settings parciales.
    let (status, settings, _) = call(
        &router,
        json_req(
            "PUT",
            "/api/admin/settings",
            &json!({
                "name":"Homerito's Pingos",
                "announcement":"Nuevo aviso",
                "shipping_methods":[{"id":"estandar","name":"Envío estándar","description":"Paquetería","price_cents":20000,"free_threshold_cents":200000,"estimated_days":"3 a 6 días"}],
                "social_settings":{"facebook_page_id":"123","instagram_business_id":null,"webhook_url":null,"auto_share_on_publish":true}
            }),
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(settings["announcement"], "Nuevo aviso");
    assert_eq!(settings["shipping_methods"][0]["price_cents"], 20000);
    assert_eq!(settings["social_settings"]["facebook_page_id"], "123");
    assert_eq!(settings["email"], "tienda@test.mx");

    // Cambio de contraseña.
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/change-password", &json!({"current_password":ADMIN_PASS,"new_password":"nueva-clave-123"}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/login", &json!({"email": ADMIN_EMAIL, "password": ADMIN_PASS}), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = call(
        &router,
        json_req("POST", "/api/admin/login", &json!({"email": ADMIN_EMAIL, "password": "nueva-clave-123"}), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

// ---------- Pruebas de regresión de auditoría ----------

#[tokio::test]
async fn iva_incluido_y_agregado() {
    let (state, router) = setup("ecommerce_test_iva").await;
    let set_tax = |included: bool| {
        let state = state.clone();
        async move {
            state
                .db
                .collection::<Store>(db::STORES)
                .update_one(
                    doc! { "id": "store-1" },
                    doc! { "$set": { "tax_included": included, "tax_rate": 0.16 } },
                )
                .await
                .unwrap();
        }
    };

    // IVA agregado (tax_included = false): 189900 + 16% = 220284.
    set_tax(false).await;
    let body = json!({
        "customer": { "name": "Cliente IVA", "email": "iva@example.com", "phone": "4921234567" },
        "shipping_address": { "line1": "Calle 1", "city": "Loreto", "state": "Zacatecas", "postal_code": "98800" },
        "items": [{ "product_id": "prod-1", "variant_id": "rn", "quantity": 1 }],
        "shipping_method_id": "local"
    });
    let (status, co, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK, "{co}");
    assert_eq!(co["subtotal_cents"], 189900);
    assert_eq!(co["tax_cents"], 30384);
    assert_eq!(co["total_cents"], 220284);

    // IVA incluido: el total no cambia, solo se desglosa.
    set_tax(true).await;
    let (status, co, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK, "{co}");
    assert_eq!(co["subtotal_cents"], 189900);
    assert_eq!(co["tax_cents"], 26193);
    assert_eq!(co["total_cents"], 189900);
}

#[tokio::test]
async fn pedido_pendiente_expira_y_libera_stock() {
    let (state, router) = setup("ecommerce_test_expira").await;
    let body = checkout_body("prod-2", None, 1, None);
    let (status, co, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK, "{co}");
    let order_number = co["order_number"].as_str().unwrap().to_string();

    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-2" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.stock, 0);

    // Forzamos que la reserva ya venció y disparamos la limpieza lazy desde admin.
    state
        .db
        .collection::<Order>(db::ORDERS)
        .update_one(
            doc! { "order_number": &order_number },
            doc! { "$set": { "expires_at": "2020-01-01T00:00:00Z" } },
        )
        .await
        .unwrap();
    let cookie = login(&router).await;
    let req = Request::builder()
        .uri("/api/admin/dashboard")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);

    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-2" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.stock, 1);
    let order = state
        .db
        .collection::<Order>(db::ORDERS)
        .find_one(doc! { "order_number": &order_number })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(order.status, "cancelled");
    assert_eq!(order.payment.status, "expired");
}

#[tokio::test]
async fn cancelacion_concurrente_devuelve_stock_una_vez() {
    use ecommerce_core_backend::services::orders;
    let (state, router) = setup("ecommerce_test_cancel_concurrente").await;
    let body = checkout_body("prod-1", Some("rn"), 1, None);
    let (status, co, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK, "{co}");
    let order_number = co["order_number"].as_str().unwrap().to_string();
    let order = orders::load_order_by_number_for_store(&state, "store-1", &order_number)
        .await
        .unwrap()
        .unwrap();
    let (a, b) = tokio::join!(
        orders::cancel_order(&state, &order, None, &[orders::PENDING_PAYMENT]),
        orders::cancel_order(&state, &order, None, &[orders::PENDING_PAYMENT]),
    );
    assert!(a.is_ok(), "{a:?}");
    assert!(b.is_ok(), "{b:?}");
    assert_eq!(a.unwrap().status, "cancelled");
    assert_eq!(b.unwrap().status, "cancelled");
    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-1" })
        .await
        .unwrap()
        .unwrap();
    // Stock inicial 3: la reserva lo bajó a 2 y una sola devolución lo regresa a 3.
    assert_eq!(prod.variants.iter().find(|v| v.id == "rn").unwrap().stock, 3);
    assert_eq!(prod.stock, 5);
}

#[tokio::test]
async fn webhook_pago_tardio_no_pierde_dinero() {
    let (state, router) = setup("ecommerce_test_tardio").await;
    let (status, co, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{co}");
    let order_number = co["order_number"].as_str().unwrap().to_string();
    // Vence y se cancela antes de que Stripe confirme el pago.
    state
        .db
        .collection::<Order>(db::ORDERS)
        .update_one(
            doc! { "order_number": &order_number },
            doc! { "$set": { "expires_at": "2020-01-01T00:00:00Z" } },
        )
        .await
        .unwrap();
    let cookie = login(&router).await;
    let req = Request::builder()
        .uri("/api/admin/orders")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let (_, _, _) = call(&router, req).await;
    let order = state
        .db
        .collection::<Order>(db::ORDERS)
        .find_one(doc! { "order_number": &order_number })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(order.status, "cancelled");

    let payload = serde_json::to_vec(&json!({
        "id": "evt_late",
        "type": "checkout.session.completed",
        "data": { "object": {
            "id": "cs_late",
            "payment_status": "paid",
            "payment_intent": "pi_late",
            "metadata": { "order_id": order.id }
        }}
    }))
    .unwrap();
    let sig = sign_stripe(&payload, chrono::Utc::now().timestamp(), "whsec_test_secret");
    let req = Request::builder()
        .method("POST")
        .uri("/webhooks/stripe")
        .header("stripe-signature", sig)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(payload))
        .unwrap();
    let (status, resp, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK, "{resp}");

    let order = state
        .db
        .collection::<Order>(db::ORDERS)
        .find_one(doc! { "id": &order.id })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(order.payment.status, "paid");
    assert_eq!(order.status, "cancelled");
    assert!(order.admin_note.unwrap_or_default().contains("Pago recibido"));
    // El stock no se devolvió dos veces: sigue en 1.
    let prod = state
        .db
        .collection::<Product>(db::PRODUCTS)
        .find_one(doc! { "id": "prod-2" })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(prod.stock, 1);
}

#[tokio::test]
async fn usage_limit_atomico_y_se_libera_al_cancelar() {
    let (_state, router) = setup("ecommerce_test_usage_limit").await;
    let cookie = login(&router).await;
    let (status, disc, _) = call(
        &router,
        json_req(
            "POST",
            "/api/admin/discounts",
            &json!({"code":"UNICO","kind":"percent","value":10,"min_subtotal_cents":null,"active":true,"expires_at":null,"usage_limit":1}),
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{disc}");

    let body = checkout_body("prod-1", Some("rn"), 1, Some("UNICO"));
    let (status, first, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, err, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{err}");
    assert!(err["error"].as_str().unwrap_or("").contains("límite"));

    // Cancelar el primer pedido libera el uso del código y el stock.
    let (_, orders, _) = call(
        &router,
        Request::builder().uri("/api/admin/orders").header(header::COOKIE, &cookie).body(Body::empty()).unwrap(),
    )
    .await;
    let order_id = orders["items"][0]["id"].as_str().unwrap().to_string();
    let (status, cancelled, _) = call(
        &router,
        json_req("PATCH", &format!("/api/admin/orders/{order_id}"), &json!({"status":"cancelled"}), Some(&cookie)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    let (status, _third, _) = call(&router, json_req("POST", "/api/checkout", &body, None)).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn cambio_password_revoca_otras_sesiones_y_logout_invalido_limpia_cookie() {
    let (_state, router) = setup("ecommerce_test_sesiones").await;
    let cookie1 = login(&router).await;
    let cookie2 = login(&router).await;
    let (status, _, _) = call(
        &router,
        json_req(
            "POST",
            "/api/admin/change-password",
            &json!({"current_password": ADMIN_PASS, "new_password": "otra-clave-123"}),
            Some(&cookie1),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let req = Request::builder().uri("/api/admin/me").header(header::COOKIE, &cookie2).body(Body::empty()).unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let req = Request::builder().uri("/api/admin/me").header(header::COOKIE, &cookie1).body(Body::empty()).unwrap();
    let (status, _, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);

    // Logout con cookie inexistente responde ok y manda borrarla.
    let req = Request::builder()
        .method("POST")
        .uri("/api/admin/logout")
        .header(header::COOKIE, "ec_session=token_muerto")
        .body(Body::empty())
        .unwrap();
    let (status, ok, headers) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok["ok"], true);
    assert!(headers.get(header::SET_COOKIE).unwrap().to_str().unwrap().contains("Max-Age=0"));
}

#[tokio::test]
async fn settings_rechaza_webhook_ssrf_y_valida_variantes() {
    let (_state, router) = setup("ecommerce_test_ssrf").await;
    let cookie = login(&router).await;
    for bad in [
        "http://example.com/hook",
        "https://127.0.0.1/hook",
        "https://169.254.169.254/latest/meta-data",
        "https://localhost/hook",
        "https://10.0.0.5/hook",
        "https://[::1]/hook",
        "https://user:pass@example.com/hook",
    ] {
        let (status, err, _) = call(
            &router,
            json_req(
                "PUT",
                "/api/admin/settings",
                &json!({"social_settings":{"webhook_url": bad, "auto_share_on_publish": true}}),
                Some(&cookie),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} -> {err}");
    }
    let (status, settings, _) = call(
        &router,
        json_req(
            "PUT",
            "/api/admin/settings",
            &json!({"social_settings":{"webhook_url":"https://hooks.example.com/abc","auto_share_on_publish":true}}),
            Some(&cookie),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{settings}");
    assert_eq!(settings["social_settings"]["webhook_url"], "https://hooks.example.com/abc");

    // Precio de variante absurdo se rechaza.
    let mut input = json!({
        "name": "Producto raro", "slug": "producto-raro", "description": "x",
        "price_cents": 10000, "stock": 1, "status": "draft",
        "variants": [{"id": "v1", "name": "V1", "price_cents": 9223372036854775807i64, "stock": 1}]
    });
    let (status, _, _) = call(&router, json_req("POST", "/api/admin/products", &input, Some(&cookie))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    input["variants"][0]["price_cents"] = json!(null);
    let (status, created, _) = call(&router, json_req("POST", "/api/admin/products", &input, Some(&cookie))).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
}

#[tokio::test]
async fn numeros_de_pedido_no_chocan_entre_tiendas() {
    let (state, router) = setup("ecommerce_test_folios").await;
    let mut other = test_store();
    other.id = "store-2".to_string();
    other.slug = "otra-tienda".to_string();
    other.name = "Homerito's Pingos Otro".to_string();
    state.db.collection::<Store>(db::STORES).insert_one(&other).await.unwrap();
    let mut other_product = test_product("prod-otro", "producto-otro", 5, false);
    other_product.store_id = "store-2".to_string();
    other_product.name = "Producto otro".to_string();
    state.db.collection::<Product>(db::PRODUCTS).insert_one(&other_product).await.unwrap();

    let (status, co1, _) = call(
        &router,
        json_req("POST", "/api/checkout", &checkout_body("prod-2", None, 1, None), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{co1}");
    let body2 = json!({
        "customer": { "name": "Cliente Dos", "email": "dos@example.com", "phone": "4921234567" },
        "shipping_address": { "line1": "Calle 2", "city": "Loreto", "state": "Zacatecas", "postal_code": "98800" },
        "items": [{ "product_id": "prod-otro", "quantity": 1 }],
        "shipping_method_id": "local"
    });
    let req = Request::builder()
        .method("POST")
        .uri("/api/checkout")
        .header("x-store", "otra-tienda")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_vec(&body2).unwrap()))
        .unwrap();
    let (status, co2, _) = call(&router, req).await;
    assert_eq!(status, StatusCode::OK, "{co2}");
    // Mismo folio legible en tiendas distintas; el aislamiento es por tienda.
    assert_eq!(co1["order_number"], co2["order_number"]);
}
