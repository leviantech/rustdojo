use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestMode {
    Unit,
    Stdout,
}

impl Default for TestMode {
    fn default() -> Self {
        Self::Unit
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Belt {
    pub id: String,
    pub name: String,
    pub color: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub belt_id: String,
    pub order: u32,
    pub title: String,
    pub summary: String,
    pub markdown: String,
    pub starter_code: String,
    pub hints: Vec<String>,
    #[serde(default)]
    pub test_mode: TestMode,
    #[serde(default)]
    pub test_code: String,
    #[serde(default)]
    pub expected_stdout: Option<String>,
}

/// Public representation of a lesson sent to the frontend (omits internal test_code if desired,
/// though keeping it clean is nice).
#[derive(Debug, Clone, Serialize)]
pub struct PublicLesson {
    pub id: String,
    pub belt_id: String,
    pub order: u32,
    pub title: String,
    pub summary: String,
    pub markdown: String,
    pub starter_code: String,
    pub hints: Vec<String>,
}

impl From<&Lesson> for PublicLesson {
    fn from(l: &Lesson) -> Self {
        Self {
            id: l.id.clone(),
            belt_id: l.belt_id.clone(),
            order: l.order,
            title: l.title.clone(),
            summary: l.summary.clone(),
            markdown: l.markdown.clone(),
            starter_code: l.starter_code.clone(),
            hints: l.hints.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Curriculum {
    /// Bump whenever lessons change, so self-hosted instances can be told an update exists.
    #[serde(default)]
    pub version: u32,
    pub belts: Vec<Belt>,
    pub lessons: Vec<Lesson>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicCurriculum {
    pub belts: Vec<Belt>,
    pub lessons: Vec<PublicLesson>,
}

impl Curriculum {
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read curriculum at {}: {}", path.display(), e))?;
        let mut curriculum: Curriculum = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse curriculum JSON: {}", e))?;
        curriculum.lessons.sort_by_key(|l| l.order);
        Ok(curriculum)
    }

    pub fn to_public(&self) -> PublicCurriculum {
        PublicCurriculum {
            belts: self.belts.clone(),
            lessons: self.lessons.iter().map(PublicLesson::from).collect(),
        }
    }

    pub fn find_lesson(&self, id: &str) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }
}
