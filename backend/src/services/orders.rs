use futures::TryStreamExt;
use mongodb::bson::doc;
use mongodb::options::ReturnDocument;

use crate::auth::normalize_email;
use crate::db;
use crate::error::{db_error, AppError, AppResult};
use crate::models::{
    CheckoutInput, CheckoutItemInput, CheckoutResponse, Discount, Fulfillment, Order, OrderCustomer,
    OrderItem, OrderPayment, OrderShippingMethod, Product, ShippingAddress, Store,
};
use crate::services::{email, payments};
use crate::AppState;

pub const PENDING_PAYMENT: &str = "pending_payment";
pub const PAID: &str = "paid";
pub const PROCESSING: &str = "processing";
pub const SHIPPED: &str = "shipped";
pub const DELIVERED: &str = "delivered";
pub const CANCELLED: &str = "cancelled";

pub fn valid_status(status: &str) -> bool {
    matches!(
        status,
        PENDING_PAYMENT | PAID | PROCESSING | SHIPPED | DELIVERED | CANCELLED
    )
}

pub async fn load_store_by_id(state: &AppState, store_id: &str) -> AppResult<Store> {
    state
        .db
        .collection::<Store>(db::STORES)
        .find_one(doc! { "id": store_id })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)
}

fn validate_customer(customer: &OrderCustomer) -> AppResult<OrderCustomer> {
    let name = customer.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(AppError::InvalidData("Escribe el nombre de quien recibe.".to_string()));
    }
    let email = normalize_email(&customer.email)?;
    let phone = customer.phone.trim().chars().take(30).collect::<String>();
    if phone.chars().filter(|c| c.is_ascii_digit()).count() < 10 {
        return Err(AppError::InvalidData(
            "Escribe un teléfono de contacto a 10 dígitos.".to_string(),
        ));
    }
    Ok(OrderCustomer { name, email, phone })
}

fn validate_address(address: &ShippingAddress) -> AppResult<ShippingAddress> {
    let check = |value: &str, label: &str, max: usize| -> AppResult<String> {
        let v = value.trim().to_string();
        if v.chars().count() < 2 || v.chars().count() > max {
            return Err(AppError::InvalidData(format!("Revisa {label}.")));
        }
        Ok(v)
    };
    let line1 = check(&address.line1, "la calle y número", 180)?;
    let city = check(&address.city, "la ciudad", 100)?;
    let state_name = check(&address.state, "el estado", 100)?;
    let postal_code = address.postal_code.trim().to_string();
    if postal_code.len() != 5 || !postal_code.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::InvalidData(
            "El código postal debe tener 5 dígitos.".to_string(),
        ));
    }
    let country = if address.country.trim().is_empty() {
        "MX".to_string()
    } else {
        address.country.trim().to_uppercase()
    };
    if country.len() > 2 {
        return Err(AppError::InvalidData("El país debe ser de dos letras (MX).".to_string()));
    }
    let opt_text = |value: &Option<String>, max: usize| -> Option<String> {
        value
            .as_ref()
            .map(|s| s.trim().chars().take(max).collect::<String>())
            .filter(|s| !s.is_empty())
    };
    Ok(ShippingAddress {
        line1,
        line2: opt_text(&address.line2, 200),
        city,
        state: state_name,
        postal_code,
        country,
        references: opt_text(&address.references, 300),
    })
}

pub fn validate_discount_code_shape(code: &str) -> AppResult<String> {
    let clean = code.trim().to_uppercase();
    if clean.len() < 3 || clean.len() > 32 || !clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(AppError::InvalidData(
            "El código debe tener entre 3 y 32 caracteres (letras, números, guion).".to_string(),
        ));
    }
    Ok(clean)
}

pub fn compute_discount(discount: &Discount, subtotal_cents: i64) -> AppResult<i64> {
    if !discount.active {
        return Err(AppError::InvalidData("El código de descuento no está activo.".to_string()));
    }
    if let Some(expires) = &discount.expires_at {
        if !expires.trim().is_empty() {
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(expires) {
                if dt.with_timezone(&chrono::Utc) <= chrono::Utc::now() {
                    return Err(AppError::InvalidData("El código de descuento ya venció.".to_string()));
                }
            }
        }
    }
    if let Some(limit) = discount.usage_limit {
        if discount.used_count >= limit {
            return Err(AppError::InvalidData("El código de descuento ya alcanzó su límite de usos.".to_string()));
        }
    }
    if let Some(min) = discount.min_subtotal_cents {
        if subtotal_cents < min {
            return Err(AppError::InvalidData(format!(
                "El código aplica en compras desde {}.",
                email::format_mxn(min)
            )));
        }
    }
    let raw = match discount.kind.as_str() {
        "percent" => ((subtotal_cents as i128 * discount.value as i128) + 50) / 100,
        "fixed" => discount.value as i128,
        _ => return Err(AppError::InvalidData("Tipo de descuento inválido.".to_string())),
    };
    Ok(raw.clamp(0, subtotal_cents as i128) as i64)
}

fn merge_items(items: &[CheckoutItemInput]) -> AppResult<Vec<CheckoutItemInput>> {
    if items.is_empty() {
        return Err(AppError::InvalidData("Tu carrito está vacío.".to_string()));
    }
    if items.len() > 50 {
        return Err(AppError::InvalidData("El carrito tiene demasiados artículos.".to_string()));
    }
    let mut merged: Vec<CheckoutItemInput> = Vec::new();
    for item in items {
        let product_id = item.product_id.trim().to_string();
        if product_id.is_empty() || item.quantity < 1 || item.quantity > 99 {
            return Err(AppError::InvalidData("Revisa las cantidades del carrito.".to_string()));
        }
        let variant = item.variant_id.as_ref().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        if let Some(existing) = merged.iter_mut().find(|m| {
            m.product_id == product_id
                && m.variant_id.as_deref().unwrap_or("") == variant.as_deref().unwrap_or("")
        }) {
            existing.quantity += item.quantity;
            if existing.quantity > 99 {
                return Err(AppError::InvalidData("La cantidad máxima por artículo es 99.".to_string()));
            }
        } else {
            merged.push(CheckoutItemInput {
                product_id,
                variant_id: variant,
                quantity: item.quantity,
            });
        }
    }
    Ok(merged)
}

async fn reserve_stock(state: &AppState, store_id: &str, product: &Product, variant_id: Option<&str>, qty: i64) -> AppResult<()> {
    let coll = state.db.collection::<Product>(db::PRODUCTS);
    let result = if let Some(variant_id) = variant_id {
        coll.update_one(
            doc! {
                "id": &product.id,
                "store_id": store_id,
                "variants": { "$elemMatch": { "id": variant_id, "stock": { "$gte": qty } } }
            },
            doc! { "$inc": { "stock": -qty, "variants.$.stock": -qty } },
        )
        .await
    } else {
        coll.update_one(
            doc! { "id": &product.id, "store_id": store_id, "stock": { "$gte": qty } },
            doc! { "$inc": { "stock": -qty } },
        )
        .await
    }
    .map_err(db_error)?;
    if result.matched_count == 0 {
        return Err(AppError::Conflict(format!(
            "Ya no hay stock suficiente de «{}». Actualiza tu carrito.",
            product.name
        )));
    }
    Ok(())
}

async fn restore_stock(state: &AppState, store_id: &str, item: &OrderItem) -> AppResult<()> {
    let coll = state.db.collection::<Product>(db::PRODUCTS);
    if let Some(variant_id) = &item.variant_id {
        coll.update_one(
            doc! { "id": &item.product_id, "store_id": store_id, "variants.id": variant_id },
            doc! { "$inc": { "stock": item.quantity, "variants.$.stock": item.quantity } },
        )
        .await
        .map_err(db_error)?;
    } else {
        coll.update_one(
            doc! { "id": &item.product_id, "store_id": store_id },
            doc! { "$inc": { "stock": item.quantity } },
        )
        .await
        .map_err(db_error)?;
    }
    Ok(())
}

async fn restore_order_stock(state: &AppState, order: &Order) -> AppResult<()> {
    for item in &order.items {
        if let Err(err) = restore_stock(state, &order.store_id, item).await {
            eprintln!("[stock] no se pudo restaurar stock de {}: {err}", item.name);
        }
    }
    Ok(())
}

async fn release_discount_usage(state: &AppState, store_id: &str, code: &str) {
    let _ = state
        .db
        .collection::<Discount>(db::DISCOUNTS)
        .update_one(
            doc! { "store_id": store_id, "code": code, "used_count": { "$gt": 0 } },
            doc! { "$inc": { "used_count": -1i64 } },
        )
        .await;
}

/// Expira pedidos pendientes cuya reserva ya venció (lazy, sin job externo).
pub async fn expire_stale_orders(state: &AppState, store_id: &str) -> AppResult<()> {
    let now = db::now_iso();
    let stale: Vec<Order> = state
        .db
        .collection::<Order>(db::ORDERS)
        .find(doc! {
            "store_id": store_id,
            "status": PENDING_PAYMENT,
            "expires_at": { "$ne": null, "$lte": &now }
        })
        .await
        .map_err(db_error)?
        .try_collect()
        .await
        .map_err(db_error)?;
    for order in stale {
        if let Err(err) = expire_pending_order(state, &order.id).await {
            eprintln!("[orders] no se pudo expirar {}: {err}", order.order_number);
        }
    }
    Ok(())
}

/// Crea el pedido, reserva stock y abre la sesión de pago (Stripe o sandbox).
pub async fn create_order(state: &AppState, store: &Store, input: CheckoutInput) -> AppResult<CheckoutResponse> {
    let provider = payments::active_provider(&state.config)?;
    expire_stale_orders(state, &store.id).await?;
    let customer = validate_customer(&input.customer)?;
    let shipping_address = validate_address(&input.shipping_address)?;
    let merged_items = merge_items(&input.items)?;

    let products_coll = state.db.collection::<Product>(db::PRODUCTS);
    let mut order_items: Vec<OrderItem> = Vec::new();
    let mut reserved: Vec<(Product, Option<String>, i64)> = Vec::new();
    let mut subtotal_cents: i64 = 0;

    for line in &merged_items {
        let product = products_coll
            .find_one(doc! { "id": &line.product_id, "store_id": &store.id, "status": "active" })
            .await
            .map_err(db_error)?
            .ok_or_else(|| AppError::InvalidData("Un producto de tu carrito ya no está disponible.".to_string()))?;

        let (variant_id, variant_name, unit_price, sku, available) = match &line.variant_id {
            Some(vid) => {
                let variant = product
                    .variants
                    .iter()
                    .find(|v| &v.id == vid)
                    .ok_or_else(|| AppError::InvalidData(format!("La variante seleccionada de «{}» ya no existe.", product.name)))?;
                (
                    Some(variant.id.clone()),
                    Some(variant.name.clone()),
                    variant.price_cents.unwrap_or(product.price_cents),
                    variant.sku.clone().or(product.sku.clone()),
                    variant.stock,
                )
            }
            None => {
                if !product.variants.is_empty() {
                    return Err(AppError::InvalidData(format!(
                        "Selecciona una variante para «{}».",
                        product.name
                    )));
                }
                (None, None, product.price_cents, product.sku.clone(), product.stock)
            }
        };
        if available < line.quantity {
            return Err(AppError::Conflict(format!(
                "Ya no hay stock suficiente de «{}». Actualiza tu carrito.",
                product.name
            )));
        }
        let line_total = unit_price
            .checked_mul(line.quantity)
            .ok_or_else(|| AppError::InvalidData("El monto del pedido es demasiado grande.".to_string()))?;
        subtotal_cents = subtotal_cents
            .checked_add(line_total)
            .ok_or_else(|| AppError::InvalidData("El monto del pedido es demasiado grande.".to_string()))?;
        order_items.push(OrderItem {
            product_id: product.id.clone(),
            variant_id,
            name: product.name.clone(),
            variant_name,
            slug: product.slug.clone(),
            sku: sku.or(product.sku.clone()),
            image: product.images.first().cloned(),
            unit_price_cents: unit_price,
            quantity: line.quantity,
            line_total_cents: line_total,
        });
        reserved.push((product, line.variant_id.clone(), line.quantity));
    }

    let mut discount_cents: i64 = 0;
    let mut discount_code: Option<String> = None;
    let mut discount_claimed = false;
    if let Some(code) = input.discount_code.as_ref().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        let normalized = code.to_uppercase();
        let discount = state
            .db
            .collection::<Discount>(db::DISCOUNTS)
            .find_one(doc! { "store_id": &store.id, "code": &normalized })
            .await
            .map_err(db_error)?
            .ok_or_else(|| AppError::InvalidData("El código de descuento no es válido.".to_string()))?;
        discount_cents = compute_discount(&discount, subtotal_cents)?;
        let filter = if discount.usage_limit.is_some() {
            doc! {
                "id": &discount.id,
                "store_id": &store.id,
                "$or": [
                    { "usage_limit": null },
                    { "$expr": { "$lt": ["$used_count", "$usage_limit"] } }
                ]
            }
        } else {
            doc! { "id": &discount.id, "store_id": &store.id }
        };
        let claimed = state
            .db
            .collection::<Discount>(db::DISCOUNTS)
            .find_one_and_update(filter, doc! { "$inc": { "used_count": 1i64 } })
            .return_document(ReturnDocument::After)
            .await
            .map_err(db_error)?;
        if claimed.is_none() {
            return Err(AppError::InvalidData(
                "El código de descuento ya alcanzó su límite de usos.".to_string(),
            ));
        }
        discount_claimed = true;
        discount_code = Some(discount.code.clone());
    }

    let method = store
        .shipping_methods
        .iter()
        .find(|m| m.id == input.shipping_method_id)
        .ok_or_else(|| AppError::InvalidData("Selecciona un método de envío válido.".to_string()))?;
    let free = method
        .free_threshold_cents
        .map(|threshold| subtotal_cents >= threshold)
        .unwrap_or(false);
    let shipping_cents = if free { 0 } else { method.price_cents.max(0) };

    let base_cents = subtotal_cents
        .saturating_sub(discount_cents)
        .saturating_add(shipping_cents);
    let (total_cents, tax_cents) = if store.tax_included && store.tax_rate > 0.0 {
        let tax = ((base_cents as f64) * store.tax_rate / (1.0 + store.tax_rate)).round() as i64;
        (base_cents, tax)
    } else if store.tax_rate > 0.0 {
        let tax = ((base_cents as f64) * store.tax_rate).round() as i64;
        (base_cents.saturating_add(tax), tax)
    } else {
        (base_cents, 0)
    };

    let order_id = db::new_id();
    let order_number = db::next_order_number(&state.db, store).await?;
    let order_token = crate::auth::new_token("ot");
    let now = db::now_iso();
    let expires_at = (chrono::Utc::now()
        + chrono::Duration::minutes(state.config.order_reservation_minutes.max(1)))
    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    // Reserva atómica de stock; si una línea falla, se devuelve lo ya reservado.
    for (idx, (product, variant_id, qty)) in reserved.iter().enumerate() {
        if let Err(err) = reserve_stock(state, &store.id, product, variant_id.as_deref(), *qty).await {
            for (prev_product, prev_variant, prev_qty) in &reserved[..idx] {
                let item = OrderItem {
                    product_id: prev_product.id.clone(),
                    variant_id: prev_variant.clone(),
                    name: prev_product.name.clone(),
                    variant_name: None,
                    slug: prev_product.slug.clone(),
                    sku: None,
                    image: None,
                    unit_price_cents: prev_product.price_cents,
                    quantity: *prev_qty,
                    line_total_cents: 0,
                };
                let _ = restore_stock(state, &store.id, &item).await;
            }
            if discount_claimed {
                if let Some(code) = &discount_code {
                    release_discount_usage(state, &store.id, code).await;
                }
            }
            return Err(err);
        }
    }

    let order = Order {
        id: order_id,
        store_id: store.id.clone(),
        order_number,
        order_token,
        customer,
        shipping_address,
        items: order_items,
        subtotal_cents,
        discount_cents,
        discount_code: discount_code.clone(),
        shipping_cents,
        tax_cents,
        total_cents,
        currency: store.currency.clone(),
        shipping_method: OrderShippingMethod {
            id: method.id.clone(),
            name: method.name.clone(),
        },
        shipping_method_id: method.id.clone(),
        status: PENDING_PAYMENT.to_string(),
        payment: OrderPayment {
            provider: provider.clone(),
            status: "pending".to_string(),
            stripe_session_id: None,
            stripe_payment_intent: None,
            paid_at: None,
        },
        fulfillment: Fulfillment::default(),
        customer_note: input
            .customer_note
            .as_ref()
            .map(|s| s.trim().chars().take(1000).collect::<String>())
            .filter(|s| !s.is_empty()),
        admin_note: None,
        created_at: now.clone(),
        updated_at: now,
        paid_at: None,
        expires_at: Some(expires_at),
        stock_reserved: true,
        stock_restored: false,
    };

    if let Err(err) = state.db.collection::<Order>(db::ORDERS).insert_one(&order).await {
        let _ = restore_order_stock(state, &order).await;
        if discount_claimed {
            if let Some(code) = &discount_code {
                release_discount_usage(state, &store.id, code).await;
            }
        }
        return Err(db_error(err));
    }

    let redirect_url = match provider.as_str() {
        "sandbox" => format!(
            "{}/checkout/simulado?order={}&token={}",
            state.config.storefront_base_url, order.order_number, order.order_token
        ),
        "stripe" => match payments::create_stripe_checkout(&state.config, store, &order).await {
            Ok(session) => {
                state
                    .db
                    .collection::<Order>(db::ORDERS)
                    .update_one(
                        doc! { "id": &order.id, "store_id": &store.id },
                        doc! { "$set": { "payment.stripe_session_id": &session.id, "updated_at": db::now_iso() } },
                    )
                    .await
                    .map_err(db_error)?;
                session.url
            }
            Err(err) => {
                cancel_order(state, &order, Some("failed"), &[PENDING_PAYMENT]).await?;
                return Err(err);
            }
        },
        _ => unreachable!("proveedor validado por active_provider"),
    };

    Ok(CheckoutResponse {
        order_number: order.order_number,
        order_token: order.order_token,
        subtotal_cents: order.subtotal_cents,
        discount_cents: order.discount_cents,
        shipping_cents: order.shipping_cents,
        tax_cents: order.tax_cents,
        total_cents: order.total_cents,
        currency: order.currency,
        payment_provider: provider,
        redirect_url,
    })
}

/// Marca pagado un pedido pendiente (idempotente) y manda los correos.
pub async fn mark_order_paid(
    state: &AppState,
    order_id: &str,
    stripe_session_id: Option<&str>,
    stripe_payment_intent: Option<&str>,
) -> AppResult<Order> {
    let coll = state.db.collection::<Order>(db::ORDERS);
    let Some(order) = coll.find_one(doc! { "id": order_id }).await.map_err(db_error)? else {
        return Err(AppError::NotFound);
    };
    if order.status == PAID && order.payment.status == "paid" {
        return Ok(order);
    }
    if order.status != PENDING_PAYMENT {
        return Err(AppError::Conflict("El pedido ya no está pendiente de pago.".to_string()));
    }
    let now = db::now_iso();
    let mut set_doc = doc! {
        "status": PAID,
        "payment.status": "paid",
        "payment.paid_at": &now,
        "paid_at": &now,
        "updated_at": &now,
    };
    if let Some(sid) = stripe_session_id {
        set_doc.insert("payment.stripe_session_id", sid);
    }
    if let Some(pi) = stripe_payment_intent {
        set_doc.insert("payment.stripe_payment_intent", pi);
    }
    let updated = coll
        .find_one_and_update(
            doc! { "id": order_id, "store_id": &order.store_id, "status": PENDING_PAYMENT },
            doc! { "$set": set_doc },
        )
        .return_document(ReturnDocument::After)
        .await
        .map_err(db_error)?;
    let Some(order) = updated else {
        let current = coll.find_one(doc! { "id": order_id }).await.map_err(db_error)?;
        if let Some(current) = current {
            if current.status == PAID && current.payment.status == "paid" {
                return Ok(current);
            }
        }
        return Err(AppError::Conflict("El pedido ya no está pendiente de pago.".to_string()));
    };
    let store = load_store_by_id(state, &order.store_id).await?;
    email::send_new_order_notifications(state, &store, &order).await?;
    Ok(order)
}

/// Marca pagado un pedido que llegó tarde (cancelado/vencido) sin devolver stock
/// dos veces; deja nota para que el admin decida reembolso o reenvío.
pub async fn mark_late_payment(
    state: &AppState,
    order_id: &str,
    stripe_session_id: Option<&str>,
    stripe_payment_intent: Option<&str>,
) -> AppResult<()> {
    let coll = state.db.collection::<Order>(db::ORDERS);
    let Some(order) = coll.find_one(doc! { "id": order_id }).await.map_err(db_error)? else {
        return Ok(());
    };
    if order.payment.status == "paid" {
        return Ok(());
    }
    let now = db::now_iso();
    let note = match order.admin_note.as_deref().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        Some(prev) => format!(
            "{prev}\n[{now}] Pago recibido después de cancelar/expirar el pedido; revisa reembolso o reenvío."
        ),
        None => format!(
            "[{now}] Pago recibido después de cancelar/expirar el pedido; revisa reembolso o reenvío."
        ),
    };
    let mut set_doc = doc! {
        "payment.status": "paid",
        "payment.paid_at": &now,
        "paid_at": &now,
        "admin_note": note,
        "updated_at": &now,
    };
    if let Some(sid) = stripe_session_id {
        set_doc.insert("payment.stripe_session_id", sid);
    }
    if let Some(pi) = stripe_payment_intent {
        set_doc.insert("payment.stripe_payment_intent", pi);
    }
    coll.update_one(
        doc! { "id": order_id, "store_id": &order.store_id, "payment.status": { "$ne": "paid" } },
        doc! { "$set": set_doc },
    )
    .await
    .map_err(db_error)?;
    let store = load_store_by_id(state, &order.store_id).await?;
    let owner_to = if !state.config.notify_email.is_empty() {
        state.config.notify_email.clone()
    } else {
        store.email.clone()
    };
    if !owner_to.is_empty() {
        let html = email::owner_notification_html(&store, &order, &state.config.admin_base_url);
        let subject = format!("Pago tardío {} · {}", order.order_number, store.name);
        let _ = email::enqueue_and_send(
            state,
            &store,
            "owner_late_payment",
            &owner_to,
            &subject,
            &html,
            Some(&order.id),
        )
        .await;
    }
    Ok(())
}

/// Cancela un pedido de forma atómica: reclama la transición y devuelve stock
/// exactamente una vez. Si el pedido ya estaba cancelado devuelve el actual.
pub async fn cancel_order(
    state: &AppState,
    order: &Order,
    payment_status: Option<&str>,
    allowed_statuses: &[&str],
) -> AppResult<Order> {
    let coll = state.db.collection::<Order>(db::ORDERS);
    let statuses: Vec<String> = allowed_statuses.iter().map(|s| s.to_string()).collect();
    let now = db::now_iso();
    let mut set_doc = doc! {
        "status": CANCELLED,
        "updated_at": &now,
        "stock_restored": true,
    };
    if let Some(ps) = payment_status {
        set_doc.insert("payment.status", ps);
    }
    let updated = coll
        .find_one_and_update(
            doc! {
                "id": &order.id,
                "store_id": &order.store_id,
                "status": { "$in": statuses },
                "stock_reserved": true,
                "stock_restored": false
            },
            doc! { "$set": set_doc },
        )
        .return_document(ReturnDocument::After)
        .await
        .map_err(db_error)?;
    if let Some(updated) = updated {
        if let Err(err) = restore_order_stock(state, &updated).await {
            eprintln!("[stock] error restaurando pedido {}: {err}", updated.order_number);
        }
        if let Some(code) = &updated.discount_code {
            release_discount_usage(state, &order.store_id, code).await;
        }
        return Ok(updated);
    }
    let current = coll
        .find_one(doc! { "id": &order.id, "store_id": &order.store_id })
        .await
        .map_err(db_error)?;
    match current {
        Some(current) if current.status == CANCELLED => Ok(current),
        Some(_) => Err(AppError::Conflict(
            "El pedido cambió de estado; recarga e intenta de nuevo.".to_string(),
        )),
        None => Err(AppError::NotFound),
    }
}

pub async fn expire_pending_order(state: &AppState, order_id: &str) -> AppResult<()> {
    let coll = state.db.collection::<Order>(db::ORDERS);
    let Some(order) = coll.find_one(doc! { "id": order_id }).await.map_err(db_error)? else {
        return Ok(());
    };
    if order.status == PENDING_PAYMENT {
        cancel_order(state, &order, Some("expired"), &[PENDING_PAYMENT]).await?;
    }
    Ok(())
}

pub async fn load_order_by_number_for_store(
    state: &AppState,
    store_id: &str,
    order_number: &str,
) -> AppResult<Option<Order>> {
    state
        .db
        .collection::<Order>(db::ORDERS)
        .find_one(doc! { "store_id": store_id, "order_number": order_number })
        .await
        .map_err(db_error)
}
