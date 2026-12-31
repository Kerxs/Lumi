/** The JSON of rust/crates/xxt-ffi (view.rs, form.rs).
 *
 * In a list (`Repeat`) a row whose key is still there keeps the item it was made with. So a row that
 * changes in place looks its item up in the traced state by that key (`live`), and does not show
 * `r.item` itself; where a new row is as good, the key holds everything the row shows. */
export interface Row {
  name: string;
  percent: number;
  done: string;
  total: string;
  state: string;
}

export interface VideoItem {
  title: string;
  sources: string[];
  position: number;
}

export interface Question {
  index: number;
  type: string;
  title: string;
  options: string;
  answer: string;
  source: string;
  origin?: string;
}

export interface WorkItem {
  id: number;
  title: string;
  phase: string;
  coverRate: number;
  questions: Question[];
}

export interface CourseItem {
  courseId: string;
  clazzId: string;
  title: string;
}

export interface ManualTask {
  course: string;
  chapter: string;
  kind: string;
  name: string;
}

export interface LogLine {
  level: string;
  message: string;
  time: string;
  /** Its number in the run (set by the app). */
  id?: number;
}

export interface Snapshot {
  rev: number;
  worksRev: number;
  activeMs: number;
  running?: boolean;
  paused?: boolean;
  suspended?: boolean;
  result?: string;
  course?: string;
  chapter?: string;
  finished?: number;
  progress?: Row[];
  videos?: VideoItem[];
  works?: WorkItem[];
  prompt?: string;
  courses?: CourseItem[] | null;
  manual?: ManualTask[];
  logFirst?: number;
  logFrom?: number;
  logNext?: number;
  logs?: LogLine[];
}

export interface RunEvent {
  type: string;
  text?: string;
}

export interface Option {
  value: string;
  label: string;
  hint?: string;
  order?: number;
}

export interface Field {
  id: string;
  type: string;
  label: string;
  hint: string;
  value: string;
  more?: boolean;
  min?: number;
  max?: number;
  decimals?: number;
  suffix?: string;
  confirm?: string;
  options?: Option[];
  modes?: Option[];
  mode?: string;
  choices?: Option[];
}

export interface Group {
  id: string;
  title: string;
  subtitle: string;
  fields: Field[];
}

export interface Service {
  name: string;
  endpoint: string;
  custom?: boolean;
  console?: string;
}

export interface Region {
  id: string;
  label: string;
  services: Service[];
}

export interface Backup {
  endpoint: string;
  key: string;
  model: string;
  name: string;
  problem: string;
}

export interface Summaries {
  account: string;
  auto: string;
  tiku: string;
  answer: string;
  notify: string;
}

export interface Form {
  basic: Field[];
  groups: Group[];
  summaries: Summaries;
  service: Service;
  regions: Region[];
  backups: Backup[];
  canAddBackup: boolean;
}

/** The models chosen from the list in their order, and what to say about them (aiproviders::model_list). */
export interface ModelList {
  set: Record<string, string>;
  models: string[];
  note: string;
  canEnable: boolean;
  full: boolean;
}

export interface Models {
  ok: boolean;
  error?: string;
  models?: string[];
  hidden?: number;
}

export interface LanServer {
  endpoint: string;
  models: string[];
}

export interface LanAnswer {
  ok: boolean;
  error?: string;
  found?: LanServer[];
}

export interface Saved {
  ok?: boolean;
  error?: string;
  value: string;
  endpoint?: string;
  key?: string;
  model?: string;
}

export interface CoursesAnswer {
  ok: boolean;
  error?: string;
  courses?: CourseItem[];
}

export interface Notice {
  label: string;
  notes: string;
}

export interface UpdateAnswer {
  error: string;
  version: string;
  notes: string;
  url: string;
}

export interface Typed {
  done: number;
  total: number;
  ok: boolean;
}

export interface DataStats {
  logSize: string;
}

export interface Link {
  url: string;
}

/** The accent colours of one look (xxt-core's palette.rs). */
export interface Shades {
  accent: string;
  pressed: string;
  text: string;
  soft: string;
}

export interface Preset {
  name: string;
  color: string;
}

/** What `palette` makes of a colour; "" is 黑白. */
export interface Palette {
  valid: boolean;
  color: string;
  name: string;
  hue: number;
  light: Shades;
  dark: Shades;
  presets?: Preset[];
}
