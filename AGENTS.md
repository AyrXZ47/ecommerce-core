# ecommerce-core

Núcleo reutilizable de e-commerce para clientes: backend Rust/Axum + MongoDB,
panel admin Dioxus y contrato HTTP documentado en `docs/API.md`.

Reglas globales (ponytail, commits, flujo OpenCode): `~/.config/opencode/AGENTS.md`.
Este archivo solo debe crecer con lo que sea distinto de este repo.

- Backlog: dotpm, proyecto `💻 Netrun`. No hay `TODO.md`.
- Repo público creado desde `template-open-commercial` (código Apache-2.0).
- Stack: Rust, Axum, MongoDB, Dioxus 0.7 (admin SPA WASM), Stripe, Resend, Meta Graph API.
- Arquitectura: `backend/` es un solo binario multi-tienda; `admin/` es el panel
  del dueño de la tienda; cada cliente tiene su propio repo de frontend que
  consume la API pública con la cabecera `X-Store: <slug>`.
- El contrato HTTP es `docs/API.md`: si cambia una ruta o un campo, se actualiza
  el documento en el mismo commit y se avisa/actualiza el frontend.
- Secretos (Stripe, Resend, Meta, MongoDB) solo por variables de entorno; nunca
  en el repo ni en la base de datos de la tienda.
- Aislamiento multi-tienda: toda consulta admin filtra por el `store_id` de la
  sesión; el de rutas públicas sale de `X-Store` / `DEFAULT_STORE_SLUG`.
- Pruebas: `cd backend && cargo test`; admin: `cd admin && cargo check --target wasm32-unknown-unknown`.
- Producción: `docs/DEPLOY.md`.
