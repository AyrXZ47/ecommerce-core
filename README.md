# ecommerce-core

> [!IMPORTANT]
> **Integrado en PIGNUS V2.** Este núcleo de comercio fue absorbido como módulo
> `comercio` dentro de `AyrXZ47/PIGNUS` (backend único PIGNUS V2): la tienda
> pública conserva estas rutas y el panel admin vive ahora en el panel de PIGNUS
> bajo la sesión de empresa (`/api/comercio/admin/...`). Este repositorio queda
> como referencia histórica/licencia Apache 2.0 del núcleo original.


Núcleo reutilizable de e-commerce hecho en **Rust + Axum + MongoDB** con panel
de administración en **Dioxus**. Un solo backend multi-tienda alimenta el
frontend a medida de cada cliente (por ejemplo
[`homeritos-pingos`](https://github.com/AyrXZ47/homeritos-pingos)).

## Vista del panel admin

| Login | Dashboard |
| --- | --- |
| ![Login del panel admin](docs/screenshots/admin-login.png) | ![Dashboard del panel admin](docs/screenshots/admin-dashboard.png) |

![Catálogo de productos en el panel admin](docs/screenshots/admin-products.png)


## Qué incluye

- Catálogo: productos, variantes, categorías, stock, destacados, búsqueda y filtros.
- Carrito y checkout calculados en el servidor (precios, envío, descuentos, IVA incluido).
- Pagos con **Stripe Checkout** (webhook firmado) y modo `sandbox` para demos sin claves.
- Pedidos con seguimiento público por número + correo, estados y guía de paquetería.
- Panel admin (Dioxus): dashboard, productos con subida de imágenes, categorías,
  pedidos, descuentos, configuración de la tienda, correos y redes sociales.
- Correos transaccionales en español vía **Resend** (con outbox observable; sin API key queda en modo demo).
- Difusión automática al publicar un producto: página de Facebook (Graph API),
  Instagram Business (Graph API) y webhook genérico (Make/Zapier/n8n), más enlaces
  para compartir en WhatsApp/Facebook.
- Multi-tienda por cabecera `X-Store`; una instancia puede atender varios clientes.

## Estructura

```
ecommerce-core/
├── backend/        # API Axum + MongoDB + Stripe/Resend/Meta (binario `ecommerce-core`)
├── admin/          # Panel admin Dioxus 0.7 (SPA WASM)
├── seed-assets/    # Imágenes de demo para el seed
├── docs/API.md          # Contrato HTTP entre backend, admin y frontends de tienda
├── docs/ARCHITECTURE.md # Decisiones, flujo de compra, multi-tienda y límites
├── docs/DEPLOY.md       # Variables de entorno, Stripe, Resend, Meta y operación
├── docs/INTEGRATIONS.md # Notas de integraciones México (diciembre 2026)
├── Dockerfile.backend   # Imagen de producción del backend
└── docker-compose.yml   # Backend + MongoDB local
```

## Cómo correrlo en local

Requisitos: Rust estable con target `wasm32-unknown-unknown`, `dx` 0.7.10, MongoDB 7+.

```sh
mongod --dbpath /tmp/opencode/mongo-data --bind_ip 127.0.0.1 --port 27017

# 1. Sembrar tienda demo (Homerito's Pingos)
export SEED_ADMIN_EMAIL=admin@homeritos.mx SEED_ADMIN_PASSWORD='demo-1234'
cd backend && cargo run --bin seed

# 2. Backend en :3000
MONGODB_DB=ecommerce_core cargo run

# 3. Panel admin en :8081
cd ../admin && dx serve --platform web --port 8081

# 4. Frontend de tienda (repo aparte) en :8080
cd ../../homeritos-pingos && API_BASE=http://127.0.0.1:3000 dx serve --platform web
```

## Pruebas

```sh
cd backend && cargo test
cd admin && cargo check --target wasm32-unknown-unknown
```

Las pruebas de integración levantan Mongo local en una base `ecommerce_test_*`
y la borran al terminar. Ver `docs/API.md` para el contrato completo y
`docs/DEPLOY.md` para variables de entorno.


## Licencia

Todo el repositorio se distribuye bajo **Apache License 2.0** — ver [`LICENSE`](LICENSE).
