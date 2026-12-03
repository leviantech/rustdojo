export interface Belt {
  id: string;
  name: string;
  color: string;
  description: string;
}

export interface Lesson {
  id: string;
  belt_id: string;
  order: number;
  title: string;
  summary: string;
  markdown: string;
  starter_code: string;
  hints: string[];
}

export interface Curriculum {
  belts: Belt[];
  lessons: Lesson[];
}

export interface ExecutionResult {
  success: boolean;
  passed: boolean | null;
  stage: string;
  stdout: string;
  stderr: string;
  duration_ms: number;
}

export interface LintDiagnostic {
  line_start: number;
  col_start: number;
  line_end: number;
  col_end: number;
  severity: "error" | "warning" | "info";
  code: string | null;
  message: string;
}

export interface LintResult {
  diagnostics: LintDiagnostic[];
  duration_ms: number;
}

export interface ComponentStatus {
  current: string;
  latest: string | null;
  update_available: boolean;
  url: string | null;
}

export interface UpdateStatus {
  enabled: boolean;
  checked_at: number | null;
  app: ComponentStatus;
  curriculum: ComponentStatus;
  errors: string[];
}
