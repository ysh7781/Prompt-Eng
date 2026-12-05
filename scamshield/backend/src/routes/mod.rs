pub mod auth;
pub mod scanner;
pub mod history;
pub mod dashboard;
pub mod admin;

use axum::{extract::State, routing::get, Json, Router};
use serde_json::{json, Value};
use crate::state::AppState;

async fn health_check(State(state): State<AppState>) -> Json<Value> {
    let ai_configured = state
        .config
        .gemini_api_key
        .as_ref()
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);

    Json(json!({
        "status": "healthy",
        "service": "scamshield-backend",
        "version": "0.1.0",
        "ai_configured": ai_configured
    }))
}

pub fn api_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_check).with_state(state.clone()))
        .nest("/auth", auth::router(state.clone()))
        .nest("/scanner", scanner::router(state.clone()))
        .nest("/history", history::router(state.clone()))
        .nest("/dashboard", dashboard::router(state.clone()))
        .nest("/admin", admin::router(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use axum::{body::Body, http::{Request, StatusCode}};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;
    use crate::config::Config;

    fn test_state_with_ai_key(gemini_api_key: Option<String>) -> AppState {
        let config = Config {
            database_url: "postgres://localhost/dummy".to_string(),
            jwt_secret: "test_secret_key_for_health_route_1234567890".to_string(),
            jwt_access_expiry_seconds: 900,
            jwt_refresh_expiry_seconds: 604800,
            frontend_origin: "http://localhost:5173".to_string(),
            host: "0.0.0.0".to_string(),
            port: 8080,
            gemini_api_key,
        };
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/dummy")
            .unwrap();
        AppState {
            db: pool,
            config: Arc::new(config),
        }
    }

    #[tokio::test]
    async fn test_health_reports_ai_configured_status() {
        let app_without_key = api_router(test_state_with_ai_key(None));
        let res = app_without_key
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let json: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["ai_configured"].as_bool(), Some(false));

        let app_with_key = api_router(test_state_with_ai_key(Some("dummy-key".to_string())));
        let res2 = app_with_key
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res2.status(), StatusCode::OK);
        let bytes2 = axum::body::to_bytes(res2.into_body(), usize::MAX).await.unwrap();
        let json2: Value = serde_json::from_slice(&bytes2).unwrap();
        assert_eq!(json2["ai_configured"].as_bool(), Some(true));
    }
}

