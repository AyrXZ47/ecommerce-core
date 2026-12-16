# API de ecommerce-core

Contrato HTTP entre el backend (`backend/`), el panel admin (`admin/`) y cualquier
frontend de tienda (por ejemplo `homeritos-pingos`).

## Convenciones

- Base local: `http://127.0.0.1:3000` (configurable con `API_BASE` en cada frontend).
- Formato: JSON en `snake_case`, montos **enteros en centavos de MXN** (`price_cents: 129900` = $1,299.00).
- Fechas: RFC 3339 en UTC (`2026-12-16T18:30:00Z`). Los `id` viajan como string hex de 24 caracteres.
- Multi-tenant: las rutas públicas leen la tienda de la cabecera `X-Store: <slug>`
  (o del query `?store=<slug>`; si no, `DEFAULT_STORE_SLUG` del servidor).
- Admin: cookie de sesión `ec_session` (HttpOnly, SameSite=Lax, Secure en https).
  El panel debe mandar `credentials: "include"`. El `store_id` sale de la sesión, nunca del body.
- Errores: status HTTP + `{ "error": "mensaje en español" }`.
- Listas paginadas: `{ "items": [...], "total": 12 }`.

## Público (tienda)

### `GET /health`
`{ "ok": true, "db": "ok" }`

### `GET /api/store`
```json
{
  "slug": "homeritos-pingos",
  "name": "Homerito's Pingos",
  "tagline": "Ropones de bautizo hechos a mano",
  "description": "...",
  "logo_url": "/media/…",
  "email": "hola@ejemplo.mx",
  "phone": "+52 123 456 7890",
  "whatsapp": "+521234567890",
  "address": "Avenida Independencia esq. Francisco García Salinas, Loreto, Zacatecas, 98800",
  "currency": "MXN",
  "tax_included": true,
  "tax_rate": 0.16,
  "announcement": "Envío gratis a todo México en compras desde $1,500",
  "shipping_methods": [
    { "id": "estandar", "name": "Envío estándar", "description": "Paquetería nacional", "price_cents": 18000, "free_threshold_cents": 150000, "estimated_days": "3 a 6 días hábiles" },
    { "id": "local", "name": "Entrega en Loreto", "description": "Coordinamos por WhatsApp", "price_cents": 0, "free_threshold_cents": null, "estimated_days": "1 a 2 días" }
  ],
  "social_links": { "facebook": "https://www.facebook.com/profile.php?id=100087053073873", "instagram": null, "whatsapp": "https://wa.me/521234567890", "tiktok": null },
  "policies": { "shipping": "...", "returns": "...", "privacy": "...", "terms": "..." }
}
```

### `GET /api/categories`
`{ "items": [{ "id", "name", "slug", "description", "position" }] }`

### `GET /api/products?category=&q=&featured=&sort=&limit=&offset=`
- `sort`: `featured` (default) | `newest` | `price_asc` | `price_desc` | `name`.
- Solo devuelve productos con `status: "active"`.
- `featured`: `true` filtra destacados.

```json
{
  "items": [{
    "id": "…",
    "name": "Ropón de bautizo «Paz»",
    "slug": "ropon-de-bautizo-paz",
    "description": "…",
    "story": "…",
    "price_cents": 189900,
    "compare_at_price_cents": 219900,
    "sku": "HP-PAZ-01",
    "stock": 6,
    "category_id": "…",
    "category_name": "Ropones de bautizo",
    "category_slug": "ropones-de-bautizo",
    "images": ["/media/…"],
    "tags": ["bautizo", "edición limitada"],
    "featured": true,
    "status": "active",
    "variants": [
      { "id": "rn", "name": "Recién nacido", "sku": "HP-PAZ-RN", "price_cents": null, "stock": 3 },
      { "id": "3m", "name": "3 a 6 meses", "sku": "HP-PAZ-3M", "price_cents": null, "stock": 3 }
    ],
    "created_at": "…",
    "updated_at": "…",
    "published_at": "…"
  }],
  "total": 1
}
```

### `GET /api/products/{slug}`
Un `Product` o 404.

### `POST /api/discounts/validate`
Body `{ "code": "BAUTIZO10", "subtotal_cents": 189900 }` ->
`{ "valid": true, "code": "BAUTIZO10", "discount_cents": 18990, "message": null }`.

### `POST /api/checkout`
Body:
```json
{
  "customer": { "name": "María Pérez", "email": "maria@example.com", "phone": "4921234567" },
  "shipping_address": {
    "line1": "Av. Independencia 120", "line2": null, "city": "Loreto",
    "state": "Zacatecas", "postal_code": "98800", "country": "MX", "references": "Casa blanca"
  },
  "items": [{ "product_id": "…", "variant_id": "rn", "quantity": 1 }],
  "shipping_method_id": "estandar",
  "discount_code": "BAUTIZO10",
  "customer_note": null
}
```
Respuesta:
```json
{
  "order_number": "HP-2026-0001",
  "order_token": "hex-secreto-para-consultar-el-pedido",
  "subtotal_cents": 189900,
  "discount_cents": 18990,
  "shipping_cents": 0,
  "tax_cents": 23574,
  "total_cents": 170910,
  "currency": "MXN",
  "payment_provider": "sandbox",
  "redirect_url": "http://127.0.0.1:8080/checkout/simulado?order=HP-2026-0001&token=…"
}
```
- Con `payment_provider: "stripe"`, `redirect_url` es la URL de Stripe Checkout.
- Con `payment_provider: "sandbox"`, el frontend navega a `redirect_url` y ahí ofrece pagar
  llamando a `POST /api/orders/{order_number}/pay-sandbox`.
- Los precios, stock, envío, descuento e IVA se recalculan siempre en el servidor.

### `POST /api/orders/{order_number}/pay-sandbox`
Body `{ "token": "…" }` -> `{ "status": "paid", "order_number": "…" }`.
Solo funciona si la tienda usa `sandbox` y el pedido está `pending_payment`.

### `GET /api/orders/{order_number}?token=…`
Resumen público del pedido para la página de éxito / seguimiento:
```json
{
  "order_number": "HP-2026-0001", "status": "paid", "payment_status": "paid",
  "created_at": "…", "paid_at": "…", "subtotal_cents": 189900, "discount_cents": 18990,
  "shipping_cents": 0, "tax_cents": 23574, "total_cents": 170910, "currency": "MXN",
  "customer": { "name": "María Pérez", "email": "maria@example.com" },
  "shipping_address": { "line1": "…", "line2": null, "city": "…", "state": "…", "postal_code": "…", "country": "MX", "references": null },
  "shipping_method": { "id": "estandar", "name": "Envío estándar" },
  "items": [{ "name": "…", "variant_name": "Recién nacido", "unit_price_cents": 189900, "quantity": 1, "line_total_cents": 189900, "image": "/media/…" }],
  "fulfillment": { "carrier": null, "tracking_number": null, "tracking_url": null, "shipped_at": null, "delivered_at": null }
}
```

### `POST /api/orders/track`
Body `{ "order_number": "HP-2026-0001", "email": "maria@example.com" }` -> mismo resumen público.

### `POST /api/newsletter`
Body `{ "email": "…" }` -> `{ "ok": true }`.

### `GET /media/{id}`
Binario de la imagen (`Content-Type` real, `Cache-Control: public, max-age=31536000, immutable`).

## Admin

Todas requieren cookie `ec_session` (401 si falta). Login público.

### `POST /api/admin/login`
Body `{ "email": "…", "password": "…" }` -> `{ "admin": { "id", "email", "name", "role" }, "store": {StoreAdmin} }`
y `Set-Cookie: ec_session=…; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800` (+ `Secure` si https).

### `POST /api/admin/logout` -> `{ "ok": true }` (borra cookie y sesión)
### `GET /api/admin/me` -> `{ "admin": {…}, "store": {StoreAdmin} }`
### `POST /api/admin/change-password` body `{ "current_password": "…", "new_password": "…" }` -> `{ "ok": true }`

`StoreAdmin` = `StorePublic` + `{ "id": "…", "active": true, "social_settings": { "facebook_page_id": null, "instagram_business_id": null, "webhook_url": null, "auto_share_on_publish": true }, "updated_at": "…" }`.

### `GET /api/admin/dashboard`
```json
{
  "revenue_paid_cents": 458910,
  "orders_count": 4,
  "paid_orders_count": 3,
  "pending_orders_count": 1,
  "active_products": 6,
  "low_stock_products": 1,
  "recent_orders": [{ "id", "order_number", "status", "total_cents", "customer": { "name", "email" }, "created_at" }],
  "top_products": [{ "name", "quantity", "revenue_cents" }],
  "daily_sales": [{ "date": "2026-12-16", "revenue_cents": 0, "orders": 0 }]
}
```
`daily_sales` trae los últimos 14 días.

### Productos
- `GET /api/admin/products?q=&status=` -> `{ "items": [Product], "total" }`
- `GET /api/admin/products/{id}` -> `Product`
- `POST /api/admin/products` body `ProductInput` -> `Product` (201)
- `PUT /api/admin/products/{id}` body `ProductInput` -> `Product`
- `DELETE /api/admin/products/{id}` -> `{ "ok": true }` (soft-delete: `status: "archived"`)
- `POST /api/admin/products/{id}/publish` -> `{ "product": Product }` (pone `status: "active"`, `published_at` y dispara redes sociales si está configurado)
- `POST /api/admin/products/{id}/share` -> `{ "product": Product, "posts": [SocialPost] }` (comparte ahora, sin cambiar status)

`ProductInput`:
```json
{
  "name": "Ropón de bautizo «Paz»",
  "slug": "ropon-de-bautizo-paz",
  "description": "…", "story": "…",
  "price_cents": 189900, "compare_at_price_cents": 219900,
  "sku": "HP-PAZ-01", "stock": 6,
  "category_id": "…",
  "images": ["/media/…"],
  "tags": ["bautizo"],
  "featured": true,
  "status": "draft",
  "variants": [{ "id": "rn", "name": "Recién nacido", "sku": "HP-PAZ-RN", "price_cents": null, "stock": 3 }]
}
```
Si `slug` viene vacío se deriva de `name`. Si `variants` viene vacío se usa `stock` y `price_cents` base. `id` de variante se deriva del nombre si no viene.

### Categorías
- `GET /api/admin/categories` -> `{ "items": [Category], "total" }`
- `POST /api/admin/categories` body `{ "name", "slug"?, "description"?, "position"? }` -> `Category`
- `PUT /api/admin/categories/{id}` mismo body -> `Category`
- `DELETE /api/admin/categories/{id}` -> `{ "ok": true }`

### Media
- `POST /api/admin/media` body `{ "filename": "foto.jpg", "content_type": "image/jpeg", "data_base64": "…" }` -> `{ "id", "url": "/media/…", "filename", "content_type", "size" }` (máximo 5 MB decodificado; tipos: jpeg, png, webp, gif, avif).

### Pedidos
- `GET /api/admin/orders?status=&q=` -> `{ "items": [AdminOrder], "total" }`
- `GET /api/admin/orders/{id}` -> `AdminOrder`
- `PATCH /api/admin/orders/{id}` body `{ "status"?, "admin_note"?, "fulfillment": { "carrier"?, "tracking_number"?, "tracking_url"?, "tracking_note"? } }` -> `AdminOrder`
  - Estados: `pending_payment`, `paid`, `processing`, `shipped`, `delivered`, `cancelled`.
  - Al pasar a `shipped` envía correo al cliente con la guía.
  - Al cancelar un pedido pagado devuelve stock (el reembolso en Stripe se hace aparte).
- `AdminOrder` = resumen público + `payment` (`provider`, `status`, `stripe_session_id`, `stripe_payment_intent`, `paid_at`), `admin_note`, `customer_note`, `discount_code`, `fulfillment` completo, `updated_at`, `shipping_method_id`, `items` con `product_id`, `variant_id`, `slug`, `sku`, `image`.

### Descuentos
- `GET /api/admin/discounts` -> `{ "items": [Discount], "total" }`
- `POST /api/admin/discounts` body `{ "code": "BAUTIZO10", "kind": "percent"|"fixed", "value": 10, "min_subtotal_cents": null, "active": true, "expires_at": null, "usage_limit": null }`
  - `percent`: `value` 1–100; `fixed`: `value` en centavos.
- `PUT /api/admin/discounts/{id}` mismo body -> `Discount`
- `DELETE /api/admin/discounts/{id}` -> `{ "ok": true }`

`Discount`: `{ "id", "code", "kind", "value", "min_subtotal_cents", "active", "expires_at", "usage_limit", "used_count", "created_at" }`.

### Configuración
- `GET /api/admin/settings` -> `StoreAdmin`
- `PUT /api/admin/settings` body parcial de `StoreAdmin`:
  `name`, `tagline`, `description`, `logo_url`, `email`, `phone`, `whatsapp`, `address`, `announcement`, `tax_included`, `tax_rate`, `shipping_methods`, `social_links`, `policies`, `social_settings` (sin tokens: los tokens de Meta/Stripe/Resend viven en variables de entorno del servidor).

### Correos y redes
- `GET /api/admin/outbox?limit=50` -> `{ "items": [EmailOutbox], "total" }`
- `GET /api/admin/social-posts?limit=50` -> `{ "items": [SocialPost], "total" }`

`EmailOutbox`: `{ "id", "kind", "to", "subject", "status", "provider", "error", "order_id", "created_at", "sent_at" }`.
`SocialPost`: `{ "id", "product_id", "product_name", "platform", "status", "external_id", "error", "created_at", "posted_at" }`.

### Webhook Stripe
`POST /webhooks/stripe` (sin cookie). Valida `Stripe-Signature` con `STRIPE_WEBHOOK_SECRET` y procesa
`checkout.session.completed` y `checkout.session.expired`. Responde `200` rápido; errores de firma `400`.

## Variables de entorno del backend

| Variable | Default | Uso |
| --- | --- | --- |
| `MONGODB_URI` | `mongodb://127.0.0.1:27017` | Conexión MongoDB |
| `MONGODB_DB` | `ecommerce_core` | Base de datos |
| `BIND_ADDR` | `127.0.0.1:3000` | Escucha HTTP |
| `ALLOWED_ORIGINS` | `http://127.0.0.1:8080,http://localhost:8080,http://127.0.0.1:8081,http://localhost:8081` | CORS con credenciales |
| `DEFAULT_STORE_SLUG` | `homeritos-pingos` | Tienda si no hay `X-Store` |
| `STOREFRONT_BASE_URL` | `http://127.0.0.1:8080` | URLs de éxito/cancelación y de compartir |
| `PUBLIC_API_URL` | `http://127.0.0.1:3000` | URL pública del backend para construir URLs absolutas de `/media` en Meta |
| `ADMIN_BASE_URL` | `http://127.0.0.1:8081` | Botón “ver tienda” del admin |
| `SESSION_TTL_HOURS` | `168` | Duración de sesión admin |
| `ORDER_RESERVATION_MINUTES` | `60` | Minutos que un pedido pendiente reserva stock (también se pasa a Stripe como `expires_at`, mínimo 30) |
| `PAYMENT_PROVIDER` | `sandbox` | `sandbox` o `stripe` |
| `STRIPE_SECRET_KEY` | vacío | Requerido con `PAYMENT_PROVIDER=stripe` |
| `STRIPE_WEBHOOK_SECRET` | vacío | Firma del webhook |
| `STRIPE_CURRENCY` | `mxn` | Moneda Stripe |
| `RESEND_API_KEY` | vacío | Envío real de correos; vacío = outbox queda `skipped` |
| `EMAIL_FROM` | `Homerito's Pingos <hola@ejemplo.mx>` | Remitente |
| `NOTIFY_EMAIL` | vacío | Correo de la tienda para avisos de venta (si falta usa `store.email`) |
| `META_PAGE_ID` | vacío | Página de Facebook para publicar |
| `META_PAGE_ACCESS_TOKEN` | vacío | Token de página (pages_manage_posts) |
| `META_GRAPH_VERSION` | `v27.0` | Versión Graph API |
| `INSTAGRAM_BUSINESS_ID` | vacío | Cuenta IG business (requiere token de página) |
| `SOCIAL_WEBHOOK_URL` | vacío | Webhook genérico (Make/Zapier/n8n) al publicar producto |
| `SOCIAL_WEBHOOK_SECRET` | vacío | Se manda en `X-Webhook-Secret` |
| `SEED_ADMIN_EMAIL` | — | Seed |
| `SEED_ADMIN_PASSWORD` | — | Seed (mín. 8) |
| `SEED_STORE_SLUG` | `homeritos-pingos` | Seed |
