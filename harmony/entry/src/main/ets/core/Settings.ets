import { core } from './Core';
import { prefs } from './Prefs';
import { CourseItem, CoursesAnswer, Field, Form, Group, ModelList, Saved } from './Types';

const EMPTY: Form = {
  basic: [],
  groups: [],
  summaries: { account: '', auto: '', tiku: '', answer: '', notify: '' },
  service: { name: '', endpoint: '' },
  regions: [],
  backups: [],
  canAddBackup: true
};

const SAVE_AFTER = 600;

/** The settings: text values by id, and the form the core makes of them. Saved by itself. */
@ObservedV2
class Settings {
  @Trace values: Record<string, string> = {};
  @Trace form: Form = EMPTY;
  /** Sections that need attention (red dots). */
  @Trace alerts: string[] = [];
  /** Why 开始运行 cannot start ('' = ready). */
  @Trace problem: string = '';
  @Trace moreOpen: boolean = false;
  @Trace detecting: boolean = false;
  @Trace detectError: string = '';
  private timer: number = -1;

  load(): void {
    this.values = JSON.parse(core.call('loadSettings', [core.paths.config, core.paths.template])) as Record<string, string>;
    this.refresh();
  }

  get(id: string): string {
    const v = this.values[id];
    return v === undefined ? '' : v;
  }

  on(id: string): boolean {
    return this.get(id) === 'true';
  }

  json(): string {
    return JSON.stringify(this.values);
  }

  set(id: string, value: string): void {
    this.setAll([id], [value]);
  }

  /** The model list, where several can be chosen: what the core says of it now. */
  modelList(action: string = '', arg: string = ''): ModelList {
    return JSON.parse(core.call('modelList', [this.json(), action, arg])) as ModelList;
  }

  /** A tap in the model list: 'pick' or 'toggle'. */
  choose(action: string, model: string): void {
    const set = this.modelList(action, model).set;
    const ids = Object.keys(set);
    if (ids.length > 0) {
      this.setAll(ids, ids.map((id: string) => set[id]));
    }
  }

  setAll(ids: string[], values: string[]): void {
    const key = ids.indexOf('tiku.key');
    if (key >= 0 && !ids.includes('tiku.endpoint') && !ids.includes('tiku.backup_providers')) {
      // the models added from the list are asked with the same key
      const list: string | undefined = this.modelList('key', values[key]).set['tiku.backup_providers'];
      if (list !== undefined) {
        ids = ids.concat('tiku.backup_providers');
        values = values.concat(list);
      }
    }
    const next: Record<string, string> = {};
    Object.keys(this.values).forEach((k: string) => {
      next[k] = this.values[k];
    });
    ids.forEach((id: string, i: number) => {
      next[id] = values[i];
    });
    this.values = next;
    this.refresh();
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.save(), SAVE_AFTER);
  }

  refresh(): void {
    const values = this.json();
    this.form = JSON.parse(core.call('form', [values])) as Form;
    this.alerts = core.call('sectionAlerts', [values]).split(',').filter((s: string) => s.length > 0);
    this.problem = core.call('setupProblem', [values]);
  }

  /** '' or why the settings could not be written. */
  save(): string {
    clearTimeout(this.timer);
    return core.call('saveSettings', [core.paths.config, core.paths.template, this.json()]);
  }

  group(id: string): Group | undefined {
    return this.form.groups.find((g: Group) => g.id === id);
  }

  basic(ids: string[]): Field[] {
    return this.form.basic.filter((f: Field) => ids.includes(f.id));
  }

  /** Changes to the list of backup services. */
  backupList(): string {
    return this.get('tiku.backup_providers');
  }

  setBackups(value: string): void {
    this.set('tiku.backup_providers', value);
  }

  promote(index: number): void {
    const r = JSON.parse(core.call('promoteBackup', [this.backupList(), index.toString(), this.get('tiku.endpoint'),
      this.get('tiku.key'), this.get('tiku.model')])) as Saved;
    this.setAll(['tiku.endpoint', 'tiku.key', 'tiku.model', 'tiku.backup_providers'],
      [r.endpoint ?? '', r.key ?? '', r.model ?? '', r.value]);
  }

  // ---------------------------------------------------------------- courses

  courseIds(): string[] {
    return this.get('common.course_list').split(',').map((s: string) => s.trim()).filter((s: string) => s.length > 0);
  }

  /** What the run will study, in words. */
  courseText(): string {
    const ids = this.courseIds();
    const names = prefs.courses.filter((c: CourseItem) => ids.includes(c.courseId)).map((c: CourseItem) => c.title);
    if (names.length > 0) {
      return names.join('、');
    }
    return ids.length > 0 ? '课程 ID ' + ids.join(',') : '开始运行时选择';
  }

  /** 识别课程: log in and read the course list. True when there is one to pick from. */
  async detect(): Promise<boolean> {
    if (this.detecting) {
      return false;
    }
    this.detecting = true;
    this.detectError = this.save();
    if (this.detectError.length === 0) {
      const r = JSON.parse(await core.later('listCourses', [core.paths.config])) as CoursesAnswer;
      if (r.ok) {
        prefs.courses = r.courses ?? [];
        prefs.save();
      } else {
        this.detectError = r.error ?? '识别失败';
      }
    }
    this.detecting = false;
    return this.detectError.length === 0;
  }
}

export const settings: Settings = new Settings();
