use crate::lessons::{Lesson, TestMode};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::process::Command;
use uuid::Uuid;

const COMPILE_TIMEOUT: Duration = Duration::from_secs(12);
const RUN_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Serialize)]
pub struct ExecutionResult {
    pub success: bool,
    pub passed: Option<bool>,
    pub stage: String, // "compile" | "run" | "test"
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
}

struct TempWorkspace {
    dir: PathBuf,
}

impl TempWorkspace {
    fn new() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("rustdojo-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create temp workspace: {}", e))?;
        Ok(Self { dir })
    }

    fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn truncate_output(bytes: &[u8]) -> String {
    if bytes.len() > MAX_OUTPUT_BYTES {
        let mut s = String::from_utf8_lossy(&bytes[..MAX_OUTPUT_BYTES]).to_string();
        s.push_str("\n... [output truncated]");
        s
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

async fn run_with_timeout(
    mut cmd: Command,
    timeout: Duration,
) -> Result<std::process::Output, String> {
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn process: {}", e))?;

    match tokio::time::timeout(timeout, child.wait_with_output()).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(e)) => Err(format!("Process failed: {}", e)),
        Err(_) => Err(format!(
            "Execution timed out after {}s (possible infinite loop).",
            timeout.as_secs()
        )),
    }
}

/// Compiles and runs arbitrary Rust code (used for "Run" button and Scratchpad).
pub async fn run_code(code: &str) -> ExecutionResult {
    let start = Instant::now();
    let workspace = match TempWorkspace::new() {
        Ok(w) => w,
        Err(e) => {
            return ExecutionResult {
                success: false,
                passed: None,
                stage: "compile".into(),
                stdout: String::new(),
                stderr: e,
                duration_ms: start.elapsed().as_millis(),
            }
        }
    };

    let src_path = workspace.path().join("main.rs");
    let bin_path = workspace.path().join("main");

    if let Err(e) = tokio::fs::write(&src_path, code).await {
        return ExecutionResult {
            success: false,
            passed: None,
            stage: "compile".into(),
            stdout: String::new(),
            stderr: format!("Failed to write source file: {}", e),
            duration_ms: start.elapsed().as_millis(),
        };
    }

    let mut compile_cmd = Command::new("rustc");
    compile_cmd
        .arg("--edition")
        .arg("2021")
        .arg("--color")
        .arg("never")
        .arg(&src_path)
        .arg("-o")
        .arg(&bin_path)
        .current_dir(workspace.path());

    match run_with_timeout(compile_cmd, COMPILE_TIMEOUT).await {
        Ok(out) if !out.status.success() => {
            return ExecutionResult {
                success: false,
                passed: None,
                stage: "compile".into(),
                stdout: truncate_output(&out.stdout),
                stderr: truncate_output(&out.stderr),
                duration_ms: start.elapsed().as_millis(),
            };
        }
        Err(e) => {
            return ExecutionResult {
                success: false,
                passed: None,
                stage: "compile".into(),
                stdout: String::new(),
                stderr: e,
                duration_ms: start.elapsed().as_millis(),
            };
        }
        Ok(_) => {}
    }

    let mut run_cmd = Command::new(&bin_path);
    run_cmd.current_dir(workspace.path());

    match run_with_timeout(run_cmd, RUN_TIMEOUT).await {
        Ok(out) => ExecutionResult {
            success: out.status.success(),
            passed: None,
            stage: "run".into(),
            stdout: truncate_output(&out.stdout),
            stderr: truncate_output(&out.stderr),
            duration_ms: start.elapsed().as_millis(),
        },
        Err(e) => ExecutionResult {
            success: false,
            passed: None,
            stage: "run".into(),
            stdout: String::new(),
            stderr: e,
            duration_ms: start.elapsed().as_millis(),
        },
    }
}

/// Compiles and verifies user code against a lesson's test suite or expected stdout.
pub async fn test_lesson(lesson: &Lesson, user_code: &str) -> ExecutionResult {
    match lesson.test_mode {
        TestMode::Stdout => {
            let mut res = run_code(user_code).await;
            if res.success {
                let expected = lesson
                    .expected_stdout
                    .as_deref()
                    .unwrap_or("")
                    .trim();
                let actual = res.stdout.trim();
                let passed = actual == expected;
                res.passed = Some(passed);
                res.stage = "test".into();
                if !passed {
                    res.stderr = format!(
                        "Output mismatch!\nExpected:\n{}\n\nGot:\n{}",
                        expected, actual
                    );
                }
            } else {
                res.passed = Some(false);
            }
            res
        }
        TestMode::Unit => {
            let start = Instant::now();
            let workspace = match TempWorkspace::new() {
                Ok(w) => w,
                Err(e) => {
                    return ExecutionResult {
                        success: false,
                        passed: Some(false),
                        stage: "compile".into(),
                        stdout: String::new(),
                        stderr: e,
                        duration_ms: start.elapsed().as_millis(),
                    }
                }
            };

            let combined_source = format!("{}\n\n{}", user_code, lesson.test_code);
            let src_path = workspace.path().join("main.rs");
            let bin_path = workspace.path().join("main_test");

            if let Err(e) = tokio::fs::write(&src_path, combined_source).await {
                return ExecutionResult {
                    success: false,
                    passed: Some(false),
                    stage: "compile".into(),
                    stdout: String::new(),
                    stderr: format!("Failed to write source file: {}", e),
                    duration_ms: start.elapsed().as_millis(),
                };
            }

            let mut compile_cmd = Command::new("rustc");
            compile_cmd
                .arg("--edition")
                .arg("2021")
                .arg("--test")
                .arg("--color")
                .arg("never")
                .arg(&src_path)
                .arg("-o")
                .arg(&bin_path)
                .current_dir(workspace.path());

            match run_with_timeout(compile_cmd, COMPILE_TIMEOUT).await {
                Ok(out) if !out.status.success() => {
                    return ExecutionResult {
                        success: false,
                        passed: Some(false),
                        stage: "compile".into(),
                        stdout: truncate_output(&out.stdout),
                        stderr: truncate_output(&out.stderr),
                        duration_ms: start.elapsed().as_millis(),
                    };
                }
                Err(e) => {
                    return ExecutionResult {
                        success: false,
                        passed: Some(false),
                        stage: "compile".into(),
                        stdout: String::new(),
                        stderr: e,
                        duration_ms: start.elapsed().as_millis(),
                    };
                }
                Ok(_) => {}
            }

            let mut test_cmd = Command::new(&bin_path);
            test_cmd.arg("--nocapture").current_dir(workspace.path());

            match run_with_timeout(test_cmd, RUN_TIMEOUT).await {
                Ok(out) => {
                    let passed = out.status.success();
                    ExecutionResult {
                        success: passed,
                        passed: Some(passed),
                        stage: "test".into(),
                        stdout: truncate_output(&out.stdout),
                        stderr: truncate_output(&out.stderr),
                        duration_ms: start.elapsed().as_millis(),
                    }
                }
                Err(e) => ExecutionResult {
                    success: false,
                    passed: Some(false),
                    stage: "test".into(),
                    stdout: String::new(),
                    stderr: e,
                    duration_ms: start.elapsed().as_millis(),
                },
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LintDiagnostic {
    pub line_start: usize,
    pub col_start: usize,
    pub line_end: usize,
    pub col_end: usize,
    pub severity: String, // "error" | "warning" | "info"
    pub code: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct LintResult {
    pub diagnostics: Vec<LintDiagnostic>,
    pub duration_ms: u128,
}

/// Runs Clippy (or rustc fallback) with `--emit=metadata --error-format=json` to produce
/// fast inline diagnostics for the code editor.
pub async fn lint_code(code: &str) -> LintResult {
    let start = Instant::now();
    let workspace = match TempWorkspace::new() {
        Ok(w) => w,
        Err(_) => {
            return LintResult {
                diagnostics: vec![],
                duration_ms: start.elapsed().as_millis(),
            }
        }
    };

    let src_path = workspace.path().join("main.rs");
    let meta_path = workspace.path().join("main.rmeta");
    if tokio::fs::write(&src_path, code).await.is_err() {
        return LintResult {
            diagnostics: vec![],
            duration_ms: start.elapsed().as_millis(),
        };
    }

    let mut cmd = Command::new("clippy-driver");
    cmd.arg("--edition")
        .arg("2021")
        .arg("--error-format=json")
        .arg("--emit=metadata")
        .arg(&src_path)
        .arg("-o")
        .arg(&meta_path)
        .current_dir(workspace.path());

    let output = match run_with_timeout(cmd, COMPILE_TIMEOUT).await {
        Ok(out) => out,
        Err(_) => {
            let mut fallback = Command::new("rustc");
            fallback
                .arg("--edition")
                .arg("2021")
                .arg("--error-format=json")
                .arg("--emit=metadata")
                .arg(&src_path)
                .arg("-o")
                .arg(&meta_path)
                .current_dir(workspace.path());
            match run_with_timeout(fallback, COMPILE_TIMEOUT).await {
                Ok(out) => out,
                Err(_) => {
                    return LintResult {
                        diagnostics: vec![],
                        duration_ms: start.elapsed().as_millis(),
                    }
                }
            }
        }
    };

    let stderr_str = String::from_utf8_lossy(&output.stderr);
    let mut diagnostics = Vec::new();

    for line in stderr_str.lines() {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let level = val.get("level").and_then(|v| v.as_str()).unwrap_or("");
        let severity = match level {
            "error" => "error",
            "warning" => "warning",
            _ => continue,
        };

        let Some(message) = val.get("message").and_then(|v| v.as_str()) else {
            continue;
        };

        let code_str = val
            .get("code")
            .and_then(|c| c.get("code"))
            .and_then(|c| c.as_str())
            .map(|s| s.to_string());

        let Some(spans) = val.get("spans").and_then(|s| s.as_array()) else {
            continue;
        };

        let primary = spans
            .iter()
            .find(|s| {
                s.get("is_primary").and_then(|p| p.as_bool()) == Some(true)
                    && s.get("file_name")
                        .and_then(|f| f.as_str())
                        .is_some_and(|f| f.ends_with("main.rs"))
            })
            .or_else(|| {
                spans.iter().find(|s| {
                    s.get("file_name")
                        .and_then(|f| f.as_str())
                        .is_some_and(|f| f.ends_with("main.rs"))
                })
            });

        let Some(span) = primary else {
            continue;
        };

        let line_start = span.get("line_start").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let line_end = span.get("line_end").and_then(|v| v.as_u64()).unwrap_or(line_start as u64) as usize;
        let col_start = span.get("column_start").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let col_end = span.get("column_end").and_then(|v| v.as_u64()).unwrap_or(col_start as u64) as usize;

        diagnostics.push(LintDiagnostic {
            line_start,
            col_start,
            line_end,
            col_end,
            severity: severity.to_string(),
            code: code_str,
            message: message.to_string(),
        });
    }

    LintResult {
        diagnostics,
        duration_ms: start.elapsed().as_millis(),
    }
}
