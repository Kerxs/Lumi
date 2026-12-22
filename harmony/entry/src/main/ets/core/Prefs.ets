import { preferences } from '@kit.ArkData';
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { CourseItem } from './Types';

/** Raise when the guide gets a new page (and when the statement changes, STATEMENT). */
export const GUIDE = 1;
export const STATEMENT = 1;

/** Interface preferences: what is not a setting of the run. */
@ObservedV2
class Prefs {
  @Trace theme: string = 'system';
  @Trace motion: boolean = true;
  @Trace alertOnFinish: boolean = true;
  @Trace autoUpdate: boolean = true;
  @Trace preview: string = 'single';
  @Trace guide: number = 0;
  @Trace statement: number = 0;
  @Trace courses: CourseItem[] = [];
  private store: preferences.Preferences | undefined = undefined;

  load(ctx: common.Context): void {
    let courses = '[]';
    try {
      const p = preferences.getPreferencesSync(ctx, { name: 'app' });
      this.store = p;
      this.theme = p.getSync('theme', 'system') as string;
      this.motion = p.getSync('motion', true) as boolean;
      this.alertOnFinish = p.getSync('alertOnFinish', true) as boolean;
      this.autoUpdate = p.getSync('autoUpdate', true) as boolean;
      this.preview = p.getSync('preview', 'single') as string;
      this.guide = p.getSync('guide', 0) as number;
      this.statement = p.getSync('statement', 0) as number;
      courses = p.getSync('courses', '[]') as string;
    } catch (e) {
      hilog.error(0, 'lumi', 'preferences not read: %{public}s', JSON.stringify(e));
    }
    try {
      this.courses = JSON.parse(courses) as CourseItem[];
    } catch (e) {
      this.courses = [];
    }
  }

  save(): void {
    const p = this.store;
    if (p === undefined) {
      return;
    }
    try {
      p.putSync('theme', this.theme);
      p.putSync('motion', this.motion);
      p.putSync('alertOnFinish', this.alertOnFinish);
      p.putSync('autoUpdate', this.autoUpdate);
      p.putSync('preview', this.preview);
      p.putSync('guide', this.guide);
      p.putSync('statement', this.statement);
      p.putSync('courses', JSON.stringify(this.courses));
      p.flush().catch(() => hilog.error(0, 'lumi', 'preferences not saved'));
    } catch (e) {
      hilog.error(0, 'lumi', 'preferences not saved: %{public}s', JSON.stringify(e));
    }
  }
}

export const prefs: Prefs = new Prefs();
