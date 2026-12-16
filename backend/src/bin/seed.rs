use std::path::PathBuf;

use base64::Engine;
use ecommerce_core_backend::auth;
use ecommerce_core_backend::config::Config;
use ecommerce_core_backend::db;
use ecommerce_core_backend::error::{db_error, AppError, AppResult};
use ecommerce_core_backend::models::*;
use ecommerce_core_backend::services::orders;
use ecommerce_core_backend::AppState;
use mongodb::bson::doc;

fn asset_path(filename: &str) -> Option<PathBuf> {
    let base = std::env::var("SEED_ASSETS_DIR").unwrap_or_else(|_| "seed-assets".to_string());
    let candidates = [
        PathBuf::from(&base).join(filename),
        PathBuf::from("../seed-assets").join(filename),
        PathBuf::from("seed-assets").join(filename),
        PathBuf::from("/home/yovick/workspaces/Business/ecommerce-core/seed-assets").join(filename),
    ];
    candidates.into_iter().find(|p| p.exists())
}

async fn ensure_media(state: &AppState, store_id: &str, filename: &str) -> AppResult<String> {
    let coll = state.db.collection::<MediaDoc>(db::MEDIA);
    if let Some(found) = coll
        .find_one(doc! { "store_id": store_id, "filename": filename })
        .await
        .map_err(db_error)?
    {
        return Ok(found.id);
    }
    let path = asset_path(filename).ok_or_else(|| {
        AppError::InvalidData(format!(
            "No se encontró seed-assets/{filename}. Corre el seed desde backend/ o define SEED_ASSETS_DIR."
        ))
    })?;
    let bytes = std::fs::read(&path).map_err(|e| AppError::InvalidData(e.to_string()))?;
    let content_type = if filename.ends_with(".webp") {
        "image/webp"
    } else if filename.ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let media = MediaDoc {
        id: db::new_id(),
        store_id: store_id.to_string(),
        filename: filename.to_string(),
        content_type: content_type.to_string(),
        size: bytes.len() as i64,
        data_b64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        created_at: db::now_iso(),
    };
    let id = media.id.clone();
    coll.insert_one(&media).await.map_err(db_error)?;
    Ok(id)
}

fn seed_policies() -> Policies {
    Policies {
        shipping: "Cada pieza se confecciona a mano bajo pedido. El tiempo de hechura es de 3 a 7 días hábiles antes de enviar. Enviamos a todo México con paquetería nacional (3 a 6 días hábiles adicionales). En Loreto, Zacatecas, coordinamos entrega local por WhatsApp. Al confirmarse el envío recibirás por correo tu número de guía para rastrear tu pedido.".to_string(),
        returns: "Al ser piezas hechas a mano y por encargo, revisamos cada ropón antes de enviarlo. Si tu pedido llega dañado o no corresponde a lo que pediste, escríbenos por WhatsApp dentro de los 5 días naturales siguientes a la entrega con fotografías; lo reponemos o acordamos la devolución. No aplican cambios por talla si la pieza ya fue usada en la ceremonia. Los gastos de envío de una devolución por daño corren por nuestra cuenta.".to_string(),
        privacy: "Homerito's Pingos utiliza tus datos personales (nombre, teléfono, correo y dirección de entrega) únicamente para preparar, cobrar y enviar tu pedido, y para avisarte sobre su estado. No vendemos ni compartimos tus datos con terceros ajenos a la operación de la tienda; los pagos se procesan con Stripe y nunca almacenamos los datos de tu tarjeta. Puedes solicitar el acceso, corrección o eliminación de tus datos escribiendo a nuestro correo de contacto.".to_string(),
        terms: "Los precios se muestran en pesos mexicanos (MXN) e incluyen IVA. Los pedidos se preparan una vez confirmado el pago. Las piezas son hechas a mano, por lo que pueden existir ligeras variaciones de encaje, color o detalles respecto a las fotografías de referencia. Las fotografías de esta tienda son de referencia mientras recibimos el catálogo fotográfico definitivo del taller. El uso de este sitio implica aceptar estas condiciones.".to_string(),
    }
}

fn seed_store(logo_url: String) -> Store {
    let now = db::now_iso();
    Store {
        id: db::new_id(),
        slug: "homeritos-pingos".to_string(),
        name: "Homerito's Pingos".to_string(),
        tagline: "Ropones de bautizo hechos a mano en Zacatecas".to_string(),
        description: "Homerito's Pingos es un taller familiar en Loreto, Zacatecas, dedicado a vestir con amor y elegancia a los pequeños en sus ceremonias especiales. Confeccionamos ropones de bautizo, ropa para Niño Dios y piezas de ceremonia a mano, cuidando cada encaje y costura para que el recuerdo dure generaciones.".to_string(),
        logo_url: Some(logo_url),
        email: "hola@homeritospingos.mx".to_string(),
        phone: "+52 492 000 0000".to_string(),
        whatsapp: Some("+52 492 000 0000".to_string()),
        address: "Avenida Independencia esquina Francisco García Salinas, Loreto, Zacatecas, 98800".to_string(),
        currency: "MXN".to_string(),
        tax_included: true,
        tax_rate: 0.16,
        announcement: Some("Envío gratis a todo México en compras desde $1,500 · Hecho a mano en Loreto, Zacatecas".to_string()),
        shipping_methods: vec![
            ShippingMethod {
                id: "estandar".to_string(),
                name: "Envío estándar".to_string(),
                description: Some("Paquetería nacional con número de guía".to_string()),
                price_cents: 18000,
                free_threshold_cents: Some(150000),
                estimated_days: Some("3 a 6 días hábiles".to_string()),
            },
            ShippingMethod {
                id: "local".to_string(),
                name: "Entrega en Loreto".to_string(),
                description: Some("Coordinamos la entrega por WhatsApp".to_string()),
                price_cents: 0,
                free_threshold_cents: None,
                estimated_days: Some("1 a 2 días".to_string()),
            },
        ],
        social_links: SocialLinks {
            facebook: Some("https://www.facebook.com/profile.php?id=100087053073873".to_string()),
            instagram: None,
            whatsapp: Some("https://wa.me/5214920000000".to_string()),
            tiktok: None,
        },
        policies: seed_policies(),
        social_settings: SocialSettings {
            facebook_page_id: None,
            instagram_business_id: None,
            webhook_url: None,
            auto_share_on_publish: true,
        },
        active: true,
        created_at: now.clone(),
        updated_at: now,
    }
}

struct SeedProduct<'a> {
    name: &'a str,
    slug: &'a str,
    description: &'a str,
    story: &'a str,
    price_cents: i64,
    compare_at_price_cents: Option<i64>,
    sku: &'a str,
    category_slug: &'a str,
    image: &'a str,
    tags: &'a [&'a str],
    featured: bool,
    variants: Vec<(&'a str, &'a str, i64)>,
}

fn seed_products() -> Vec<SeedProduct<'static>> {
    vec![
        SeedProduct {
            name: "Ropón de bautizo «Paz»",
            slug: "ropon-de-bautizo-paz",
            description: "Ropón blanco de lino y algodón con encaje bordado a mano, cuello redondo y mangas largas. Un clásico sereno para el día del bautizo.",
            story: "Pieza confeccionada en el taller de Loreto, Zacatecas. Cada encaje se coloca a mano y se remata con botones forrados.",
            price_cents: 189900,
            compare_at_price_cents: Some(219900),
            sku: "HP-PAZ-01",
            category_slug: "ropones-de-bautizo",
            image: "product-paz.webp",
            tags: &["bautizo", "hecho a mano", "edición limitada"],
            featured: true,
            variants: vec![("rn", "Recién nacido", 2), ("3m", "3 a 6 meses", 2), ("6m", "6 a 12 meses", 1)],
        },
        SeedProduct {
            name: "Ropón de bautizo «Luz»",
            slug: "ropon-de-bautizo-luz",
            description: "Ropón en tono marfil con capa de tul bordado y moño de raso. Ligero, romántico y cómodo para bebés de 3 a 12 meses.",
            story: "Inspirado en los ropones que pasan de generación en generación. El tul se pliega a mano y lleva un bordado floral en el ruedo.",
            price_cents: 215000,
            compare_at_price_cents: None,
            sku: "HP-LUZ-01",
            category_slug: "ropones-de-bautizo",
            image: "product-rosa.webp",
            tags: &["bautizo", "tul", "hecho a mano"],
            featured: true,
            variants: vec![("3m", "3 a 6 meses", 1), ("6m", "6 a 12 meses", 2)],
        },
        SeedProduct {
            name: "Ropón de bautizo «Encaje de la abuela»",
            slug: "ropon-de-bautizo-encaje-de-la-abuela",
            description: "Ropón de encaje calado con gorrito a juego y forro interior de algodón suave. Nuestra pieza más celebrada para ceremonias de gala.",
            story: "Recupera el detalle de los ropones antiguos: encaje calado, manga amplia y un gorrito que enmarca el rostro del bebé.",
            price_cents: 249000,
            compare_at_price_cents: Some(279000),
            sku: "HP-ENC-01",
            category_slug: "ropones-de-bautizo",
            image: "product-encaje.webp",
            tags: &["bautizo", "encaje", "edición limitada"],
            featured: true,
            variants: vec![("rn", "Recién nacido", 1), ("3m", "3 a 6 meses", 1)],
        },
        SeedProduct {
            name: "Ropón de bautizo «Cielo»",
            slug: "ropon-de-bautizo-cielo",
            description: "Ropón largo de espalda con encaje calado y caída fluida. Diseñado para que el bebé esté cómodo en la ceremonia y en las fotos.",
            story: "Una pieza de líneas suaves, con encaje en el remate y botonadura al hombro para vestir con calma.",
            price_cents: 179000,
            compare_at_price_cents: None,
            sku: "HP-CIE-01",
            category_slug: "ropones-de-bautizo",
            image: "hero-baby.webp",
            tags: &["bautizo", "clásico"],
            featured: false,
            variants: vec![("rn", "Recién nacido", 2), ("3m", "3 a 6 meses", 2)],
        },
        SeedProduct {
            name: "Ropón de Niño Dios «Divino Niño»",
            slug: "ropon-de-nino-dios-divino-nino",
            description: "Ropón para Niño Dios con encaje, capa y corona de hilo dorado. Disponible en 20 y 30 cm.",
            story: "Confeccionado con las mismas telas y remates que nuestros ropones de bautizo, para acompañar la tradición de la familia.",
            price_cents: 129000,
            compare_at_price_cents: None,
            sku: "HP-ND-01",
            category_slug: "nino-dios",
            image: "product-encaje.webp",
            tags: &["niño dios", "tradición", "hecho a mano"],
            featured: false,
            variants: vec![("20cm", "20 cm", 4), ("30cm", "30 cm", 2)],
        },
    ]
}

fn seed_categories() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("ropones-de-bautizo", "Ropones de bautizo", "Ropones hechos a mano para el día del bautizo."),
        ("nino-dios", "Niño Dios", "Ropones y accesorios para Niño Dios."),
        ("accesorios", "Accesorios", "Capias, moños y detalles para la ceremonia."),
    ]
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let email = match std::env::var("SEED_ADMIN_EMAIL") {
        Ok(v) if v.contains('@') => v.trim().to_lowercase(),
        _ => {
            eprintln!("Define SEED_ADMIN_EMAIL (correo del administrador) para sembrar la tienda.");
            std::process::exit(1);
        }
    };
    let password = match std::env::var("SEED_ADMIN_PASSWORD") {
        Ok(v) if v.len() >= 8 => v,
        _ => {
            eprintln!("Define SEED_ADMIN_PASSWORD (mínimo 8 caracteres) para sembrar la tienda.");
            std::process::exit(1);
        }
    };
    let config = Config::from_env();
    let database = match db::connect(&config).await {
        Ok(db) => db,
        Err(err) => {
            eprintln!("No se pudo conectar a MongoDB: {err}");
            std::process::exit(1);
        }
    };
    let state = AppState::new(database.clone(), config.clone());
    let slug = std::env::var("SEED_STORE_SLUG").unwrap_or_else(|_| "homeritos-pingos".to_string());

    // Tienda
    let existing_store = database
        .collection::<Store>(db::STORES)
        .find_one(doc! { "slug": &slug })
        .await
        .expect("consultar tienda");
    let store = if let Some(mut store) = existing_store {
        let logo_id = ensure_media(&state, &store.id, "logo.webp").await.unwrap_or_default();
        if store.logo_url.is_none() && !logo_id.is_empty() {
            store.logo_url = Some(format!("/media/{logo_id}"));
            let _ = database
                .collection::<Store>(db::STORES)
                .replace_one(doc! { "id": &store.id }, &store)
                .await;
        }
        store
    } else {
        let temp_id = db::new_id();
        let logo_id = ensure_media(&state, &temp_id, "logo.webp").await.expect("logo seed");
        let mut store = seed_store(format!("/media/{logo_id}"));
        store.id = temp_id.clone();
        store.slug = slug.clone();
        // Reasigna el media al id real de la tienda.
        let _ = database
            .collection::<MediaDoc>(db::MEDIA)
            .update_many(doc! { "store_id": &temp_id }, doc! { "$set": { "store_id": &store.id } })
            .await;
        database
            .collection::<Store>(db::STORES)
            .insert_one(&store)
            .await
            .expect("insertar tienda");
        store
    };
    println!("Tienda lista: {} ({})", store.name, store.slug);

    // Admin
    let existing_admin = database
        .collection::<Admin>(db::ADMINS)
        .find_one(doc! { "email": &email })
        .await
        .expect("consultar admin");
    if existing_admin.is_none() {
        let admin = Admin {
            id: db::new_id(),
            store_id: store.id.clone(),
            email: email.clone(),
            name: "Administración".to_string(),
            password_hash: auth::hash_password(&password).expect("hash password"),
            role: "owner".to_string(),
            active: true,
            created_at: db::now_iso(),
        };
        database
            .collection::<Admin>(db::ADMINS)
            .insert_one(&admin)
            .await
            .expect("insertar admin");
        println!("Admin creado: {email}");
    } else {
        println!("Admin ya existía: {email} (no se modificó su contraseña)");
    }

    // Categorías
    let mut category_ids: std::collections::HashMap<String, (String, String)> = std::collections::HashMap::new();
    for (position, (cat_slug, cat_name, cat_desc)) in seed_categories().into_iter().enumerate() {
        let existing = database
            .collection::<Category>(db::CATEGORIES)
            .find_one(doc! { "store_id": &store.id, "slug": cat_slug })
            .await
            .expect("consultar categoría");
        let category = if let Some(mut c) = existing {
            c.name = cat_name.to_string();
            c.description = Some(cat_desc.to_string());
            c.active = true;
            c.updated_at = db::now_iso();
            database
                .collection::<Category>(db::CATEGORIES)
                .replace_one(doc! { "id": &c.id }, &c)
                .await
                .expect("actualizar categoría");
            c
        } else {
            let now = db::now_iso();
            let c = Category {
                id: db::new_id(),
                store_id: store.id.clone(),
                name: cat_name.to_string(),
                slug: cat_slug.to_string(),
                description: Some(cat_desc.to_string()),
                position: position as i64,
                active: true,
                created_at: now.clone(),
                updated_at: now,
            };
            database
                .collection::<Category>(db::CATEGORIES)
                .insert_one(&c)
                .await
                .expect("insertar categoría");
            c
        };
        category_ids.insert(category.slug.clone(), (category.id.clone(), category.name.clone()));
    }

    // Productos
    let mut product_ids: std::collections::HashMap<String, Product> = std::collections::HashMap::new();
    for sp in seed_products() {
        let image_id = ensure_media(&state, &store.id, sp.image).await.expect("media producto");
        let (cat_id, cat_name) = category_ids
            .get(sp.category_slug)
            .cloned()
            .unwrap_or_else(|| (String::new(), String::new()));
        let variants: Vec<Variant> = sp
            .variants
            .iter()
            .map(|(id, name, stock)| Variant {
                id: id.to_string(),
                name: name.to_string(),
                sku: None,
                price_cents: None,
                stock: *stock,
            })
            .collect();
        let stock: i64 = variants.iter().map(|v| v.stock).sum();
        let existing = database
            .collection::<Product>(db::PRODUCTS)
            .find_one(doc! { "store_id": &store.id, "slug": sp.slug })
            .await
            .expect("consultar producto");
        let now = db::now_iso();
        let product = Product {
            id: existing.as_ref().map(|p| p.id.clone()).unwrap_or_else(db::new_id),
            store_id: store.id.clone(),
            name: sp.name.to_string(),
            slug: sp.slug.to_string(),
            description: sp.description.to_string(),
            story: Some(sp.story.to_string()),
            price_cents: sp.price_cents,
            compare_at_price_cents: sp.compare_at_price_cents,
            sku: Some(sp.sku.to_string()),
            stock,
            category_id: Some(cat_id).filter(|s| !s.is_empty()),
            category_name: Some(cat_name).filter(|s| !s.is_empty()),
            category_slug: Some(sp.category_slug.to_string()),
            images: vec![format!("/media/{image_id}")],
            tags: sp.tags.iter().map(|t| t.to_string()).collect(),
            featured: sp.featured,
            status: "active".to_string(),
            variants,
            created_at: existing.as_ref().map(|p| p.created_at.clone()).unwrap_or_else(|| now.clone()),
            updated_at: now.clone(),
            published_at: existing
                .as_ref()
                .and_then(|p| p.published_at.clone())
                .or(Some(now)),
        };
        database
            .collection::<Product>(db::PRODUCTS)
            .replace_one(
                doc! { "store_id": &store.id, "slug": &product.slug },
                &product,
            )
            .upsert(true)
            .await
            .expect("guardar producto");
        product_ids.insert(product.slug.clone(), product);
    }

    // Descuento
    let discount_code = "BAUTIZO10";
    let existing_discount = database
        .collection::<Discount>(db::DISCOUNTS)
        .find_one(doc! { "store_id": &store.id, "code": discount_code })
        .await
        .expect("consultar descuento");
    if existing_discount.is_none() {
        let now = db::now_iso();
        let discount = Discount {
            id: db::new_id(),
            store_id: store.id.clone(),
            code: discount_code.to_string(),
            kind: "percent".to_string(),
            value: 10,
            min_subtotal_cents: Some(150000),
            active: true,
            expires_at: None,
            usage_limit: None,
            used_count: 0,
            created_at: now.clone(),
            updated_at: now,
        };
        database
            .collection::<Discount>(db::DISCOUNTS)
            .insert_one(&discount)
            .await
            .expect("insertar descuento");
    }

    // Pedidos demo (solo si la tienda aún no tiene pedidos)
    let orders_count = database
        .collection::<Order>(db::ORDERS)
        .count_documents(doc! { "store_id": &store.id })
        .await
        .unwrap_or(0);
    if orders_count == 0 {
        let demo_config = Config {
            payment_provider: "sandbox".to_string(),
            ..config.clone()
        };
        let demo_state = AppState::new(database.clone(), demo_config);
        if let Some(product) = product_ids.get("ropon-de-bautizo-paz") {
            let input = CheckoutInput {
                customer: OrderCustomer {
                    name: "María Fernanda López".to_string(),
                    email: "maria@example.com".to_string(),
                    phone: "4921234567".to_string(),
                },
                shipping_address: ShippingAddress {
                    line1: "Calle Hidalgo 45".to_string(),
                    line2: None,
                    city: "Loreto".to_string(),
                    state: "Zacatecas".to_string(),
                    postal_code: "98800".to_string(),
                    country: "MX".to_string(),
                    references: Some("Casa blanca frente a la plaza".to_string()),
                },
                items: vec![CheckoutItemInput {
                    product_id: product.id.clone(),
                    variant_id: Some("rn".to_string()),
                    quantity: 1,
                }],
                shipping_method_id: "estandar".to_string(),
                discount_code: Some("BAUTIZO10".to_string()),
                customer_note: Some("Para el bautizo del domingo, gracias.".to_string()),
            };
            match orders::create_order(&demo_state, &store, input).await {
                Ok(checkout) => {
                    if let Ok(Some(order)) = orders::load_order_by_number_for_store(
                        &demo_state,
                        &store.id,
                        &checkout.order_number,
                    )
                    .await
                    {
                        let _ = orders::mark_order_paid(&demo_state, &order.id, None, None).await;
                        println!("Pedido demo pagado: {}", checkout.order_number);
                    }
                }
                Err(err) => eprintln!("No se creó pedido demo pagado: {err}"),
            }
        }
        if let Some(product) = product_ids.get("ropon-de-bautizo-luz") {
            let input = CheckoutInput {
                customer: OrderCustomer {
                    name: "Ana Sofía Martínez".to_string(),
                    email: "ana@example.com".to_string(),
                    phone: "4929876543".to_string(),
                },
                shipping_address: ShippingAddress {
                    line1: "Avenida Juárez 210".to_string(),
                    line2: Some("Interior B".to_string()),
                    city: "Zacatecas".to_string(),
                    state: "Zacatecas".to_string(),
                    postal_code: "98000".to_string(),
                    country: "MX".to_string(),
                    references: None,
                },
                items: vec![CheckoutItemInput {
                    product_id: product.id.clone(),
                    variant_id: Some("3m".to_string()),
                    quantity: 1,
                }],
                shipping_method_id: "estandar".to_string(),
                discount_code: None,
                customer_note: None,
            };
            match orders::create_order(&demo_state, &store, input).await {
                Ok(checkout) => println!("Pedido demo pendiente: {}", checkout.order_number),
                Err(err) => eprintln!("No se creó pedido demo pendiente: {err}"),
            }
        }
    }

    println!("Seed completo. Admin: {email}");
    println!("Backend: MONGODB_DB={} cargo run", config.mongodb_db);
}
