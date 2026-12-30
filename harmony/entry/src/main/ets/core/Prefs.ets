import { preferences } from '@kit.ArkData';
import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { CourseItem } from './Types';

/** Raise when the guide gets a new page (and when the statement changes, STATEMENT). */
export const GUIDE = 1;
export const STATEMENT = 1;

// A stored value of another type counts as not stored.
function text(p: preferences.Preferences, key: string, none: string): string {
  const v = p.getSync(key, none);
  return typeof v === 'string' ? v : none;
}

function flag(p: preferences.Preferences, key: string, none: boolean): boolean {
  const v = p.getSync(key, none);
  return typeof v === 'boolean' ? v : none;
}

function count(p: preferences.Preferences, key: string): number {
  const v = p.getSync(key, 0);
  return typeof v === 'number' ? v : 0;
}

/** Interface preferences: what is not a setting of the run. */
@ObservedV2
export class Prefs {
  /** system | light | dark */
  @Trace theme: string = 'dark';
  /** 纯黑, whenever the look is dark. */
  @Trace black: boolean = false;
  /** 主题颜色: '' is 黑白, else #RRGGBB. Its shades are stored too: starting needs no call into the core. */
  @Trace accent: string = '';
  shades: string = '';
  /** 液态玻璃: none | standard | ultra */
  @Trace glass: string = 'none';
  /** 底板也用液态玻璃 */
  @Trace glassPanes: boolean = false;
  @Trace motion: boolean = true;
  @Trace splash: boolean = true;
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
      const theme = text(p, 'theme', 'dark');
      this.theme = ['system', 'light', 'dark'].includes(theme) ? theme : 'dark';
      this.black = flag(p, 'black', false);
      this.accent = text(p, 'accent', '');
      this.shades = text(p, 'shades', '');
      const glass = text(p, 'glass', 'none');
      this.glass = ['standard', 'ultra'].includes(glass) ? glass : 'none';
      this.glassPanes = flag(p, 'glassPanes', false);
      this.motion = flag(p, 'motion', true);
      this.splash = flag(p, 'splash', true);
      this.alertOnFinish = flag(p, 'alertOnFinish', true);
      this.autoUpdate = flag(p, 'autoUpdate', true);
      this.preview = text(p, 'preview', 'single');
      this.guide = count(p, 'guide');
      this.statement = count(p, 'statement');
      courses = text(p, 'courses', '[]');
    } catch (e) {
      hilog.error(0, 'lumi', 'preferences not read: %{public}s', JSON.stringify(e));
    }
    try {
      const list = JSON.parse(courses) as CourseItem[];
      this.courses = Array.isArray(list) ? list : [];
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
      p.putSync('black', this.black);
      p.putSync('accent', this.accent);
      p.putSync('shades', this.shades);
      p.putSync('glass', this.glass);
      p.putSync('glassPanes', this.glassPanes);
      p.putSync('motion', this.motion);
      p.putSync('splash', this.splash);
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
