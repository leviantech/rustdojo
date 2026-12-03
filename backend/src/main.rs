mod lessons;
mod runner;
mod updates;

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use lessons::Curriculum;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

#[derive(Clone)]
struct AppState {
    curriculum: Arc<Curriculum>,
    exec_semaphore: Arc<Semaphore>,
    updates: updates::SharedStatus,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    rustc_version: String,
}

#[derive(Deserialize)]
struct RunRequest {
    code: String,
}

#[derive(Deserialize)]
struct TestRequest {
    lesson_id: String,
    code: String,
}

async fn health() -> Json<HealthResponse> {
    let rustc_version = match tokio::process::Command::new("rustc")
        .arg("--version")
        .output()
        .await
    {
        Ok(out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        _ => "unavailable".to_string(),
    };

    Json(HealthResponse {
        status: "ok",
        rustc_version,
    })
}

async fn get_updates(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.updates.read().await.clone())
}

async fn get_curriculum(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.curriculum.to_public())
}

async fn run_handler(
    State(state): State<AppState>,
    Json(payload): Json<RunRequest>,
) -> impl IntoResponse {
    if payload.code.len() > 64 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(runner::ExecutionResult {
                success: false,
                passed: None,
                stage: "compile".into(),
                stdout: String::new(),
                stderr: "Source code exceeds 64KB limit.".into(),
                duration_ms: 0,
            }),
        );
    }

    let _permit = state.exec_semaphore.acquire().await.unwrap();
    let result = runner::run_code(&payload.code).await;
    (StatusCode::OK, Json(result))
}

async fn test_handler(
    State(state): State<AppState>,
    Json(payload): Json<TestRequest>,
) -> impl IntoResponse {
    if payload.code.len() > 64 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(runner::ExecutionResult {
                success: false,
                passed: Some(false),
                stage: "compile".into(),
                stdout: String::new(),
                stderr: "Source code exceeds 64KB limit.".into(),
                duration_ms: 0,
            }),
        );
    }

    let Some(lesson) = state.curriculum.find_lesson(&payload.lesson_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(runner::ExecutionResult {
                success: false,
                passed: Some(false),
                stage: "compile".into(),
                stdout: String::new(),
                stderr: format!("Lesson '{}' not found.", payload.lesson_id),
                duration_ms: 0,
            }),
        );
    };

    let _permit = state.exec_semaphore.acquire().await.unwrap();
    let result = runner::test_lesson(lesson, &payload.code).await;
    (StatusCode::OK, Json(result))
}

async fn lint_handler(
    State(state): State<AppState>,
    Json(payload): Json<RunRequest>,
) -> impl IntoResponse {
    if payload.code.len() > 64 * 1024 {
        return (
            StatusCode::BAD_REQUEST,
            Json(runner::LintResult {
                diagnostics: vec![],
                duration_ms: 0,
            }),
        );
    }

    let _permit = state.exec_semaphore.acquire().await.unwrap();
    let result = runner::lint_code(&payload.code).await;
    (StatusCode::OK, Json(result))
}

#[tokio::main]
async fn main() {
    let curriculum_path = std::env::var("CURRICULUM_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../lessons/curriculum.json"));

    let static_dir = std::env::var("STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("../frontend/dist"));

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let curriculum = Curriculum::load_from_file(&curriculum_path)
        .expect("Failed to load curriculum.json");

    println!(
        "Loaded curriculum v{}: {} belts and {} lessons from {}",
        curriculum.version,
        curriculum.belts.len(),
        curriculum.lessons.len(),
        curriculum_path.display()
    );

    let update_config = updates::UpdateConfig::from_env();
    let update_status = Arc::new(tokio::sync::RwLock::new(updates::initial_status(
        &update_config,
        curriculum.version,
    )));
    updates::spawn(update_config, Arc::clone(&update_status));

    let state = AppState {
        curriculum: Arc::new(curriculum),
        exec_semaphore: Arc::new(Semaphore::new(8)),
        updates: update_status,
    };

    let index_html = static_dir.join("index.html");
    let serve_dir = ServeDir::new(&static_dir).not_found_service(ServeFile::new(index_html));

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/curriculum", get(get_curriculum))
        .route("/api/updates", get(get_updates))
        .route("/api/run", post(run_handler))
        .route("/api/test", post(test_handler))
        .route("/api/lint", post(lint_handler))
        .fallback_service(serve_dir)
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = format!("0.0.0.0:{}", port);
    println!("RustDojo listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
