//! Pantalla de acceso al panel (`POST /api/admin/login`).

use dioxus::prelude::*;

use crate::api;
use crate::{NavCtx, SessionCtx, Vista};

#[component]
pub fn LoginPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();

    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut mostrar_password = use_signal(|| false);
    let mut enviando = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);

    let aviso = (sesion.aviso_login)();

    let enviar = move |evento: FormEvent| {
        evento.prevent_default();
        if enviando() {
            return;
        }
        let correo = email().trim().to_string();
        let clave = password();
        if correo.is_empty() {
            error.set(Some("Escribe tu correo electrónico.".to_string()));
            return;
        }
        if !correo.contains('@') {
            error.set(Some("Revisa el correo electrónico.".to_string()));
            return;
        }
        if clave.is_empty() {
            error.set(Some("Escribe tu contraseña.".to_string()));
            return;
        }
        error.set(None);
        enviando.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        spawn(async move {
            match api::login(&correo, &clave).await {
                Ok(me) => {
                    navegacion.ir_limpio(Vista::Dashboard);
                    sesion.iniciar(me.admin, me.store);
                }
                Err(fallo) => {
                    enviando.set(false);
                    error.set(Some(fallo.message));
                }
            }
        });
    };

    rsx! {
        div { class: "login-shell",
            section { class: "login-brand", aria_label: "ecommerce-core administración",
                div { class: "login-brand-mark",
                    span { class: "brand-mark brand-mark-lg", aria_hidden: "true", "ec" }
                }
                div { class: "login-brand-copy",
                    p { class: "eyebrow light", "Administración de tienda" }
                    h1 { "ecommerce-core" }
                    p { class: "login-tagline",
                        "Catálogo, pedidos, envíos y configuración de tu tienda en un solo panel."
                    }
                }
                p { class: "login-brand-foot",
                    "Acceso privado para el equipo de la tienda. La sesión vive en una cookie segura."
                }
            }
            main { class: "login-panel",
                div { class: "login-form-wrap",
                    p { class: "eyebrow", "Panel admin" }
                    h2 { class: "login-title", "Inicia sesión" }
                    p { class: "login-lead",
                        "Entra con tu correo de administrador y tu contraseña."
                    }

                    if let Some(mensaje) = aviso {
                        div { class: "alert warn", role: "status", "{mensaje}" }
                    }
                    if let Some(mensaje) = error() {
                        div { class: "alert error", role: "alert", "{mensaje}" }
                    }

                    form { class: "stack-form", onsubmit: enviar, novalidate: false,
                        div { class: "field",
                            label { r#for: "login-email", "Correo electrónico" }
                            input {
                                id: "login-email",
                                class: "input",
                                r#type: "email",
                                name: "email",
                                autocomplete: "username",
                                placeholder: "admin@tutienda.mx",
                                required: true,
                                autofocus: true,
                                value: "{email}",
                                oninput: move |e| email.set(e.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "login-password", "Contraseña" }
                            div { class: "input-with-action",
                                input {
                                    id: "login-password",
                                    class: "input",
                                    r#type: if mostrar_password() { "text" } else { "password" },
                                    name: "password",
                                    autocomplete: "current-password",
                                    placeholder: "Tu contraseña",
                                    required: true,
                                    value: "{password}",
                                    oninput: move |e| password.set(e.value()),
                                }
                                button {
                                    class: "input-action",
                                    r#type: "button",
                                    aria_label: if mostrar_password() { "Ocultar contraseña" } else { "Mostrar contraseña" },
                                    aria_pressed: if mostrar_password() { "true" } else { "false" },
                                    onclick: move |_| mostrar_password.toggle(),
                                    if mostrar_password() { "Ocultar" } else { "Mostrar" }
                                }
                            }
                        }
                        button {
                            class: "btn btn-primary btn-block",
                            r#type: "submit",
                            disabled: enviando(),
                            if enviando() { "Entrando…" } else { "Entrar al panel" }
                        }
                    }
                    p { class: "login-hint",
                        "¿Olvidaste tu contraseña? Pide al responsable técnico de la tienda que la restablezca."
                    }
                }
            }
        }
    }
}
