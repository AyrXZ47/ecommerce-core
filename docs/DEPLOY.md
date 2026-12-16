# Despliegue y entorno

`ecommerce-core` es un servicio Rust/Axum + MongoDB. El panel `admin/` y cada
frontend de tienda (por ejemplo `homeritos-pingos/`) son sitios estáticos WASM
que consumen la API.

## 1. Backend

Requisitos: Rust 1.99+ (o Docker) y MongoDB 7+ (local, Atlas o el plugin de
Railway).

```sh
cd backend
cargo build --release --bin ecommerce-core
MONGODB_URI="mongodb+srv://..." \
MONGODB_DB=produccion \
ALLOWED_ORIGINS="https://homeritospingos.mx,https://admin.homeritospingos.mx" \
STOREFRONT_BASE_URL="https://homeritospingos.mx" \
PUBLIC_API_URL="https://api.homeritospingos.mx" \
ADMIN_BASE_URL="https://admin.homeritospingos.mx" \
PAYMENT_PROVIDER=stripe \
STRIPE_SECRET_KEY=sk_live_... \
STRIPE_WEBHOOK_SECRET=whsec_... \
RESEND_API_KEY=re_... \
EMAIL_FROM="Homerito's Pingos <hola@homeritospingos.mx>" \
./target/release/ecommerce-core
```

Todas las variables están en `backend/.env.example` y documentadas en
`docs/API.md`. Nunca se versiona `backend/.env`.

### Multi-tienda

Una sola instancia atiende varias tiendas: cada tienda es un documento en
`stores` con un `slug`. El frontend manda `X-Store: <slug>` en cada petición
pública. El panel admin resuelve la tienda desde la sesión (`ec_session`), así
que una cuenta nunca ve datos de otra tienda.

Para crear una tienda nueva:

1. Crea el documento de la tienda y su admin (seed o script/CLI de despliegue;
   el seed actual crea la tienda demo de Homerito's).
2. Copia/crea el repo de frontend del cliente usando `homeritos-pingos` como
   base, cambia `X-Store`, branding, assets y textos.
3. Da de alta productos, categorías, envíos y políticas desde el panel admin.

## 2. Panel admin y frontend

```sh
# El build release de dx usa wasm-bindgen y wasm-opt (binaryen):
# en NixOS: nix shell nixpkgs#binaryen nixpkgs#lld
cd admin && dx build --platform web --release
cd ../homeritos-pingos && dx build --platform web --release
```

Dioxus 0.7 deja el bundle en `target/dx/<app>/release/web/public/` (no en
`dist/`). En desarrollo `dx serve --platform web --addr 127.0.0.1 --port 8081`
funciona sin wasm-opt.

Ambos se pueden publicar en Cloudflare Pages, Netlify, Railway (static) o
Nginx. El WASM lleva compilada la URL de la API: define `API_BASE` al hacer
build (`API_BASE=https://api.tu-dominio.mx dx build ...`). Añade esa URL a
`ALLOWED_ORIGINS` del backend.

## 3. Stripe

1. Crea la cuenta Stripe México y activa pagos con tarjeta (y OXXO/SPEI si los
   usas).
2. Configura `PAYMENT_PROVIDER=stripe`, `STRIPE_SECRET_KEY` y
   `STRIPE_WEBHOOK_SECRET`.
3. En Stripe > Developers > Webhooks agrega el endpoint
   `https://api.tu-dominio.mx/webhooks/stripe` con los eventos:
   - `checkout.session.completed`
   - `checkout.session.async_payment_succeeded` (por si habilitas OXXO/SPEI)
   - `checkout.session.async_payment_failed`
   - `checkout.session.expired`
4. El backend verifica `Stripe-Signature` (HMAC-SHA256 sobre `{t}.{payload}`,
   tolerancia 5 min) y marca pagado cuando `payment_status == "paid"`. El
   stock se reserva al crear el pedido y se libera si la sesión expira o el
   admin cancela. OXXO/SPEI son pagos diferidos: no se cumple el pedido hasta
   `async_payment_succeeded`.
5. Para pruebas locales sin Stripe usa `PAYMENT_PROVIDER=sandbox`.

> Alternativas en México: Mercado Pago (Checkout Pro, confianza local),
> Conekta, Clip y PayPal. El contrato `POST /api/checkout` devuelve
> `redirect_url`, así que integrar otra pasarela es añadir un adaptador en
> `backend/src/services/payments.rs` sin tocar el frontend.

## 4. Correos (Resend)

- Crea una API key en Resend, verifica el dominio remitente (SPF/DKIM/DMARC) y
  define `RESEND_API_KEY`, `EMAIL_FROM` y `NOTIFY_EMAIL` (correo del dueño de
  la tienda).
- Sin `RESEND_API_KEY` los correos quedan en la colección `email_outbox` con
  estado `skipped`, visible en el panel (modo demo).
- Se envían: aviso de nueva venta al dueño, confirmación al cliente y aviso de
  envío con guía cuando el admin marca el pedido como `shipped`.
- La tienda es responsable del empaque y la paquetería. El panel muestra la
  dirección de envío y permite capturar paquetería, número de guía y URL de
  rastreo; el cliente recibe todo por correo y puede consultar su pedido en
  `/seguimiento`.

## 5. Publicación automática en redes

Al publicar un producto (o con el botón «Compartir ahora») se registran tres
resultados en `social_posts` visibles en el panel:

- **Facebook Página** (`POST /{page_id}/feed`): define `META_PAGE_ID` y
  `META_PAGE_ACCESS_TOKEN` (token de página con `pages_manage_posts`; el
  `facebook_page_id` por tienda se puede guardar en Ajustes). Con tu propia
  app en modo desarrollo y siendo admin de la página basta para tus páginas;
  para páginas de clientes se requiere App Review/negocio verificado.
- **Instagram Business** (`POST /{ig_id}/media` + `media_publish`): define
  `INSTAGRAM_BUSINESS_ID` (o en Ajustes) y el mismo token de página con
  `instagram_content_publish`. Requiere imagen en URL pública HTTPS (por eso
  `PUBLIC_API_URL` debe ser https en producción).
- **Webhook genérico**: `SOCIAL_WEBHOOK_URL` o el webhook por tienda en
  Ajustes; manda un JSON con el producto y `share_text`. Conecta Make, Zapier
  o n8n para publicar en otras redes sin pelear con tokens de Meta. Se envía
  `X-Webhook-Secret` si defines `SOCIAL_WEBHOOK_SECRET`.

Sin credenciales, cada publicación queda `skipped` con el motivo en el panel;
nunca bloquea el guardado del producto. También se pueden compartir enlaces
manuales de Facebook/WhatsApp desde el producto.

## 6. Respaldos y operación

- MongoDB Atlas: activa backups continuos y prueba una restauración.
  Local: `mongodump --uri="$MONGODB_URI" --db="$MONGODB_DB"`.
- Monitorea `/health` (HTTP 200 con `{ok:true, db:"ok"}`).
- Legal México: revisar aviso de privacidad (LFPDPPP vigente), términos,
  devoluciones (LFPC) y facturación CFDI con contador/abogado. Las políticas
  del seed son borradores editables desde Ajustes.
