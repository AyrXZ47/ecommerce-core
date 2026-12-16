//! Productos: listado con búsqueda/filtro y formulario completo con imágenes,
//! variantes, publicar y compartir en redes.

use dioxus::prelude::*;

use crate::api::{self, Category, Product, ProductInput, VariantInput};
use crate::ui::{alerta_error, cargando, insignia_estado, vacio};
use crate::{NavCtx, SessionCtx, Vista};

#[derive(Clone, Copy)]
struct ProductsCtx {
    recarga: Signal<u32>,
}

fn filtrar_productos(items: &[Product], busqueda: &str, estado: &str) -> Vec<Product> {
    let q = busqueda.trim().to_lowercase();
    items
        .iter()
        .filter(|producto| estado == "todos" || producto.status == estado)
        .filter(|producto| {
            if q.is_empty() {
                return true;
            }
            producto.name.to_lowercase().contains(&q)
                || producto.slug.to_lowercase().contains(&q)
                || producto.sku.to_lowercase().contains(&q)
                || producto.description.to_lowercase().contains(&q)
                || producto
                    .category_name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&q)
                || producto
                    .tags
                    .iter()
                    .any(|tag| tag.to_lowercase().contains(&q))
        })
        .cloned()
        .collect()
}

#[component]
pub fn ProductsPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let mut recarga = use_signal(|| 0u32);
    let mut busqueda = use_signal(String::new);
    let mut filtro = use_signal(|| "todos".to_string());

    use_context_provider(|| ProductsCtx { recarga });

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_products_admin()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    let estado = datos();
    let filtrados: Option<Vec<Product>> = match &estado {
        Some(Ok(lista)) => Some(filtrar_productos(
            &lista.items,
            &busqueda(),
            &filtro(),
        )),
        _ => None,
    };
    let total = match &estado {
        Some(Ok(lista)) => lista.items.len(),
        _ => 0,
    };
    let filtrados_len = filtrados.as_ref().map(Vec::len).unwrap_or(0);

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Catálogo" }
                    h1 { "Productos" }
                    p { class: "lead", "Crea, edita y publica lo que vendes en tu tienda." }
                }
                div { class: "page-actions",
                    button {
                        class: "btn btn-primary",
                        r#type: "button",
                        onclick: move |_| navegacion.ir_limpio(Vista::ProductoForm(None)),
                        "Nuevo producto"
                    }
                }
            }

            section { class: "panel filters-panel", aria_label: "Filtros de productos",
                div { class: "filters-row",
                    div { class: "field field-grow",
                        label { r#for: "prod-buscar", "Buscar" }
                        input {
                            id: "prod-buscar",
                            class: "input",
                            r#type: "search",
                            placeholder: "Nombre, slug, SKU, etiqueta…",
                            value: "{busqueda}",
                            oninput: move |e| busqueda.set(e.value()),
                        }
                    }
                    div { class: "field field-select",
                        label { r#for: "prod-estado", "Estado" }
                        select {
                            id: "prod-estado",
                            class: "input",
                            value: "{filtro}",
                            onchange: move |e| filtro.set(e.value()),
                            option { value: "todos", "Todos" }
                            option { value: "draft", "Borrador" }
                            option { value: "active", "Activo" }
                            option { value: "archived", "Archivado" }
                        }
                    }
                    button {
                        class: "btn btn-ghost",
                        r#type: "button",
                        onclick: move |_| {
                            busqueda.set(String::new());
                            filtro.set("todos".to_string());
                        },
                        "Limpiar"
                    }
                }
                p { class: "filters-count muted small", role: "status",
                    "{filtrados_len} de {total} producto(s)"
                }
            }

            match estado {
                None => rsx! { {cargando("Cargando productos…")} },
                Some(Err(mensaje)) => rsx! {
                    div { class: "alert error alert-row", role: "alert",
                        div {
                            strong { "No se pudieron cargar los productos" }
                            p { "{mensaje}" }
                        }
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| recarga.set(recarga() + 1),
                            "Reintentar"
                        }
                    }
                },
                Some(Ok(lista)) => rsx! {
                    if lista.items.is_empty() {
                        {vacio("Aún no hay productos", "Crea tu primer producto para empezar a vender.")}
                    } else if filtrados_len == 0 {
                        {vacio("Sin resultados", "Ningún producto coincide con la búsqueda o el estado elegido.")}
                    } else {
                        div { class: "product-list",
                            for producto in filtrados.clone().unwrap_or_default() {
                                ProductRow { key: "{producto.id}", producto: producto }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn ProductRow(producto: Product) -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let contexto = use_context::<ProductsCtx>();
    let mut ocupado = use_signal(|| Option::<&'static str>::None);
    let mut error_fila = use_signal(|| Option::<String>::None);

    let etiqueta_estado = api::etiqueta_producto(&producto.status);
    let imagen = producto
        .images
        .first()
        .map(|url| api::media_url(url))
        .filter(|url| !url.is_empty());
    let inicial = producto
        .name
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "P".to_string());
    let id_editar = producto.id.clone();
    let id_publicar = producto.id.clone();
    let id_compartir = producto.id.clone();
    let id_eliminar = producto.id.clone();
    let nombre_eliminar = producto.name.clone();

    rsx! {
        article { class: "product-row",
            div { class: "product-thumb",
                if let Some(src) = imagen {
                    img { src: "{src}", alt: "Imagen de {producto.name}", loading: "lazy" }
                } else {
                    span { class: "thumb-placeholder", aria_hidden: "true", "{inicial}" }
                    span { class: "sr-only", "Sin imagen" }
                }
            }
            div { class: "product-body",
                div { class: "product-title-row",
                    h2 { class: "product-name", "{producto.name}" }
                    {insignia_estado(etiqueta_estado, &producto.status)}
                    if producto.featured {
                        span { class: "badge gold", "Destacado" }
                    }
                }
                div { class: "product-meta",
                    code { class: "mono muted", "{producto.slug}" }
                    if let Some(categoria) = producto.category_name.as_ref().filter(|c| !c.trim().is_empty()) {
                        span { class: "meta-sep", "·" }
                        span { "{categoria}" }
                    }
                    if !producto.sku.trim().is_empty() {
                        span { class: "meta-sep", "·" }
                        span { "SKU {producto.sku}" }
                    }
                    span { class: "meta-sep", "·" }
                    span { class: if producto.stock <= 0 { "stock-sin" } else { "" },
                        "Stock {producto.stock}"
                    }
                    if !producto.variants.is_empty() {
                        span { class: "meta-sep", "·" }
                        span { "{producto.variants.len()} variante(s)" }
                    }
                }
                if !producto.tags.is_empty() {
                    div { class: "tag-list",
                        for tag in producto.tags.iter() {
                            span { class: "tag", key: "{tag}", "{tag}" }
                        }
                    }
                }
                div { class: "product-price",
                    strong { "{api::fmt_mxn(producto.price_cents)}" }
                    if let Some(comparativo) = producto.compare_at_price_cents.filter(|c| *c > producto.price_cents) {
                        s { class: "compare-at", "{api::fmt_mxn(comparativo)}" }
                    }
                }
            }
            div { class: "product-actions",
                button {
                    class: "btn btn-primary btn-small",
                    r#type: "button",
                    onclick: move |_| navegacion.ir_limpio(Vista::ProductoForm(Some(id_editar.clone()))),
                    "Editar"
                }
                button {
                    class: "btn btn-ghost btn-small",
                    r#type: "button",
                    disabled: ocupado().is_some(),
                    title: "Publica el producto (lo activa y dispara redes si está configurado)",
                    onclick: move |_| {
                        if ocupado().is_some() {
                            return;
                        }
                        ocupado.set(Some("publicar"));
                        error_fila.set(None);
                        let id = id_publicar.clone();
                        let sesion = sesion;
                        let navegacion = navegacion;
                        let mut recarga = contexto.recarga;
                        spawn(async move {
                            match api::publish_product(&id).await {
                                Ok(respuesta) => {
                                    ocupado.set(None);
                                    recarga.set(recarga() + 1);
                                    navegacion.aviso(format!(
                                        "Producto publicado: {}.",
                                        respuesta.product.name
                                    ));
                                }
                                Err(error) => {
                                    ocupado.set(None);
                                    error_fila.set(Some(sesion.manejar_error(&error)));
                                }
                            }
                        });
                    },
                    if ocupado() == Some("publicar") { "Publicando…" } else { "Publicar" }
                }
                button {
                    class: "btn btn-ghost btn-small",
                    r#type: "button",
                    disabled: ocupado().is_some(),
                    title: "Comparte el producto en las redes configuradas",
                    onclick: move |_| {
                        if ocupado().is_some() {
                            return;
                        }
                        ocupado.set(Some("compartir"));
                        error_fila.set(None);
                        let id = id_compartir.clone();
                        let sesion = sesion;
                        let navegacion = navegacion;
                        let mut recarga = contexto.recarga;
                        spawn(async move {
                            match api::share_product(&id).await {
                                Ok(respuesta) => {
                                    ocupado.set(None);
                                    recarga.set(recarga() + 1);
                                    navegacion.aviso(api::resumen_posts(&respuesta.posts));
                                }
                                Err(error) => {
                                    ocupado.set(None);
                                    error_fila.set(Some(sesion.manejar_error(&error)));
                                }
                            }
                        });
                    },
                    if ocupado() == Some("compartir") { "Compartiendo…" } else { "Compartir" }
                }
                button {
                    class: "btn btn-danger-ghost btn-small",
                    r#type: "button",
                    disabled: ocupado().is_some(),
                    onclick: move |_| {
                        if ocupado().is_some() {
                            return;
                        }
                        let pregunta = format!(
                            "¿Eliminar el producto «{}»? Se archivará y dejará de mostrarse en la tienda.",
                            nombre_eliminar
                        );
                        if !api::confirmar(&pregunta) {
                            return;
                        }
                        ocupado.set(Some("eliminar"));
                        error_fila.set(None);
                        let id = id_eliminar.clone();
                        let nombre = nombre_eliminar.clone();
                        let sesion = sesion;
                        let navegacion = navegacion;
                        let mut recarga = contexto.recarga;
                        spawn(async move {
                            match api::delete_product(&id).await {
                                Ok(_) => {
                                    ocupado.set(None);
                                    recarga.set(recarga() + 1);
                                    navegacion.aviso(format!(
                                        "Producto eliminado (archivado): {nombre}."
                                    ));
                                }
                                Err(error) => {
                                    ocupado.set(None);
                                    error_fila.set(Some(sesion.manejar_error(&error)));
                                }
                            }
                        });
                    },
                    if ocupado() == Some("eliminar") { "Eliminando…" } else { "Eliminar" }
                }
            }
            if let Some(mensaje) = error_fila() {
                div { class: "row-error", role: "alert", "{mensaje}" }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Formulario de producto
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
struct VariantRow {
    uid: usize,
    id: Option<String>,
    nombre: String,
    sku: String,
    precio: String,
    stock: String,
}

#[component]
pub fn ProductFormPage(id: Option<String>) -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let es_edicion = id.is_some();

    let mut recarga = use_signal(|| 0u32);
    let mut cargando_datos = use_signal(|| true);
    let mut error_carga = use_signal(|| Option::<String>::None);
    let mut categorias = use_signal(Vec::<Category>::new);

    let mut nombre = use_signal(String::new);
    let mut slug = use_signal(String::new);
    let mut descripcion = use_signal(String::new);
    let mut historia = use_signal(String::new);
    let mut precio = use_signal(String::new);
    let mut precio_comp = use_signal(String::new);
    let mut sku = use_signal(String::new);
    let mut stock = use_signal(|| "0".to_string());
    let mut categoria_id = use_signal(String::new);
    let mut imagenes = use_signal(Vec::<String>::new);
    let mut tags_texto = use_signal(String::new);
    let mut destacado = use_signal(|| false);
    let mut estado = use_signal(|| "draft".to_string());
    let mut variantes = use_signal(Vec::<VariantRow>::new);

    let mut guardando = use_signal(|| false);
    let mut error_form = use_signal(|| Option::<String>::None);
    let mut subiendo = use_signal(|| false);
    let mut error_imagen = use_signal(|| Option::<String>::None);
    let upload_nonce = use_signal(|| 0u32);
    let mut url_nueva = use_signal(String::new);

    let id_carga = id.clone();
    use_effect(move || {
        let _ = recarga();
        let id_actual = id_carga.clone();
        let sesion = sesion;
        cargando_datos.set(true);
        error_carga.set(None);
        spawn(async move {
            let lista_categorias = match api::list_categories_admin().await {
                Ok(lista) => lista.items,
                Err(error) => {
                    let mensaje = sesion.manejar_error(&error);
                    error_carga.set(Some(mensaje));
                    cargando_datos.set(false);
                    return;
                }
            };
            categorias.set(lista_categorias);

            if let Some(producto_id) = id_actual {
                match api::get_product_admin(&producto_id).await {
                    Ok(producto) => {
                        nombre.set(producto.name.clone());
                        slug.set(producto.slug.clone());
                        descripcion.set(producto.description.clone());
                        historia.set(producto.story.clone());
                        precio.set(api::cents_to_input(Some(producto.price_cents)));
                        precio_comp.set(api::cents_to_input(producto.compare_at_price_cents));
                        sku.set(producto.sku.clone());
                        stock.set(producto.stock.to_string());
                        categoria_id.set(producto.category_id.clone().unwrap_or_default());
                        imagenes.set(producto.images.clone());
                        tags_texto.set(producto.tags.join(", "));
                        destacado.set(producto.featured);
                        estado.set(if producto.status.is_empty() {
                            "draft".to_string()
                        } else {
                            producto.status.clone()
                        });
                        let filas: Vec<VariantRow> = producto
                            .variants
                            .iter()
                            .enumerate()
                            .map(|(indice, variante)| VariantRow {
                                uid: indice,
                                id: if variante.id.trim().is_empty() {
                                    None
                                } else {
                                    Some(variante.id.clone())
                                },
                                nombre: variante.name.clone(),
                                sku: variante.sku.clone(),
                                precio: api::cents_to_input(variante.price_cents),
                                stock: variante.stock.to_string(),
                            })
                            .collect();
                        variantes.set(filas);
                    }
                    Err(error) => {
                        let mensaje = sesion.manejar_error(&error);
                        error_carga.set(Some(mensaje));
                        cargando_datos.set(false);
                        return;
                    }
                }
            }
            cargando_datos.set(false);
        });
    });

    let guardar = move |evento: FormEvent| {
        evento.prevent_default();
        if guardando() {
            return;
        }
        let nombre_val = nombre().trim().to_string();
        if nombre_val.is_empty() {
            error_form.set(Some("El nombre del producto es obligatorio.".to_string()));
            return;
        }
        let precio_cents = match api::parse_mxn_to_cents(&precio()) {
            Ok(valor) if valor > 0 => valor,
            Ok(_) => {
                error_form.set(Some("El precio debe ser mayor a 0.".to_string()));
                return;
            }
            Err(error) => {
                error_form.set(Some(format!("Precio: {error}")));
                return;
            }
        };
        let precio_comp_txt = precio_comp().trim().to_string();
        let compare_at = if precio_comp_txt.is_empty() {
            None
        } else {
            match api::parse_mxn_to_cents(&precio_comp_txt) {
                Ok(valor) if valor > precio_cents => Some(valor),
                Ok(_) => {
                    error_form.set(Some(
                        "El precio comparativo debe ser mayor que el precio de venta (o déjalo vacío)."
                            .to_string(),
                    ));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(format!("Precio comparativo: {error}")));
                    return;
                }
            }
        };
        let stock_val = match api::parse_i64_campo(&stock(), "stock") {
            Ok(valor) if valor >= 0 => valor,
            Ok(_) => {
                error_form.set(Some("El stock debe ser un número entero mayor o igual a 0.".to_string()));
                return;
            }
            Err(error) => {
                error_form.set(Some(error));
                return;
            }
        };

        let mut variantes_input: Vec<VariantInput> = Vec::new();
        for (indice, fila) in variantes().into_iter().enumerate() {
            let nombre_var = fila.nombre.trim().to_string();
            if nombre_var.is_empty() {
                error_form.set(Some(format!(
                    "La variante {} necesita un nombre.",
                    indice + 1
                )));
                return;
            }
            let precio_var = if fila.precio.trim().is_empty() {
                None
            } else {
                match api::parse_mxn_to_cents(&fila.precio) {
                    Ok(valor) if valor > 0 => Some(valor),
                    Ok(_) => {
                        error_form.set(Some(format!(
                            "El precio de la variante «{nombre_var}» debe ser mayor a 0."
                        )));
                        return;
                    }
                    Err(error) => {
                        error_form.set(Some(format!(
                            "Precio de la variante «{nombre_var}»: {error}"
                        )));
                        return;
                    }
                }
            };
            let stock_var = match api::parse_i64_campo(&fila.stock, "stock") {
                Ok(valor) if valor >= 0 => valor,
                Ok(_) => {
                    error_form.set(Some(format!(
                        "El stock de la variante «{nombre_var}» debe ser un entero mayor o igual a 0."
                    )));
                    return;
                }
                Err(error) => {
                    error_form.set(Some(format!(
                        "Stock de la variante «{nombre_var}»: {error}"
                    )));
                    return;
                }
            };
            let id_var = fila
                .id
                .clone()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            variantes_input.push(VariantInput {
                id: id_var,
                name: nombre_var,
                sku: fila.sku.trim().to_string(),
                price_cents: precio_var,
                stock: stock_var,
            });
        }

        let tags: Vec<String> = tags_texto()
            .split(',')
            .map(|tag| tag.trim().to_string())
            .filter(|tag| !tag.is_empty())
            .collect();
        let estado_val = estado();
        let estado_limpio = if matches!(estado_val.as_str(), "draft" | "active" | "archived") {
            estado_val
        } else {
            "draft".to_string()
        };
        let categoria_val = categoria_id();
        let input = ProductInput {
            name: nombre_val,
            slug: slug().trim().to_string(),
            description: descripcion().trim().to_string(),
            story: historia().trim().to_string(),
            price_cents: precio_cents,
            compare_at_price_cents: compare_at,
            sku: sku().trim().to_string(),
            stock: stock_val,
            category_id: if categoria_val.trim().is_empty() {
                None
            } else {
                Some(categoria_val)
            },
            images: imagenes(),
            tags,
            featured: destacado(),
            status: estado_limpio,
            variants: variantes_input,
        };

        error_form.set(None);
        guardando.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        let id_actual = id.clone();
        spawn(async move {
            let resultado = match id_actual {
                Some(producto_id) => api::update_product(&producto_id, &input).await,
                None => api::create_product(&input).await,
            };
            match resultado {
                Ok(producto) => {
                    guardando.set(false);
                    let mensaje = if es_edicion {
                        format!("Producto actualizado: {}.", producto.name)
                    } else {
                        format!("Producto creado: {}.", producto.name)
                    };
                    navegacion.ir_con_toast(Vista::Productos, mensaje);
                }
                Err(error) => {
                    guardando.set(false);
                    let mensaje = sesion.manejar_error(&error);
                    error_form.set(Some(mensaje));
                }
            }
        });
    };

    let agregar_variante = move |_| {
        let mut lista = variantes();
        let uid = lista.iter().map(|fila| fila.uid).max().unwrap_or(0) + 1;
        lista.push(VariantRow {
            uid,
            id: None,
            nombre: String::new(),
            sku: String::new(),
            precio: String::new(),
            stock: "0".to_string(),
        });
        variantes.set(lista);
    };

    let titulo = if es_edicion {
        "Editar producto"
    } else {
        "Nuevo producto"
    };

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    button {
                        class: "back-link",
                        r#type: "button",
                        onclick: move |_| navegacion.ir_limpio(Vista::Productos),
                        "← Productos"
                    }
                    p { class: "eyebrow", "Catálogo" }
                    h1 { "{titulo}" }
                    p { class: "lead",
                        if es_edicion {
                            "Actualiza los datos del producto. Los cambios se guardan al confirmar."
                        } else {
                            "Completa la ficha del producto; puedes guardarlo como borrador y publicarlo después."
                        }
                    }
                }
            }

            if cargando_datos() {
                {cargando("Cargando producto…")}
            } else if let Some(mensaje) = error_carga() {
                div { class: "alert error alert-row", role: "alert",
                    div {
                        strong { "No se pudo cargar el producto" }
                        p { "{mensaje}" }
                    }
                    div { class: "row-actions",
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| recarga.set(recarga() + 1),
                            "Reintentar"
                        }
                        button {
                            class: "btn btn-ghost btn-small",
                            r#type: "button",
                            onclick: move |_| navegacion.ir_limpio(Vista::Productos),
                            "Volver"
                        }
                    }
                }
            } else {
                if let Some(mensaje) = error_form() {
                    {alerta_error(&mensaje)}
                }
                form { class: "stack-form product-form", onsubmit: guardar,
                    section { class: "panel", aria_label: "Datos del producto",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Datos del producto" }
                                p { class: "panel-sub", "Lo que verá el cliente en la ficha." }
                            }
                        }
                        div { class: "form-grid",
                            div { class: "field span-2",
                                label { r#for: "prod-nombre", "Nombre *" }
                                input {
                                    id: "prod-nombre",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "Ej. Ropón de bautizo «Paz»",
                                    required: true,
                                    value: "{nombre}",
                                    oninput: move |e| nombre.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "prod-slug", "Slug" }
                                div { class: "input-with-action",
                                    input {
                                        id: "prod-slug",
                                        class: "input",
                                        r#type: "text",
                                        placeholder: "ropon-de-bautizo-paz",
                                        value: "{slug}",
                                        oninput: move |e| slug.set(e.value()),
                                    }
                                    button {
                                        class: "input-action",
                                        r#type: "button",
                                        onclick: move |_| {
                                            let base = api::slugify(&nombre());
                                            if !base.is_empty() {
                                                slug.set(base);
                                            }
                                        },
                                        "Generar"
                                    }
                                }
                                span { class: "field-hint", "Si lo dejas vacío se deriva del nombre." }
                            }
                            div { class: "field span-2",
                                label { r#for: "prod-descripcion", "Descripción" }
                                textarea {
                                    id: "prod-descripcion",
                                    class: "input",
                                    rows: "4",
                                    placeholder: "Descripción para la tienda",
                                    value: "{descripcion}",
                                    oninput: move |e| descripcion.set(e.value()),
                                }
                            }
                            div { class: "field span-2",
                                label { r#for: "prod-historia", "Historia" }
                                textarea {
                                    id: "prod-historia",
                                    class: "input",
                                    rows: "4",
                                    placeholder: "La historia detrás del producto (opcional)",
                                    value: "{historia}",
                                    oninput: move |e| historia.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "prod-precio", "Precio MXN *" }
                                input {
                                    id: "prod-precio",
                                    class: "input",
                                    r#type: "text",
                                    inputmode: "decimal",
                                    placeholder: "1899.00",
                                    required: true,
                                    value: "{precio}",
                                    oninput: move |e| precio.set(e.value()),
                                }
                                span { class: "field-hint", "Pesos con dos decimales; se guarda en centavos." }
                            }
                            div { class: "field",
                                label { r#for: "prod-comparativo", "Precio comparativo MXN" }
                                input {
                                    id: "prod-comparativo",
                                    class: "input",
                                    r#type: "text",
                                    inputmode: "decimal",
                                    placeholder: "2199.00",
                                    value: "{precio_comp}",
                                    oninput: move |e| precio_comp.set(e.value()),
                                }
                                span { class: "field-hint", "Opcional. Se muestra tachado si es mayor al precio." }
                            }
                            div { class: "field",
                                label { r#for: "prod-sku", "SKU" }
                                input {
                                    id: "prod-sku",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "HP-PAZ-01",
                                    value: "{sku}",
                                    oninput: move |e| sku.set(e.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "prod-stock", "Stock base" }
                                input {
                                    id: "prod-stock",
                                    class: "input",
                                    r#type: "number",
                                    min: "0",
                                    step: "1",
                                    inputmode: "numeric",
                                    value: "{stock}",
                                    oninput: move |e| stock.set(e.value()),
                                }
                                span { class: "field-hint", "Si defines variantes, su stock se captura en cada fila." }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Organización y publicación",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Organización y publicación" }
                                p { class: "panel-sub", "Categoría, etiquetas y estado en la tienda." }
                            }
                        }
                        div { class: "form-grid",
                            div { class: "field",
                                label { r#for: "prod-categoria", "Categoría" }
                                select {
                                    id: "prod-categoria",
                                    class: "input",
                                    value: "{categoria_id}",
                                    onchange: move |e| categoria_id.set(e.value()),
                                    option { value: "", "Sin categoría" }
                                    for categoria in categorias() {
                                        option { key: "{categoria.id}", value: "{categoria.id}", "{categoria.name}" }
                                    }
                                }
                            }
                            div { class: "field",
                                label { r#for: "prod-estado", "Estado" }
                                select {
                                    id: "prod-estado",
                                    class: "input",
                                    value: "{estado}",
                                    onchange: move |e| estado.set(e.value()),
                                    option { value: "draft", "Borrador" }
                                    option { value: "active", "Activo" }
                                    option { value: "archived", "Archivado" }
                                }
                                span { class: "field-hint", "Publicar en el listado activa el producto y dispara las redes." }
                            }
                            div { class: "field span-2",
                                label { r#for: "prod-tags", "Etiquetas" }
                                input {
                                    id: "prod-tags",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "bautizo, edición limitada",
                                    value: "{tags_texto}",
                                    oninput: move |e| tags_texto.set(e.value()),
                                }
                                span { class: "field-hint", "Separa las etiquetas con comas." }
                            }
                            label { class: "check-field span-2",
                                input {
                                    r#type: "checkbox",
                                    checked: destacado(),
                                    onchange: move |e| destacado.set(e.checked()),
                                }
                                span {
                                    strong { "Producto destacado" }
                                    span { class: "field-hint", " Aparece primero en la tienda y en la sección de destacados." }
                                }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Imágenes del producto",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Imágenes" }
                                p { class: "panel-sub", "JPEG, PNG, WebP, GIF o AVIF · máximo 5 MB por imagen." }
                            }
                        }
                        if let Some(mensaje) = error_imagen() {
                            {alerta_error(&mensaje)}
                        }
                        div { class: "image-tools",
                            div { class: "field",
                                label { r#for: "prod-archivos", "Subir imágenes" }
                                input {
                                    key: "{upload_nonce()}",
                                    id: "prod-archivos",
                                    class: "input input-file",
                                    r#type: "file",
                                    accept: "image/jpeg,image/png,image/webp,image/gif,image/avif",
                                    multiple: true,
                                    disabled: subiendo(),
                                    onchange: move |e| {
                                        let archivos = e.files();
                                        if archivos.is_empty() || subiendo() {
                                            return;
                                        }
                                        error_imagen.set(None);
                                        subiendo.set(true);
                                        let sesion = sesion;
                                        let mut subiendo_sig = subiendo;
                                        let mut upload_nonce_sig = upload_nonce;
                                        let mut imagenes_sig = imagenes;
                                        let mut error_imagen_sig = error_imagen;
                                        spawn(async move {
                                            let mut errores: Vec<String> = Vec::new();
                                            let mut subidas: Vec<String> = Vec::new();
                                            for archivo in archivos {
                                                match api::upload_media(archivo).await {
                                                    Ok(media) => subidas.push(media.url),
                                                    Err(error) => {
                                                        if error.status == 401 {
                                                            sesion.manejar_error(&error);
                                                            subiendo_sig.set(false);
                                                            upload_nonce_sig.set(upload_nonce_sig() + 1);
                                                            return;
                                                        }
                                                        errores.push(error.message);
                                                    }
                                                }
                                            }
                                            if !subidas.is_empty() {
                                                imagenes_sig.with_mut(|lista| lista.extend(subidas));
                                            }
                                            if errores.is_empty() {
                                                error_imagen_sig.set(None);
                                            } else {
                                                error_imagen_sig.set(Some(errores.join(" ")));
                                            }
                                            subiendo_sig.set(false);
                                            upload_nonce_sig.set(upload_nonce_sig() + 1);
                                        });
                                    },
                                }
                                span { class: "field-hint",
                                    if subiendo() { "Subiendo imagen(es)…" } else { "Puedes elegir varias imágenes a la vez." }
                                }
                            }
                            div { class: "field",
                                label { r#for: "prod-url", "Agregar por URL o ruta" }
                                div { class: "input-with-action",
                                    input {
                                        id: "prod-url",
                                        class: "input",
                                        r#type: "text",
                                        placeholder: "/media/… o https://…",
                                        value: "{url_nueva}",
                                        oninput: move |e| url_nueva.set(e.value()),
                                    }
                                    button {
                                        class: "input-action",
                                        r#type: "button",
                                        onclick: move |_| {
                                            let url = url_nueva().trim().to_string();
                                            if url.is_empty() {
                                                error_imagen.set(Some("Escribe la ruta o URL de la imagen.".to_string()));
                                                return;
                                            }
                                            imagenes.with_mut(|lista| {
                                                if !lista.iter().any(|existente| existente == &url) {
                                                    lista.push(url);
                                                }
                                            });
                                            url_nueva.set(String::new());
                                            error_imagen.set(None);
                                        },
                                        "Agregar"
                                    }
                                }
                            }
                        }
                        if imagenes().is_empty() {
                            p { class: "muted image-empty", "Aún no hay imágenes. Sube una o agrega una URL." }
                        } else {
                            div { class: "image-grid",
                                for (indice, url) in imagenes().into_iter().enumerate() {
                                    div { class: "image-tile", key: "{url}-{indice}",
                                        img { src: "{api::media_url(&url)}", alt: format!("Imagen {} del producto", indice + 1) }
                                        button {
                                            class: "image-remove",
                                            r#type: "button",
                                            aria_label: format!("Quitar imagen {}", indice + 1),
                                            onclick: move |_| {
                                                imagenes.with_mut(|lista| {
                                                    if indice < lista.len() {
                                                        lista.remove(indice);
                                                    }
                                                });
                                            },
                                            "×"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    section { class: "panel", aria_label: "Variantes del producto",
                        div { class: "panel-head",
                            div {
                                h2 { class: "panel-title", "Variantes" }
                                p { class: "panel-sub", "Opcional: tallas, colores u opciones con su propio SKU, precio y stock." }
                            }
                            button {
                                class: "btn btn-ghost btn-small",
                                r#type: "button",
                                onclick: agregar_variante,
                                "Agregar variante"
                            }
                        }
                        if variantes().is_empty() {
                            p { class: "muted", "Sin variantes: se usa el precio y stock base del producto." }
                        } else {
                            div { class: "variant-list",
                                for fila in variantes() {
                                    VariantRowEditor { key: "{fila.uid}", fila: fila, variantes: variantes }
                                }
                            }
                        }
                    }

                    if let Some(mensaje) = error_form() {
                        {alerta_error(&mensaje)}
                    }
                    div { class: "form-actions form-actions-sticky",
                        button {
                            class: "btn btn-ghost",
                            r#type: "button",
                            disabled: guardando(),
                            onclick: move |_| navegacion.ir_limpio(Vista::Productos),
                            "Cancelar"
                        }
                        button {
                            class: "btn btn-primary",
                            r#type: "submit",
                            disabled: guardando(),
                            if guardando() {
                                "Guardando…"
                            } else if es_edicion {
                                "Guardar cambios"
                            } else {
                                "Crear producto"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn VariantRowEditor(fila: VariantRow, mut variantes: Signal<Vec<VariantRow>>) -> Element {
    let uid = fila.uid;
    rsx! {
        div { class: "variant-row",
            div { class: "field",
                label { r#for: format!("var-nombre-{uid}"), "Nombre" }
                input {
                    id: format!("var-nombre-{uid}"),
                    class: "input",
                    r#type: "text",
                    placeholder: "Ej. Recién nacido",
                    value: "{fila.nombre}",
                    oninput: move |e| {
                        let valor = e.value();
                        variantes.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.nombre = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("var-sku-{uid}"), "SKU" }
                input {
                    id: format!("var-sku-{uid}"),
                    class: "input",
                    r#type: "text",
                    placeholder: "HP-PAZ-RN",
                    value: "{fila.sku}",
                    oninput: move |e| {
                        let valor = e.value();
                        variantes.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.sku = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("var-precio-{uid}"), "Precio MXN (opcional)" }
                input {
                    id: format!("var-precio-{uid}"),
                    class: "input",
                    r#type: "text",
                    inputmode: "decimal",
                    placeholder: "Usa el base",
                    value: "{fila.precio}",
                    oninput: move |e| {
                        let valor = e.value();
                        variantes.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.precio = valor;
                            }
                        });
                    },
                }
            }
            div { class: "field",
                label { r#for: format!("var-stock-{uid}"), "Stock" }
                input {
                    id: format!("var-stock-{uid}"),
                    class: "input",
                    r#type: "number",
                    min: "0",
                    step: "1",
                    inputmode: "numeric",
                    value: "{fila.stock}",
                    oninput: move |e| {
                        let valor = e.value();
                        variantes.with_mut(|lista| {
                            if let Some(registro) = lista.iter_mut().find(|r| r.uid == uid) {
                                registro.stock = valor;
                            }
                        });
                    },
                }
            }
            button {
                class: "btn btn-danger-ghost btn-small variant-remove",
                r#type: "button",
                aria_label: "Quitar variante",
                onclick: move |_| {
                    variantes.with_mut(|lista| lista.retain(|registro| registro.uid != uid));
                },
                "Quitar"
            }
        }
    }
}
