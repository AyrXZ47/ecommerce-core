# Arquitectura de ecommerce-core

Un backend Rust/Axum multi-tienda con MongoDB, un panel admin Dioxus y un
contrato HTTP (`docs/API.md`) que consume el frontend de cada cliente.

## Piezas

| Pieza | Ruta | Responsabilidad |
| --- | --- | --- |
| API pública y admin | `backend/src/routes/` | Handlers Axum: catálogo, checkout, webhook Stripe, CRUD admin |
| Dominio | `backend/src/models.rs` | Structs serde del contrato; montos en centavos MXN |
| Sesiones y tenants | `backend/src/auth.rs` | Argon2id, cookie `ec_session` HttpOnly, extractores `TenantStore` y `AdminSession` |
| Base de datos | `backend/src/db.rs` | Conexión, índices únicos, contador de folios de pedido |
| Pagos | `backend/src/services/payments.rs` | Stripe Checkout hospedado + verificación `Stripe-Signature` |
| Pedidos e inventario | `backend/src/services/orders.rs` | Cálculo de totales, reserva/devolución atómica de stock, máquina de estados |
| Correos | `backend/src/services/email.rs` | Plantillas HTML en español, outbox, envío por Resend |
| Redes | `backend/src/services/social.rs` | Facebook Página, Instagram Business y webhook genérico al publicar |
| Seed | `backend/src/bin/seed.rs` | Tienda demo Homerito's Pingos, admin, catálogo, descuento y pedidos |
| Panel admin | `admin/` | SPA Dioxus 0.7 (WASM) con login, dashboard, catálogo, pedidos, ajustes |
| Frontend de tienda | repo aparte (`homeritos-pingos`) | SPA Dioxus 0.7 mobile-first que manda `X-Store` |

## Flujo de una compra

1. El frontend carga `GET /api/store`, categorías y productos (`X-Store: slug`).
2. El carrito vive en el navegador; el frontend valida el descuento con
   `POST /api/discounts/validate` solo como vista previa.
3. `POST /api/checkout` recalcula todo en el servidor: existencia y stock de
   cada variante, precio unitario, subtotal, descuento, envío (con umbral de
   envío gratis), IVA incluido y total.
4. Reserva stock atómicamente con filtros condicionales (`stock >= cantidad`),
   genera folio `HP-2026-0001` con un contador atómico por tienda y guarda el
   pedido como `pending_payment`.
5. Si el proveedor es `sandbox`, devuelve `redirect_url` al pago simulado y
   `POST /api/orders/{folio}/pay-sandbox` (con token secreto del pedido) lo
   marca pagado. Si es `stripe`, crea la sesión Checkout y devuelve su URL.
6. El webhook `/webhooks/stripe` verifica la firma y, solo con
   `payment_status=paid`, marca el pedido pagado (idempotente), registra los
   correos al dueño y al cliente, y responde 200.
7. El admin prepara el pedido, pone guía y estado `shipped`; se envía el correo
   con la guía y el cliente puede consultarlo en `/seguimiento`.
8. Si la sesión de Stripe expira o el admin cancela, se devuelve el stock una
   sola vez (`stock_restored`).

## Multi-tienda y seguridad

- Las rutas públicas resuelven la tienda por `X-Store` o `?store=` (default
  `DEFAULT_STORE_SLUG`). Las rutas admin toman `store_id` de la sesión y todas
  las consultas filtran por ese `store_id`.
- La sesión admin es un token aleatorio de 32 bytes guardado en `sessions` y
  enviado en cookie `HttpOnly`, `SameSite=Lax` y `Secure` si el sitio es https.
  Se puede revocar en logout; vence según `SESSION_TTL_HOURS`.
- Contraseñas con Argon2id; límite de 10 intentos fallidos de login por correo
  cada 5 minutos (memoria del proceso).
- Subida de imágenes: máximo 5 MB, tipos permitidos y validación de bytes
  mágicos (no confía en el `Content-Type` declarado); se sirven desde
  `/media/{id}` con `X-Content-Type-Options: nosniff`.
- CORS con credenciales limitado a `ALLOWED_ORIGINS`; cabeceras `nosniff`,
  `X-Frame-Options: DENY` y `Referrer-Policy`.
- Secretos únicamente por variables de entorno; nunca se guardan en tienda ni
  en el repositorio.

## Decisiones y límites actuales

- **Stripe Checkout hospedado** en vez de guardar tarjetas: cero alcance PCI.
  Se cobra una línea con el total final para que el monto coincida con el
  pedido; los reembolsos se hacen desde Stripe y se registran en la nota admin
  (el MVP no llama a la API de refunds).
- **Payments está aislado** en `services/payments.rs`; para añadir Mercado Pago,
  Conekta o Clip basta implementar el adaptador que devuelva `redirect_url`.
- **Reserva de stock al crear el pedido** evita sobreventa. Cada pedido guarda
  `expires_at` (60 min por defecto, configurable con `ORDER_RESERVATION_MINUTES`);
  al vencerse se libera stock de forma perezosa al consultar/crear pedidos, y
  Stripe recibe el mismo `expires_at`. La cancelación es atómica
  (`find_one_and_update` condicional), así que devuelve stock una sola vez
  aunque el admin y el webhook cancelen a la vez. Un pago tardío sobre un
  pedido ya cancelado se registra como `payment.status=paid` con nota admin y
  aviso al dueño, sin devolver stock dos veces.
- **Límites en memoria** por IP/cliente en login, checkout, seguimiento,
  newsletter, descuentos y pago sandbox; además de límite por correo en login.
- **Correos**: si `RESEND_API_KEY` está vacío, cada correo queda en el outbox
  como `skipped` para revisar plantilla y destinatario en modo demo. No hay
  reintento automático todavía.
- **Redes**: los fallos de Meta nunca bloquean la publicación del producto; se
  registran en `social_posts` con estado `failed`/`skipped`.
- **Un pago por pedido**: no hay carrito persistido en servidor ni cuentas de
  clientes; el seguimiento es por folio + correo o token del pedido.
- **Impuestos**: precios con IVA incluido y desglose informativo (`tax_cents`);
  la facturación CFDI se hace con el PAC del despacho de la tienda.
