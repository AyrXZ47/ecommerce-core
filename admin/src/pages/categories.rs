//! Categorías del catálogo: listar, crear, editar y eliminar.

use dioxus::prelude::*;

use crate::api::{self, Category};
use crate::ui::{alerta_error, cargando, vacio};
use crate::{NavCtx, SessionCtx};

#[derive(Clone, Copy)]
struct CategoryFormCtx {
    editando_id: Signal<Option<String>>,
    nombre: Signal<String>,
    slug: Signal<String>,
    descripcion: Signal<String>,
    posicion: Signal<String>,
    error_form: Signal<Option<String>>,
    recarga: Signal<u32>,
}

#[component]
pub fn CategoriesPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();

    let mut recarga = use_signal(|| 0u32);
    let mut editando_id = use_signal(|| Option::<String>::None);
    let mut nombre = use_signal(String::new);
    let mut slug = use_signal(String::new);
    let mut descripcion = use_signal(String::new);
    let mut posicion = use_signal(String::new);
    let mut error_form = use_signal(|| Option::<String>::None);
    let mut guardando = use_signal(|| false);

    use_context_provider(|| CategoryFormCtx {
        editando_id,
        nombre,
        slug,
        descripcion,
        posicion,
        error_form,
        recarga,
    });

    let datos = use_resource(move || {
        let _ = recarga();
        let sesion = sesion;
        async move {
            api::list_categories_admin()
                .await
                .map_err(|error| sesion.manejar_error(&error))
        }
    });

    let mut limpiar_formulario = move || {
        editando_id.set(None);
        nombre.set(String::new());
        slug.set(String::new());
        descripcion.set(String::new());
        posicion.set(String::new());
        error_form.set(None);
    };

    let guardar = move |evento: FormEvent| {
        evento.prevent_default();
        if guardando() {
            return;
        }
        let nombre_val = nombre().trim().to_string();
        if nombre_val.is_empty() {
            error_form.set(Some("El nombre de la categoría es obligatorio.".to_string()));
            return;
        }
        let slug_val = slug().trim().to_string();
        let descripcion_val = descripcion().trim().to_string();
        let posicion_txt = posicion().trim().to_string();

        let mut body = serde_json::json!({ "name": nombre_val });
        if !slug_val.is_empty() {
            body["slug"] = serde_json::json!(slug_val);
        }
        body["description"] = serde_json::json!(descripcion_val);
        if !posicion_txt.is_empty() {
            match api::parse_i64_campo(&posicion_txt, "posición") {
                Ok(valor) if valor >= 0 => body["position"] = serde_json::json!(valor),
                Ok(_) => {
                    error_form.set(Some("La posición debe ser un número entero mayor o igual a 0.".to_string()));
                    return;
                }
                Err(mensaje) => {
                    error_form.set(Some(mensaje));
                    return;
                }
            }
        }
        error_form.set(None);
        guardando.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        let id_actual = editando_id();
        let es_actualizacion = id_actual.is_some();
        spawn(async move {
            let resultado = match id_actual {
                Some(id) => api::update_category(&id, body).await,
                None => api::create_category(body).await,
            };
            match resultado {
                Ok(categoria) => {
                    guardando.set(false);
                    let mensaje = if es_actualizacion {
                        format!("Categoría actualizada: {}.", categoria.name)
                    } else {
                        format!("Categoría creada: {}.", categoria.name)
                    };
                    editando_id.set(None);
                    nombre.set(String::new());
                    slug.set(String::new());
                    descripcion.set(String::new());
                    posicion.set(String::new());
                    error_form.set(None);
                    recarga.set(recarga() + 1);
                    navegacion.aviso(mensaje);
                }
                Err(error) => {
                    guardando.set(false);
                    let mensaje = if error.status == 401 {
                        sesion.manejar_error(&error)
                    } else {
                        error.message
                    };
                    error_form.set(Some(mensaje));
                }
            }
        });
    };

    let editando = editando_id().is_some();

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Catálogo" }
                    h1 { "Categorías" }
                    p { class: "lead", "Agrupa tus productos para que la tienda sea fácil de explorar." }
                }
            }

            div { class: "two-col",
                section { class: "panel form-panel", aria_label: if editando { "Editar categoría" } else { "Nueva categoría" },
                    div { class: "panel-head",
                        div {
                            h2 { class: "panel-title", if editando { "Editar categoría" } else { "Nueva categoría" } }
                            p { class: "panel-sub", "El slug se puede dejar vacío para generarlo automáticamente." }
                        }
                    }
                    if let Some(mensaje) = error_form() {
                        {alerta_error(&mensaje)}
                    }
                    form { class: "stack-form", onsubmit: guardar,
                        div { class: "field",
                            label { r#for: "cat-nombre", "Nombre *" }
                            input {
                                id: "cat-nombre",
                                class: "input",
                                r#type: "text",
                                placeholder: "Ej. Ropones de bautizo",
                                required: true,
                                value: "{nombre}",
                                oninput: move |e| nombre.set(e.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "cat-slug", "Slug" }
                            div { class: "input-with-action",
                                input {
                                    id: "cat-slug",
                                    class: "input",
                                    r#type: "text",
                                    placeholder: "ropones-de-bautizo",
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
                            span { class: "field-hint", "Solo minúsculas, números y guiones." }
                        }
                        div { class: "field",
                            label { r#for: "cat-descripcion", "Descripción" }
                            textarea {
                                id: "cat-descripcion",
                                class: "input",
                                rows: "3",
                                placeholder: "Detalle breve de la categoría",
                                value: "{descripcion}",
                                oninput: move |e| descripcion.set(e.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "cat-posicion", "Posición" }
                            input {
                                id: "cat-posicion",
                                class: "input",
                                r#type: "number",
                                min: "0",
                                step: "1",
                                inputmode: "numeric",
                                placeholder: "0",
                                value: "{posicion}",
                                oninput: move |e| posicion.set(e.value()),
                            }
                            span { class: "field-hint", "Orden en que aparece en la tienda (menor primero)." }
                        }
                        div { class: "form-actions",
                            if editando {
                                button {
                                    class: "btn btn-ghost",
                                    r#type: "button",
                                    disabled: guardando(),
                                    onclick: move |_| limpiar_formulario(),
                                    "Cancelar"
                                }
                            }
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                disabled: guardando(),
                                if guardando() {
                                    "Guardando…"
                                } else if editando {
                                    "Guardar cambios"
                                } else {
                                    "Crear categoría"
                                }
                            }
                        }
                    }
                }

                section { class: "panel list-panel", aria_label: "Listado de categorías",
                    div { class: "panel-head",
                        div {
                            h2 { class: "panel-title", "Categorías" }
                            p { class: "panel-sub", "Ordenadas por posición y nombre" }
                        }
                    }
                    match datos() {
                        None => rsx! { {cargando("Cargando categorías…")} },
                        Some(Err(mensaje)) => rsx! {
                            div { class: "alert error alert-row", role: "alert",
                                div {
                                    strong { "No se pudieron cargar las categorías" }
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
                                {vacio("Aún no hay categorías", "Crea la primera categoría para organizar tu catálogo.")}
                            } else {
                                div { class: "table-wrap",
                                    table { class: "table",
                                        thead {
                                            tr {
                                                th { "Categoría" }
                                                th { "Descripción" }
                                                th { class: "num", "Posición" }
                                                th { span { class: "sr-only", "Acciones" } }
                                            }
                                        }
                                        tbody {
                                            for categoria in lista.items.iter().cloned() {
                                                CategoryRow { key: "{categoria.id}", categoria: categoria }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CategoryRow(categoria: Category) -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let mut form = use_context::<CategoryFormCtx>();
    let mut eliminando = use_signal(|| false);
    let mut error_borrar = use_signal(|| Option::<String>::None);

    let editar = {
        let categoria = categoria.clone();
        move |_| {
            form.editando_id.set(Some(categoria.id.clone()));
            form.nombre.set(categoria.name.clone());
            form.slug.set(categoria.slug.clone());
            form.descripcion
                .set(categoria.description.clone().unwrap_or_default());
            form.posicion.set(categoria.position.to_string());
            form.error_form.set(None);
            error_borrar.set(None);
        }
    };

    let eliminar = {
        let categoria = categoria.clone();
        move |_| {
            if eliminando() {
                return;
            }
            let pregunta = format!(
                "¿Eliminar la categoría «{}»? Los productos que la usen podrían quedar sin categoría.",
                categoria.name
            );
            if !api::confirmar(&pregunta) {
                return;
            }
            eliminando.set(true);
            error_borrar.set(None);
            let id = categoria.id.clone();
            let nombre = categoria.name.clone();
            let sesion = sesion;
            let navegacion = navegacion;
            let mut recarga = form.recarga;
            spawn(async move {
                match api::delete_category(&id).await {
                    Ok(_) => {
                        eliminando.set(false);
                        navegacion.aviso(format!("Categoría eliminada: {nombre}."));
                        if (form.editando_id)() == Some(id.clone()) {
                            form.editando_id.set(None);
                            form.nombre.set(String::new());
                            form.slug.set(String::new());
                            form.descripcion.set(String::new());
                            form.posicion.set(String::new());
                            form.error_form.set(None);
                        }
                        recarga.set(recarga() + 1);
                    }
                    Err(error) => {
                        eliminando.set(false);
                        let mensaje = sesion.manejar_error(&error);
                        error_borrar.set(Some(mensaje));
                    }
                }
            });
        }
    };

    rsx! {
        tr {
            td {
                div { class: "cell-stack",
                    strong { "{categoria.name}" }
                    code { class: "mono muted", "{categoria.slug}" }
                }
            }
            td { class: "cell-desc",
                if let Some(desc) = categoria.description.as_ref().filter(|d| !d.trim().is_empty()) {
                    "{desc}"
                } else {
                    span { class: "muted", "Sin descripción" }
                }
            }
            td { class: "num muted", "{categoria.position}" }
            td { class: "cell-actions",
                div { class: "row-actions",
                    button {
                        class: "btn btn-ghost btn-small",
                        r#type: "button",
                        disabled: eliminando(),
                        onclick: editar,
                        "Editar"
                    }
                    button {
                        class: "btn btn-danger-ghost btn-small",
                        r#type: "button",
                        disabled: eliminando(),
                        onclick: eliminar,
                        if eliminando() { "Eliminando…" } else { "Eliminar" }
                    }
                }
                if let Some(mensaje) = error_borrar() {
                    p { class: "inline-error", role: "alert", "{mensaje}" }
                }
            }
        }
    }
}
