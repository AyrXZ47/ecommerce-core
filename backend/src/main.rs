use ecommerce_core_backend::{app, config::Config, db, AppState};

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let config = Config::from_env();
    let database = match db::connect(&config).await {
        Ok(db) => db,
        Err(err) => {
            eprintln!("No se pudo conectar a MongoDB ({}): {err}", config.mongodb_uri);
            std::process::exit(1);
        }
    };
    let bind_addr = config.bind_addr.clone();
    let provider = config.payment_provider.clone();
    let state = AppState::new(database, config);
    let listener = match tokio::net::TcpListener::bind(&bind_addr).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("No se pudo escuchar en {bind_addr}: {err}");
            std::process::exit(1);
        }
    };
    println!("ecommerce-core escuchando en http://{bind_addr} (pagos: {provider})");
    if let Err(err) = axum::serve(listener, app(state)).await {
        eprintln!("Error del servidor: {err}");
        std::process::exit(1);
    }
}
