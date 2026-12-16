# Notas de integraciones (diciembre 2026)

Resumen de decisiones y referencias oficiales. Verificar límites y versiones
en el panel de cada proveedor antes de pasar a producción.

## Pagos

- **Stripe Checkout hospedado** (`POST https://api.stripe.com/v1/checkout/sessions`,
  form-urlencoded, Bearer secret key). `locale=es`, moneda `mxn`, montos en
  centavos. El backend cobra una línea con el total ya calculado (productos −
  descuento + envío) para que coincida exactamente con el recibo; la sesión
  guarda `metadata.order_id`.
- **Webhook**: cabecera `Stripe-Signature: t=...,v1=...`; se valida HMAC-SHA256
  sobre `{t}.{payload}` con tolerancia de 5 minutos y se aceptan múltiples
  `v1`. Se cumplen pedidos solo con `payment_status == "paid"`:
  `checkout.session.completed`, `checkout.session.async_payment_succeeded`;
  se libera stock con `checkout.session.expired` y
  `async_payment_failed`.
- **México**: tarjeta es la base; OXXO (pago en efectivo, confirmación
  diferida, sin reembolsos automáticos) y SPEI (vía bank transfers/customer
  balance) requieren configuración/atención especial. MSI se configura en el
  Dashboard de Stripe México. Por defecto el adaptador pide `card`.
- **Otras pasarelas**: Mercado Pago Checkout Pro (marca local, efectivo/SPEI),
  Conekta (MX, efectivo/SPEI/BNPL), Clip (omnicanal), PayPal (internacional).
  Stripe se queda como opción principal por DX, Checkout hospedado y facilidad
  para crecer; el adaptador está aislado en `backend/src/services/payments.rs`.

## Redes sociales al publicar producto

- **Facebook Página**: `POST https://graph.facebook.com/{version}/{page-id}/feed`
  con `message`, `link`, `access_token`. Token de página con tareas
  `CREATE_CONTENT` y permisos `pages_manage_posts`, `pages_read_engagement`,
  `pages_show_list`. Con app propia en modo desarrollo y siendo admin de la
  página se puede publicar sin App Review; para páginas de clientes se requiere
  app en vivo + verificación del negocio + App Review. Default actual `v27.0`.
- **Instagram Business**: `POST /{ig-user-id}/media` (`image_url` público HTTPS,
  `caption`) y luego `POST /{ig-user-id}/media_publish` (`creation_id`).
  Cuenta profesional vinculada a la página, permisos `instagram_basic`,
  `instagram_content_publish` y token de página. Límite documentado 100 posts
  API/24 h (algunas secciones aún dicen 50: ser conservador).
- **X/Twitter**: API v2 de pago por uso (~$0.015/post, ~$0.20 con URL);
  no se integra en el MVP.
- **TikTok Content Posting API**: requiere auditoría y dominio verificado para
  publicar en público; no es buena primera integración.
- **Atajo pragmático**: webhook a Make/Zapier/n8n (incluido) para que el
  cliente conecte sus redes sin que nosotros mantengamos tokens de Meta.
- **Enlaces manuales**: `facebook.com/sharer/sharer.php?u=...` y
  `wa.me/?text=...` para compartir un producto en un clic.

## Correos

- **Resend** (`POST https://api.resend.com/emails`): dominio verificado con
  SPF/DKIM/DMARC. El outbox guarda cada correo (enviado/fallido/omitido) para
  diagnóstico y reintento manual futuro.
- Se notifica al dueño en cada venta pagada y al cliente confirmación + guía de
  envío. La paquetería y entrega son responsabilidad de la tienda; el sistema
  deja claro el siguiente paso a ambas partes.

## Checklist legal México (orientativo, validar con abogado/contador)

- Aviso de privacidad conforme a la LFPDPPP vigente (publicada 20-03-2025),
  con datos recabados, finalidades, derechos ARCO y contacto.
- Términos y condiciones con precios MXN + IVA, envíos, devoluciones,
  jurisdicción; revisar si aplica registro de contrato de adhesión ante
  PROFECO.
- Devoluciones claras (LFPC); OXXO no admite reembolso automático en Stripe.
- Facturación CFDI 4.0 vía PAC si el cliente factura; recabar RFC y uso de CFDI.
- Consentimiento para newsletter y opción de baja.
