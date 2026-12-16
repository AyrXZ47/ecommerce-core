//! Panel de administración de ecommerce-core (SPA Dioxus 0.7 / WASM).

mod api;
mod pages;
mod ui;

use dioxus::prelude::*;

use api::{AdminUser, ApiError, Store};

const ADMIN_CSS: Asset = asset!("/assets/admin.css");
const FAVICON: Asset = asset!("/assets/favicon.svg");

fn main() {
    dioxus::launch(App);
}

// ---------------------------------------------------------------------------
// Contextos y navegación
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct SessionCtx {
    pub admin: Signal<Option<AdminUser>>,
    pub store: Signal<Option<Store>>,
    pub aviso_login: Signal<Option<String>>,
}

impl SessionCtx {
    pub fn iniciar(mut self, admin: AdminUser, store: Store) {
        self.aviso_login.set(None);
        self.admin.set(Some(admin));
        self.store.set(Some(store));
    }

    pub fn cerrar(mut self) {
        self.admin.set(None);
        self.store.set(None);
    }

    pub fn actualizar_store(mut self, store: Store) {
        self.store.set(Some(store));
    }

    pub fn avisar(mut self, mensaje: impl Into<String>) {
        self.aviso_login.set(Some(mensaje.into()));
    }

    pub fn expirar(mut self) {
        self.aviso_login
            .set(Some("Tu sesión expiró. Inicia sesión de nuevo.".to_string()));
        self.admin.set(None);
        self.store.set(None);
    }

    pub fn manejar_error(self, error: &ApiError) -> String {
        if error.status == 401 {
            self.expirar();
            "Tu sesión expiró. Inicia sesión de nuevo.".to_string()
        } else {
            error.message.clone()
        }
    }
}

#[derive(Clone, Copy)]
pub struct NavCtx {
    pub vista: Signal<Vista>,
    pub toast: Signal<Option<String>>,
}

impl NavCtx {
    /// Navegación desde el menú: limpia cualquier aviso anterior.
    pub fn ir_limpio(mut self, vista: Vista) {
        self.toast.set(None);
        self.vista.set(vista);
    }

    pub fn ir_con_toast(mut self, vista: Vista, mensaje: impl Into<String>) {
        self.vista.set(vista);
        self.toast.set(Some(mensaje.into()));
    }

    pub fn aviso(mut self, mensaje: impl Into<String>) {
        self.toast.set(Some(mensaje.into()));
    }

    pub fn limpiar_toast(mut self) {
        self.toast.set(None);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Vista {
    Dashboard,
    Productos,
    ProductoForm(Option<String>),
    Categorias,
    Pedidos,
    PedidoDetalle(String),
    Descuentos,
    Configuracion,
    Correos,
    Redes,
    Contrasena,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seccion {
    Dashboard,
    Productos,
    Categorias,
    Pedidos,
    Descuentos,
    Configuracion,
    Correos,
    Redes,
    Contrasena,
}

impl Seccion {
    pub fn titulo(self) -> &'static str {
        match self {
            Seccion::Dashboard => "Dashboard",
            Seccion::Productos => "Productos",
            Seccion::Categorias => "Categorías",
            Seccion::Pedidos => "Pedidos",
            Seccion::Descuentos => "Descuentos",
            Seccion::Configuracion => "Configuración",
            Seccion::Correos => "Correos",
            Seccion::Redes => "Redes sociales",
            Seccion::Contrasena => "Cambiar contraseña",
        }
    }

    pub fn icono(self) -> &'static str {
        match self {
            Seccion::Dashboard => "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
            Seccion::Productos => "M21 8l-9-5-9 5v8l9 5 9-5V8zM3 8l9 5 9-5M12 13v8",
            Seccion::Categorias => "M4 6h16M4 12h16M4 18h10",
            Seccion::Pedidos => "M6 3h12v18l-3-2-3 2-3-2-3 2V3zM9 8h6M9 12h6",
            Seccion::Descuentos => "M20 12l-8 8-8-8V4h8l8 8zM8 8h.01",
            Seccion::Configuracion => "M4 6h10M18 6h2M4 12h2M10 12h10M4 18h12M20 18h0",
            Seccion::Correos => "M3 6h18v12H3zM3 7l9 6 9-6",
            Seccion::Redes => "M18 8a3 3 0 100-6 3 3 0 000 6zM6 15a3 3 0 100-6 3 3 0 000 6zM18 22a3 3 0 100-6 3 3 0 000 6zM8.6 12.5l6.8 3.9M8.6 11.5l6.8-3.9",
            Seccion::Contrasena => "M15 7a4 4 0 11-2.8 6.8L10 16H7v3H4v-3l7.2-7.2A4 4 0 0115 7zM15 8h.01",
        }
    }

    pub fn vista(self) -> Vista {
        match self {
            Seccion::Dashboard => Vista::Dashboard,
            Seccion::Productos => Vista::Productos,
            Seccion::Categorias => Vista::Categorias,
            Seccion::Pedidos => Vista::Pedidos,
            Seccion::Descuentos => Vista::Descuentos,
            Seccion::Configuracion => Vista::Configuracion,
            Seccion::Correos => Vista::Correos,
            Seccion::Redes => Vista::Redes,
            Seccion::Contrasena => Vista::Contrasena,
        }
    }
}

impl Vista {
    pub fn seccion(&self) -> Seccion {
        match self {
            Vista::Dashboard => Seccion::Dashboard,
            Vista::Productos | Vista::ProductoForm(_) => Seccion::Productos,
            Vista::Categorias => Seccion::Categorias,
            Vista::Pedidos | Vista::PedidoDetalle(_) => Seccion::Pedidos,
            Vista::Descuentos => Seccion::Descuentos,
            Vista::Configuracion => Seccion::Configuracion,
            Vista::Correos => Seccion::Correos,
            Vista::Redes => Seccion::Redes,
            Vista::Contrasena => Seccion::Contrasena,
        }
    }
}

const GRUPOS_NAV: &[(&str, &[Seccion])] = &[
    ("Resumen", &[Seccion::Dashboard]),
    (
        "Tienda",
        &[
            Seccion::Productos,
            Seccion::Categorias,
            Seccion::Pedidos,
            Seccion::Descuentos,
        ],
    ),
    ("Comunicación", &[Seccion::Correos, Seccion::Redes]),
    (
        "Configuración",
        &[Seccion::Configuracion, Seccion::Contrasena],
    ),
];

// ---------------------------------------------------------------------------
// Raíz
// ---------------------------------------------------------------------------

#[component]
fn App() -> Element {
    let admin = use_signal(|| Option::<AdminUser>::None);
    let store = use_signal(|| Option::<Store>::None);
    let aviso_login = use_signal(|| Option::<String>::None);
    let mut comprobando = use_signal(|| true);
    let vista = use_signal(|| Vista::Dashboard);
    let toast = use_signal(|| Option::<String>::None);

    let sesion = SessionCtx {
        admin,
        store,
        aviso_login,
    };
    use_context_provider(|| sesion);
    use_context_provider(|| NavCtx { vista, toast });

    // Restaurar la sesión desde la cookie HttpOnly `ec_session`.
    use_effect(move || {
        let sesion = SessionCtx {
            admin,
            store,
            aviso_login,
        };
        spawn(async move {
            match api::get_me().await {
                Ok(me) => sesion.iniciar(me.admin, me.store),
                Err(error) if error.status == 401 => {}
                Err(error) => sesion.avisar(format!(
                    "No se pudo comprobar tu sesión: {}",
                    error.message
                )),
            }
            comprobando.set(false);
        });
    });

    rsx! {
        document::Stylesheet { href: ADMIN_CSS }
        document::Link { rel: "icon", href: FAVICON, r#type: "image/svg+xml" }
        if comprobando() {
            Splash {}
        } else if (sesion.admin)().is_some() {
            AppShell {}
        } else {
            pages::login::LoginPage {}
        }
    }
}

#[component]
fn Splash() -> Element {
    rsx! {
        div { class: "splash", role: "status", aria_live: "polite",
            div { class: "brand-mark brand-mark-lg", aria_hidden: "true", "ec" }
            h1 { "ecommerce-core" }
            p { "Abriendo tu panel…" }
        }
    }
}

fn render_vista(vista: &Vista) -> Element {
    match vista {
        Vista::Dashboard => rsx! { pages::dashboard::DashboardPage {} },
        Vista::Productos => rsx! { pages::products::ProductsPage {} },
        Vista::ProductoForm(id) => rsx! {
            pages::products::ProductFormPage { id: id.clone() }
        },
        Vista::Categorias => rsx! { pages::categories::CategoriesPage {} },
        Vista::Pedidos => rsx! { pages::orders::OrdersPage {} },
        Vista::PedidoDetalle(id) => rsx! {
            pages::orders::OrderDetailPage { id: id.clone() }
        },
        Vista::Descuentos => rsx! { pages::discounts::DiscountsPage {} },
        Vista::Configuracion => rsx! { pages::settings::SettingsPage {} },
        Vista::Correos => rsx! { pages::outbox::OutboxPage {} },
        Vista::Redes => rsx! { pages::social::SocialPage {} },
        Vista::Contrasena => rsx! { pages::password::PasswordPage {} },
    }
}

#[component]
fn AppShell() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let admin = (sesion.admin)().unwrap_or_default();
    let store = (sesion.store)().unwrap_or_default();
    let vista_actual = (navegacion.vista)();

    let nombre_tienda = if store.name.trim().is_empty() {
        if store.slug.trim().is_empty() {
            "Mi tienda".to_string()
        } else {
            store.slug.clone()
        }
    } else {
        store.name.clone()
    };
    let nombre_admin = if admin.name.trim().is_empty() {
        admin.email.clone()
    } else {
        admin.name.clone()
    };
    let inicial = nombre_admin
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".to_string());
    let rol = match admin.role.as_str() {
        "owner" => "Propietario",
        "admin" => "Administrador",
        "staff" => "Equipo",
        other if !other.is_empty() => other,
        _ => "Administrador",
    };

    rsx! {
        a { class: "skip-link", href: "#contenido", "Saltar al contenido" }
        div { class: "app-shell",
            Sidebar {}
            div { class: "main-col",
                header { class: "topbar",
                    div { class: "topbar-store",
                        span { class: "eyebrow", "Tienda" }
                        strong { class: "topbar-store-name", "{nombre_tienda}" }
                        if !store.tagline.trim().is_empty() {
                            span { class: "topbar-tagline", " · {store.tagline}" }
                        }
                    }
                    div { class: "topbar-user",
                        span { class: "avatar", aria_hidden: "true", "{inicial}" }
                        div { class: "topbar-user-meta",
                            span { class: "topbar-user-name", "{nombre_admin}" }
                            span { class: "topbar-user-detail", "{admin.email} · {rol}" }
                        }
                    }
                }
                main { id: "contenido", class: "content", tabindex: "-1",
                    {render_vista(&vista_actual)}
                }
            }
        }
        if let Some(mensaje) = (navegacion.toast)() {
            div { class: "toast", role: "status", aria_live: "polite",
                span { class: "toast-text", "{mensaje}" }
                button {
                    class: "toast-close",
                    r#type: "button",
                    aria_label: "Cerrar aviso",
                    onclick: move |_| navegacion.limpiar_toast(),
                    "×"
                }
            }
        }
    }
}

#[component]
fn NavLink(seccion: Seccion, activa: bool) -> Element {
    let navegacion = use_context::<NavCtx>();
    rsx! {
        button {
            class: if activa { "nav-link activo" } else { "nav-link" },
            r#type: "button",
            aria_current: if activa { "page" } else { "false" },
            onclick: move |_| navegacion.ir_limpio(seccion.vista()),
            svg {
                class: "nav-icon",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.7",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "{seccion.icono()}" }
            }
            span { "{seccion.titulo()}" }
        }
    }
}

#[component]
fn Sidebar() -> Element {
    let sesion = use_context::<SessionCtx>();
    let navegacion = use_context::<NavCtx>();
    let mut saliendo = use_signal(|| false);
    let admin = (sesion.admin)().unwrap_or_default();
    let store = (sesion.store)().unwrap_or_default();
    let seccion_activa = (navegacion.vista)().seccion();

    let nombre_tienda = if store.name.trim().is_empty() {
        if store.slug.trim().is_empty() {
            "Mi tienda".to_string()
        } else {
            store.slug.clone()
        }
    } else {
        store.name.clone()
    };
    let nombre_admin = if admin.name.trim().is_empty() {
        admin.email.clone()
    } else {
        admin.name.clone()
    };

    let cerrar_sesion = move |_| {
        if saliendo() {
            return;
        }
        saliendo.set(true);
        let sesion = sesion;
        let navegacion = navegacion;
        spawn(async move {
            let _ = api::logout().await;
            sesion.cerrar();
            navegacion.ir_limpio(Vista::Dashboard);
        });
    };

    rsx! {
        aside { class: "sidebar",
            div { class: "sidebar-brand",
                div { class: "brand-mark", aria_hidden: "true", "ec" }
                div { class: "brand-copy",
                    span { class: "brand-name", "ecommerce-core" }
                    span { class: "brand-sub", "Panel de tienda" }
                }
            }
            nav { class: "sidebar-nav", aria_label: "Navegación principal",
                for &(grupo, secciones) in GRUPOS_NAV.iter() {
                    div { class: "nav-group", key: "{grupo}",
                        span { class: "nav-group-label", "{grupo}" }
                        div { class: "nav-links",
                            for seccion in secciones.iter().copied() {
                                NavLink {
                                    key: "{seccion.titulo()}",
                                    seccion,
                                    activa: seccion == seccion_activa,
                                }
                            }
                        }
                    }
                }
            }
            div { class: "sidebar-footer",
                div { class: "sidebar-store",
                    span { class: "sidebar-store-label", "Tienda activa" }
                    strong { class: "sidebar-store-name", "{nombre_tienda}" }
                }
                div { class: "sidebar-user",
                    div { class: "sidebar-user-meta",
                        span { class: "sidebar-user-name", "{nombre_admin}" }
                        span { class: "sidebar-user-mail", "{admin.email}" }
                    }
                    button {
                        class: "btn btn-logout",
                        r#type: "button",
                        disabled: saliendo(),
                        onclick: cerrar_sesion,
                        if saliendo() { "Saliendo…" } else { "Cerrar sesión" }
                    }
                }
            }
        }
    }
}
