import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import CodeMirror from "@uiw/react-codemirror";
import { indentWithTab } from "@codemirror/commands";
import { rust } from "@codemirror/lang-rust";
import { indentService, indentUnit } from "@codemirror/language";
import { linter, lintGutter, type Diagnostic } from "@codemirror/lint";
import { EditorState, Prec } from "@codemirror/state";
import { oneDark } from "@codemirror/theme-one-dark";
import { keymap } from "@codemirror/view";
import ReactMarkdown from "react-markdown";
import {
  BookOpen,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  ArrowUpCircle,
  Circle,
  FlaskConical,
  Lightbulb,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Play,
  RotateCcw,
  Search,
  Sun,
  Terminal,
  XCircle,
} from "lucide-react";
import type {
  Belt,
  Curriculum,
  ExecutionResult,
  Lesson,
  LintResult,
  UpdateStatus,
} from "./types";

const STORAGE_COMPLETED_KEY = "rustdojo:completed:v1";
const STORAGE_DRAFTS_KEY = "rustdojo:drafts:v1";
const STORAGE_THEME_KEY = "rustdojo:theme:v1";
const STORAGE_STYLE_KEY = "rustdojo:style:v1";

const preserveIndentFallback = Prec.low(
  indentService.of((context, pos) => {
    const line = context.state.doc.lineAt(pos);
    if (line.number <= 1) return null;
    const prev = context.state.doc.line(line.number - 1).text;
    const ws = /^\s*/.exec(prev)?.[0] ?? "";
    let cols = 0;
    for (const ch of ws) {
      cols += ch === "\t" ? context.state.tabSize : 1;
    }
    return cols;
  })
);

const DEFAULT_SCRATCHPAD = `// RustDojo Scratchpad — experiment freely with Rust 2021!
fn main() {
    let belts = ["White", "Yellow", "Green", "Blue", "Purple", "Brown", "Black", "Red"];
    for (idx, belt) in belts.iter().enumerate() {
        println!("{}. {} Belt", idx + 1, belt);
    }
}
`;

function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

export default function App() {
  const [curriculum, setCurriculum] = useState<Curriculum | null>(null);
  const [rustcVersion, setRustcVersion] = useState<string>("loading...");
  const [updates, setUpdates] = useState<UpdateStatus | null>(null);
  const [mode, setMode] = useState<"curriculum" | "scratchpad">("curriculum");
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [theme, setTheme] = useState<"dark" | "light">(() =>
    loadJson<"dark" | "light">(STORAGE_THEME_KEY, "dark")
  );
  const [uiStyle, setUiStyle] = useState<
    "swiss" | "brutal" | "retro" | "terminal" | "nordic" | "kyoto"
  >(() =>
    loadJson<"swiss" | "brutal" | "retro" | "terminal" | "nordic" | "kyoto">(
      STORAGE_STYLE_KEY,
      "brutal"
    )
  );
  const [activeLessonId, setActiveLessonId] = useState<string | null>(null);
  const [completedIds, setCompletedIds] = useState<string[]>(() =>
    loadJson<string[]>(STORAGE_COMPLETED_KEY, [])
  );
  const [drafts, setDrafts] = useState<Record<string, string>>(() =>
    loadJson<Record<string, string>>(STORAGE_DRAFTS_KEY, {})
  );
  const [showHints, setShowHints] = useState(false);
  const [isRunning, setIsRunning] = useState(false);
  const [result, setResult] = useState<ExecutionResult | null>(null);
  const [lintCounts, setLintCounts] = useState<{
    errors: number;
    warnings: number;
  } | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [lessonPanePct, setLessonPanePct] = useState(43);
  const [outputHeight, setOutputHeight] = useState(220);
  const [draggingAxis, setDraggingAxis] = useState<"col" | "row" | null>(null);
  const [cmdkOpen, setCmdkOpen] = useState(false);
  const [cmdkQuery, setCmdkQuery] = useState("");
  const [cmdkIndex, setCmdkIndex] = useState(0);
  const splitRef = useRef<HTMLDivElement | null>(null);
  const codePaneRef = useRef<HTMLDivElement | null>(null);
  const cmdkInputRef = useRef<HTMLInputElement | null>(null);

  const rustLinter = useMemo(
    () =>
      linter(
        async (view) => {
          const code = view.state.doc.toString();
          if (!code.trim()) {
            setLintCounts({ errors: 0, warnings: 0 });
            return [];
          }
          try {
            const resp = await fetch("/api/lint", {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ code }),
            });
            if (!resp.ok) return [];
            const data: LintResult = await resp.json();
            const doc = view.state.doc;
            let errors = 0;
            let warnings = 0;
            const mapped: Diagnostic[] = [];

            for (const d of data.diagnostics) {
              if (d.severity === "error") errors += 1;
              else if (d.severity === "warning") warnings += 1;

              const startLineNum = Math.min(Math.max(1, d.line_start), doc.lines);
              const endLineNum = Math.min(Math.max(startLineNum, d.line_end), doc.lines);
              const startLine = doc.line(startLineNum);
              const endLine = doc.line(endLineNum);

              const from = Math.min(
                startLine.from + Math.max(0, d.col_start - 1),
                startLine.to
              );
              const rawTo = Math.min(
                endLine.from + Math.max(0, d.col_end - 1),
                endLine.to
              );
              const to = Math.max(from, rawTo);

              mapped.push({
                from,
                to,
                severity: d.severity,
                message: d.code ? `[${d.code}] ${d.message}` : d.message,
              });
            }

            setLintCounts({ errors, warnings });
            return mapped;
          } catch {
            return [];
          }
        },
        { delay: 650 }
      ),
    []
  );

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    localStorage.setItem(STORAGE_THEME_KEY, JSON.stringify(theme));
  }, [theme]);

  useEffect(() => {
    document.documentElement.setAttribute("data-style", uiStyle);
    localStorage.setItem(STORAGE_STYLE_KEY, JSON.stringify(uiStyle));
  }, [uiStyle]);

  useEffect(() => {
    fetch("/api/curriculum")
      .then((r) => {
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
        return r.json();
      })
      .then((data: Curriculum) => {
        setCurriculum(data);
        if (data.lessons.length > 0) {
          setActiveLessonId(data.lessons[0].id);
        }
      })
      .catch((err) => setLoadError(`Failed to load curriculum: ${err.message}`));

    fetch("/api/health")
      .then((r) => r.json())
      .then((d) => setRustcVersion(d.rustc_version || "rustc"))
      .catch(() => setRustcVersion("offline"));

    fetch("/api/updates")
      .then((r) => (r.ok ? r.json() : null))
      .then((d: UpdateStatus | null) => setUpdates(d))
      .catch(() => setUpdates(null));
  }, []);

  useEffect(() => {
    localStorage.setItem(STORAGE_COMPLETED_KEY, JSON.stringify(completedIds));
  }, [completedIds]);

  useEffect(() => {
    localStorage.setItem(STORAGE_DRAFTS_KEY, JSON.stringify(drafts));
  }, [drafts]);

  const activeLesson: Lesson | null = useMemo(() => {
    if (!curriculum || !activeLessonId) return null;
    return curriculum.lessons.find((l) => l.id === activeLessonId) ?? null;
  }, [curriculum, activeLessonId]);

  const activeBelt: Belt | null = useMemo(() => {
    if (!curriculum || !activeLesson) return null;
    return curriculum.belts.find((b) => b.id === activeLesson.belt_id) ?? null;
  }, [curriculum, activeLesson]);

  const { prevLesson, nextLesson } = useMemo(() => {
    if (!curriculum || !activeLesson) {
      return { prevLesson: null as Lesson | null, nextLesson: null as Lesson | null };
    }
    const idx = curriculum.lessons.findIndex((l) => l.id === activeLesson.id);
    return {
      prevLesson: idx > 0 ? curriculum.lessons[idx - 1] : null,
      nextLesson:
        idx >= 0 && idx + 1 < curriculum.lessons.length
          ? curriculum.lessons[idx + 1]
          : null,
    };
  }, [curriculum, activeLesson]);

  const currentCode = useMemo(() => {
    if (mode === "scratchpad") {
      return drafts["__scratchpad__"] ?? DEFAULT_SCRATCHPAD;
    }
    if (!activeLesson) return "";
    return drafts[activeLesson.id] ?? activeLesson.starter_code;
  }, [mode, activeLesson, drafts]);

  const setCurrentCode = useCallback(
    (value: string) => {
      const key = mode === "scratchpad" ? "__scratchpad__" : activeLesson?.id;
      if (!key) return;
      setDrafts((prev) => ({ ...prev, [key]: value }));
    },
    [mode, activeLesson]
  );

  const selectLesson = (lessonId: string) => {
    setMode("curriculum");
    setActiveLessonId(lessonId);
    setShowHints(false);
    setResult(null);
  };

  const handleReset = () => {
    if (mode === "scratchpad") {
      setDrafts((prev) => ({ ...prev, __scratchpad__: DEFAULT_SCRATCHPAD }));
    } else if (activeLesson) {
      setDrafts((prev) => ({
        ...prev,
        [activeLesson.id]: activeLesson.starter_code,
      }));
    }
    setResult(null);
  };

  const handleRun = useCallback(async () => {
    if (isRunning) return;
    setIsRunning(true);
    try {
      const resp = await fetch("/api/run", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ code: currentCode }),
      });
      const data: ExecutionResult = await resp.json();
      setResult(data);
    } catch (err) {
      setResult({
        success: false,
        passed: null,
        stage: "compile",
        stdout: "",
        stderr: `Network error: ${err instanceof Error ? err.message : String(err)}`,
        duration_ms: 0,
      });
    } finally {
      setIsRunning(false);
    }
  }, [isRunning, currentCode]);

  const handleTest = useCallback(async () => {
    if (isRunning || !activeLesson) return;
    setIsRunning(true);
    try {
      const resp = await fetch("/api/test", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          lesson_id: activeLesson.id,
          code: currentCode,
        }),
      });
      const data: ExecutionResult = await resp.json();
      setResult(data);
      if (data.passed) {
        setCompletedIds((prev) =>
          prev.includes(activeLesson.id) ? prev : [...prev, activeLesson.id]
        );
      }
    } catch (err) {
      setResult({
        success: false,
        passed: false,
        stage: "test",
        stdout: "",
        stderr: `Network error: ${err instanceof Error ? err.message : String(err)}`,
        duration_ms: 0,
      });
    } finally {
      setIsRunning(false);
    }
  }, [isRunning, activeLesson, currentCode]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdkOpen((open) => !open);
        setCmdkQuery("");
        setCmdkIndex(0);
        return;
      }
      if (e.key === "Escape" && cmdkOpen) {
        setCmdkOpen(false);
        return;
      }
      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
        e.preventDefault();
        if (mode === "scratchpad") {
          handleRun();
        } else {
          handleTest();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mode, handleRun, handleTest, cmdkOpen]);

  useEffect(() => {
    if (cmdkOpen) {
      setTimeout(() => cmdkInputRef.current?.focus(), 10);
    }
  }, [cmdkOpen]);

  useEffect(() => {
    if (!draggingAxis) return;
    const onMove = (e: MouseEvent) => {
      if (draggingAxis === "col" && splitRef.current) {
        const rect = splitRef.current.getBoundingClientRect();
        const pct = ((e.clientX - rect.left) / rect.width) * 100;
        setLessonPanePct(Math.min(68, Math.max(24, pct)));
      } else if (draggingAxis === "row" && codePaneRef.current) {
        const rect = codePaneRef.current.getBoundingClientRect();
        const h = rect.bottom - e.clientY;
        setOutputHeight(Math.min(rect.height - 140, Math.max(110, h)));
      }
    };
    const onUp = () => setDraggingAxis(null);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [draggingAxis]);

  const filteredLessons = useMemo(() => {
    if (!curriculum) return [];
    const q = cmdkQuery.trim().toLowerCase();
    if (!q) return curriculum.lessons;
    return curriculum.lessons.filter((l) => {
      const beltName =
        curriculum.belts.find((b) => b.id === l.belt_id)?.name ?? "";
      return (
        l.title.toLowerCase().includes(q) ||
        l.summary.toLowerCase().includes(q) ||
        beltName.toLowerCase().includes(q)
      );
    });
  }, [curriculum, cmdkQuery]);

  const totalLessons = curriculum?.lessons.length ?? 0;
  const completedCount = completedIds.filter((id) =>
    curriculum?.lessons.some((l) => l.id === id)
  ).length;
  const updateNotice = useMemo(() => {
    if (!updates?.enabled) return null;
    const { app, curriculum } = updates;
    const lines: string[] = [];
    if (app.update_available && app.latest) {
      lines.push(`RustDojo ${app.latest} is available (running ${app.current}).`);
    }
    if (curriculum.update_available && curriculum.latest) {
      lines.push(
        `Curriculum v${curriculum.latest} is available (running v${curriculum.current}).`
      );
    }
    if (lines.length === 0) return null;
    lines.push("Update: git pull && docker compose up --build -d");
    const url =
      (app.update_available ? app.url : curriculum.url) ??
      "https://github.com/leviantech/rustdojo";
    const label =
      app.update_available && curriculum.update_available
        ? "Updates"
        : app.update_available
          ? `${app.latest} available`
          : "New lessons";
    return { url, label, detail: lines.join("\n") };
  }, [updates]);

  const progressPct =
    totalLessons > 0 ? Math.round((completedCount / totalLessons) * 100) : 0;

  if (loadError) {
    return (
      <div className="app-shell" style={{ padding: 32 }}>
        <h2>RustDojo</h2>
        <p style={{ color: "var(--red)" }}>{loadError}</p>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-left">
          {mode === "curriculum" && (
            <button
              className="icon-btn"
              onClick={() => setSidebarOpen((v) => !v)}
              title={sidebarOpen ? "Hide curriculum" : "Show curriculum"}
              aria-label={sidebarOpen ? "Hide curriculum" : "Show curriculum"}
            >
              {sidebarOpen ? (
                <PanelLeftClose size={16} />
              ) : (
                <PanelLeftOpen size={16} />
              )}
            </button>
          )}
          <div className="brand">
            <svg
              className="brand-icon"
              viewBox="0 0 32 32"
              width="22"
              height="22"
              aria-hidden="true"
            >
              <path
                fill="var(--accent)"
                d="M16 3l2.2 2.4 3.2-.7 1 3.1 3.1 1-.7 3.2L27.2 16l-2.4 2.2.7 3.2-3.1 1-1 3.1-3.2-.7L16 27.2l-2.2-2.4-3.2.7-1-3.1-3.1-1 .7-3.2L4.8 16l2.4-2.2-.7-3.2 3.1-1 1-3.1 3.2.7L16 3zm0 6.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13z"
              />
              <text
                x="16"
                y="19.5"
                textAnchor="middle"
                fontSize="10.5"
                fontWeight="800"
                fontFamily="JetBrains Mono, monospace"
                fill="var(--text)"
              >
                R
              </text>
            </svg>
            <span>RustDojo</span>
          </div>
        </div>

        <div className="mode-tabs" role="tablist">
          <button
            role="tab"
            aria-selected={mode === "curriculum"}
            className={`mode-tab ${mode === "curriculum" ? "active" : ""}`}
            onClick={() => {
              setMode("curriculum");
              setResult(null);
            }}
          >
            <BookOpen size={14} />
            Curriculum
          </button>
          <button
            role="tab"
            aria-selected={mode === "scratchpad"}
            className={`mode-tab ${mode === "scratchpad" ? "active" : ""}`}
            onClick={() => {
              setMode("scratchpad");
              setResult(null);
            }}
          >
            <FlaskConical size={14} />
            Scratchpad
          </button>
        </div>

        <div className="topbar-right">
          <button
            className="cmdk-btn"
            onClick={() => {
              setCmdkOpen(true);
              setCmdkQuery("");
              setCmdkIndex(0);
            }}
            title="Quick jump to any lesson (Cmd/Ctrl + K)"
          >
            <Search size={12} />
            <span>Jump</span>
            <span style={{ opacity: 0.65 }}>⌘K</span>
          </button>
          <div className="progress-pill" title="Lessons completed">
            <span>
              {completedCount}/{totalLessons}
            </span>
            <div className="progress-bar-track">
              <div
                className="progress-bar-fill"
                style={{ width: `${progressPct}%` }}
              />
            </div>
          </div>
          {updateNotice && (
            <a
              className="update-pill"
              href={updateNotice.url}
              target="_blank"
              rel="noopener noreferrer"
              title={updateNotice.detail}
            >
              <ArrowUpCircle size={12} />
              <span>{updateNotice.label}</span>
            </a>
          )}
          <span className="rustc-pill">{rustcVersion}</span>
          <select
            className="style-select"
            value={uiStyle}
            onChange={(e) =>
              setUiStyle(
                e.target.value as
                  | "swiss"
                  | "brutal"
                  | "retro"
                  | "terminal"
                  | "nordic"
                  | "kyoto"
              )
            }
            aria-label="Select UI style"
            title="Switch UI style"
          >
            <option value="swiss">Swiss</option>
            <option value="brutal">Brutal</option>
            <option value="retro">Retro</option>
            <option value="terminal">Terminal</option>
            <option value="nordic">Nordic</option>
            <option value="kyoto">Kyoto</option>
          </select>
          <button
            className="icon-btn"
            onClick={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
            title={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
            aria-label={theme === "dark" ? "Switch to light mode" : "Switch to dark mode"}
          >
            {theme === "dark" ? <Sun size={15} /> : <Moon size={15} />}
          </button>
        </div>
      </header>

      <div className="workspace">
        {mode === "curriculum" && sidebarOpen && curriculum && (
          <aside className="sidebar" aria-label="Curriculum">
            {curriculum.belts.map((belt) => {
              const beltLessons = curriculum.lessons.filter(
                (l) => l.belt_id === belt.id
              );
              if (beltLessons.length === 0) return null;
              return (
                <div key={belt.id} className="belt-group">
                  <div className="belt-header">
                    <span
                      className={`belt-obi ${
                        belt.id === "black" ? "is-black" : ""
                      }`}
                      style={{ backgroundColor: belt.color }}
                    />
                    <span>{belt.name}</span>
                  </div>
                  {beltLessons.map((lesson) => {
                    const isDone = completedIds.includes(lesson.id);
                    const isActive = activeLesson?.id === lesson.id;
                    return (
                      <button
                        key={lesson.id}
                        className={`lesson-item ${isActive ? "active" : ""}`}
                        onClick={() => selectLesson(lesson.id)}
                      >
                        <span className="lesson-num">
                          {String(lesson.order).padStart(2, "0")}
                        </span>
                        <span className="lesson-title-text">
                          {lesson.title}
                        </span>
                        {isDone ? (
                          <CheckCircle2 size={14} color="var(--green)" />
                        ) : (
                          <Circle size={13} color="var(--border-strong)" />
                        )}
                      </button>
                    );
                  })}
                </div>
              );
            })}
          </aside>
        )}

        <main
          ref={splitRef}
          className={`content-split ${
            mode === "scratchpad" ? "scratchpad-mode" : ""
          }`}
        >
          {mode === "curriculum" && activeLesson && (
            <>
              <section
                className="lesson-pane"
                style={{ width: `${lessonPanePct}%` }}
              >
              {activeBelt && (
                <div className="lesson-meta">
                  <span
                    className={`belt-obi ${
                      activeBelt.id === "black" ? "is-black" : ""
                    }`}
                    style={{ backgroundColor: activeBelt.color }}
                  />
                  <span>
                    {activeBelt.name} / {activeLesson.order} of {totalLessons}
                  </span>
                </div>
              )}

              <div className="lesson-markdown">
                <ReactMarkdown>{activeLesson.markdown}</ReactMarkdown>
              </div>

              {activeLesson.hints.length > 0 && (
                <div className="hints-box">
                  <button
                    className="hints-toggle"
                    onClick={() => setShowHints((v) => !v)}
                  >
                    <Lightbulb size={15} />
                    {showHints
                      ? "Hide Hints"
                      : `Show Hints (${activeLesson.hints.length})`}
                  </button>
                  {showHints && (
                    <ul className="hints-list">
                      {activeLesson.hints.map((h, i) => (
                        <li key={i}>{h}</li>
                      ))}
                    </ul>
                  )}
                </div>
              )}

              {result?.passed && (
                <div className="next-banner">
                  <div>
                    <strong style={{ color: "var(--green)", fontSize: "0.9rem" }}>
                      Challenge Passed
                    </strong>
                    <div style={{ fontSize: "0.82rem", color: "var(--text-soft)" }}>
                      {nextLesson
                        ? `Up next: ${nextLesson.title}`
                        : "You completed every lesson in RustDojo!"}
                    </div>
                  </div>
                  {nextLesson && (
                    <button
                      className="btn btn-success"
                      onClick={() => selectLesson(nextLesson.id)}
                    >
                      Next
                      <ChevronRight size={15} />
                    </button>
                  )}
                </div>
              )}

              <div className="lesson-nav-footer">
                <button
                  className="btn"
                  disabled={!prevLesson}
                  onClick={() => prevLesson && selectLesson(prevLesson.id)}
                >
                  <ChevronLeft size={14} />
                  Previous
                </button>
                <button
                  className="btn"
                  disabled={!nextLesson}
                  onClick={() => nextLesson && selectLesson(nextLesson.id)}
                >
                  Next
                  <ChevronRight size={14} />
                </button>
              </div>
              </section>
              <div
                className={`resizer-col ${
                  draggingAxis === "col" ? "active" : ""
                }`}
                onMouseDown={(e) => {
                  e.preventDefault();
                  setDraggingAxis("col");
                }}
                title="Drag to resize panels"
              />
            </>
          )}

          <section className="code-pane" ref={codePaneRef}>
            <div className="editor-toolbar">
              <div className="toolbar-left">
                <span>main.rs</span>
                <span style={{ opacity: 0.6 }}>• Cmd/Ctrl + Enter</span>
                {lintCounts && (
                  <span
                    style={{
                      marginLeft: 8,
                      fontSize: "0.72rem",
                      color:
                        lintCounts.errors > 0
                          ? "var(--red)"
                          : lintCounts.warnings > 0
                          ? "var(--yellow)"
                          : "var(--green)",
                    }}
                  >
                    {lintCounts.errors === 0 && lintCounts.warnings === 0
                      ? "Clippy OK"
                      : `${lintCounts.errors} err · ${lintCounts.warnings} warn`}
                  </span>
                )}
              </div>
              <div className="toolbar-actions">
                <button
                  className="btn"
                  onClick={handleReset}
                  disabled={isRunning}
                  title="Reset code to starter template"
                >
                  <RotateCcw size={13} />
                  Reset
                </button>
                <button
                  className="btn"
                  onClick={handleRun}
                  disabled={isRunning}
                >
                  <Play size={13} />
                  {isRunning ? "Running..." : "Run"}
                </button>
                {mode === "curriculum" && (
                  <button
                    className="btn btn-primary"
                    onClick={handleTest}
                    disabled={isRunning}
                  >
                    <CheckCircle2 size={13} />
                    {isRunning ? "Checking..." : "Check Solution"}
                  </button>
                )}
              </div>
            </div>

            <div className="editor-container">
              <CodeMirror
                value={currentCode}
                height="100%"
                theme={theme === "dark" ? oneDark : "light"}
                extensions={[
                  rust(),
                  EditorState.tabSize.of(4),
                  indentUnit.of("    "),
                  preserveIndentFallback,
                  keymap.of([indentWithTab]),
                  lintGutter(),
                  rustLinter,
                ]}
                onChange={(val) => setCurrentCode(val)}
                basicSetup={{
                  lineNumbers: true,
                  foldGutter: true,
                  highlightActiveLine: true,
                  autocompletion: true,
                }}
              />
            </div>

            <div
              className={`resizer-row ${
                draggingAxis === "row" ? "active" : ""
              }`}
              onMouseDown={(e) => {
                e.preventDefault();
                setDraggingAxis("row");
              }}
              title="Drag to resize output console"
            />
            <div className="output-pane" style={{ height: outputHeight }}>
              <div className="output-header">
                <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <Terminal size={13} />
                  Output
                </span>
                <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                  {result && (
                    <>
                      <span>{result.duration_ms} ms</span>
                      {result.passed === true && (
                        <span className="status-badge pass">
                          <CheckCircle2 size={12} />
                          Tests Passed
                        </span>
                      )}
                      {result.passed === false && (
                        <span className="status-badge fail">
                          <XCircle size={12} />
                          {result.stage === "compile"
                            ? "Compile Error"
                            : "Tests Failed"}
                        </span>
                      )}
                      {result.passed === null && (
                        <span
                          className={`status-badge ${
                            result.success ? "pass" : "fail"
                          }`}
                        >
                          {result.success ? "Exited 0" : `${result.stage} error`}
                        </span>
                      )}
                    </>
                  )}
                </div>
              </div>

              <div className="output-body">
                {!result && (
                  <span style={{ color: "#8e8579" }}>
                    Run main() or Check Solution to verify against tests.
                  </span>
                )}
                {result?.stdout && (
                  <div className="output-stdout">{result.stdout}</div>
                )}
                {result?.stderr && (
                  <div className="output-stderr">{result.stderr}</div>
                )}
                {result && !result.stdout && !result.stderr && (
                  <span style={{ color: "#8e8579" }}>(no output)</span>
                )}
              </div>
            </div>
          </section>
        </main>
      </div>

      {cmdkOpen && (
        <div
          className="cmdk-backdrop"
          onClick={() => setCmdkOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label="Quick Jump to Lesson"
        >
          <div className="cmdk-modal" onClick={(e) => e.stopPropagation()}>
            <div className="cmdk-input-wrap">
              <Search size={16} color="var(--muted)" />
              <input
                ref={cmdkInputRef}
                className="cmdk-input"
                placeholder="Search lessons or belts..."
                value={cmdkQuery}
                onChange={(e) => {
                  setCmdkQuery(e.target.value);
                  setCmdkIndex(0);
                }}
                onKeyDown={(e) => {
                  if (e.key === "ArrowDown") {
                    e.preventDefault();
                    setCmdkIndex((i) =>
                      Math.min(i + 1, Math.max(0, filteredLessons.length - 1))
                    );
                  } else if (e.key === "ArrowUp") {
                    e.preventDefault();
                    setCmdkIndex((i) => Math.max(0, i - 1));
                  } else if (e.key === "Enter" && filteredLessons[cmdkIndex]) {
                    e.preventDefault();
                    selectLesson(filteredLessons[cmdkIndex].id);
                    setCmdkOpen(false);
                  }
                }}
              />
            </div>
            <div className="cmdk-list">
              {filteredLessons.length === 0 ? (
                <div className="cmdk-empty">No matching lessons.</div>
              ) : (
                filteredLessons.map((lesson, idx) => {
                  const belt = curriculum?.belts.find(
                    (b) => b.id === lesson.belt_id
                  );
                  const isDone = completedIds.includes(lesson.id);
                  return (
                    <button
                      key={lesson.id}
                      className={`cmdk-item ${
                        idx === cmdkIndex ? "selected" : ""
                      }`}
                      onClick={() => {
                        selectLesson(lesson.id);
                        setCmdkOpen(false);
                      }}
                    >
                      <span
                        className={`belt-obi ${
                          belt?.id === "black" ? "is-black" : ""
                        }`}
                        style={{ backgroundColor: belt?.color }}
                      />
                      <span className="lesson-num">
                        {String(lesson.order).padStart(2, "0")}
                      </span>
                      <span style={{ flex: 1, fontWeight: 500 }}>
                        {lesson.title}
                      </span>
                      <span
                        style={{
                          fontSize: "0.75rem",
                          color: "var(--muted)",
                        }}
                      >
                        {belt?.name}
                      </span>
                      {isDone && <CheckCircle2 size={14} color="var(--green)" />}
                    </button>
                  );
                })
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
