//! Cambio de contraseña del administrador.

use dioxus::prelude::*;

use crate::api;
use crate::ui::{alerta_error, alerta_info, alerta_ok};
use crate::SessionCtx;

#[component]
pub fn PasswordPage() -> Element {
    let sesion = use_context::<SessionCtx>();
    let mut actual = use_signal(String::new);
    let mut nueva = use_signal(String::new);
    let mut confirmacion = use_signal(String::new);
    let mut guardando = use_signal(|| false);
    let mut error = use_signal(|| Option::<String>::None);
    let mut exito = use_signal(|| Option::<String>::None);

    let guardar = move |evento: FormEvent| {
        evento.prevent_default();
        if guardando() {
            return;
        }
        exito.set(None);
        let actual_val = actual();
        let nueva_val = nueva();
        if actual_val.is_empty() {
            error.set(Some("Escribe tu contraseña actual.".to_string()));
            return;
        }
        if nueva_val.chars().count() < 8 {
            error.set(Some(
                "La nueva contraseña debe tener al menos 8 caracteres.".to_string(),
            ));
            return;
        }
        if nueva_val == actual_val {
            error.set(Some(
                "La nueva contraseña debe ser distinta a la actual.".to_string(),
            ));
            return;
        }
        if confirmacion() != nueva_val {
            error.set(Some("La confirmación no coincide con la nueva contraseña.".to_string()));
            return;
        }
        error.set(None);
        guardando.set(true);
        let sesion = sesion;
        spawn(async move {
            match api::change_password(&actual_val, &nueva_val).await {
                Ok(_) => {
                    guardando.set(false);
                    actual.set(String::new());
                    nueva.set(String::new());
                    confirmacion.set(String::new());
                    exito.set(Some("Contraseña actualizada correctamente.".to_string()));
                }
                Err(fallo) => {
                    guardando.set(false);
                    error.set(Some(sesion.manejar_error(&fallo)));
                }
            }
        });
    };

    rsx! {
        div { class: "page",
            header { class: "page-head",
                div {
                    p { class: "eyebrow", "Cuenta" }
                    h1 { "Cambiar contraseña" }
                    p { class: "lead", "Actualiza la contraseña con la que entras al panel." }
                }
            }
            div { class: "narrow-panel",
                section { class: "panel", aria_label: "Cambiar contraseña",
                    div { class: "panel-head",
                        div {
                            h2 { class: "panel-title", "Seguridad de la cuenta" }
                            p { class: "panel-sub", "Mínimo 8 caracteres. La sesión actual se mantiene activa." }
                        }
                    }
                    {alerta_info("Si cambias la contraseña por seguridad, cierra sesión en los dispositivos que ya no uses.")}
                    if let Some(mensaje) = error() {
                        {alerta_error(&mensaje)}
                    }
                    if let Some(mensaje) = exito() {
                        {alerta_ok(&mensaje)}
                    }
                    form { class: "stack-form", onsubmit: guardar,
                        div { class: "field",
                            label { r#for: "pass-actual", "Contraseña actual *" }
                            input {
                                id: "pass-actual",
                                class: "input",
                                r#type: "password",
                                autocomplete: "current-password",
                                required: true,
                                value: "{actual}",
                                oninput: move |e| actual.set(e.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "pass-nueva", "Nueva contraseña *" }
                            input {
                                id: "pass-nueva",
                                class: "input",
                                r#type: "password",
                                autocomplete: "new-password",
                                required: true,
                                minlength: "8",
                                value: "{nueva}",
                                oninput: move |e| nueva.set(e.value()),
                            }
                            span { class: "field-hint", "Al menos 8 caracteres." }
                        }
                        div { class: "field",
                            label { r#for: "pass-confirmar", "Confirmar nueva contraseña *" }
                            input {
                                id: "pass-confirmar",
                                class: "input",
                                r#type: "password",
                                autocomplete: "new-password",
                                required: true,
                                value: "{confirmacion}",
                                oninput: move |e| confirmacion.set(e.value()),
                            }
                        }
                        div { class: "form-actions",
                            button {
                                class: "btn btn-primary",
                                r#type: "submit",
                                disabled: guardando(),
                                if guardando() { "Actualizando…" } else { "Actualizar contraseña" }
                            }
                        }
                    }
                }
            }
        }
    }
}
