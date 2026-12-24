import { common, Configuration, ConfigurationConstant } from '@kit.AbilityKit';
import { ColorMetrics, curves, UIContext, window } from '@kit.ArkUI';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { prefs } from '../core/Prefs';
import { Palette, Shades } from '../core/Types';

/** The colours of theme.slint / Theme.kt. */
export interface Colors {
  bg: string;
  pane: string;
  surface: string;
  surfaceAlt: string;
  /** Controls on a card. */
  fill: string;
  sunken: string;
  border: string;
  borderStrong: string;
  text: string;
  muted: string;
  faint: string;
  accent: string;
  accentPressed: string;
  accentText: string;
  accentSoft: string;
  success: string;
  successSoft: string;
  warning: string;
  warningSoft: string;
  danger: string;
  dangerSoft: string;
}

/** 黑白: the accent colours when none is picked, the same in every app (palette.rs). */
const BLACK_WHITE: Palette = {
  valid: true, color: '', name: '黑白', hue: 0,
  light: { accent: '#111111', pressed: '#000000', text: '#FFFFFF', soft: '#EBEBEB' },
  dark: { accent: '#F5F5F5', pressed: '#D9D9D9', text: '#111111', soft: '#2C2C2C' }
};

function light(a: Shades): Colors {
  return {
    bg: '#F5F5F5', pane: '#EFEFEF', surface: '#FFFFFF', surfaceAlt: '#F7F7F7', fill: '#F0F0F0', sunken: '#F0F0F0',
    border: '#E5E5E5', borderStrong: '#D4D4D4', text: '#111111', muted: '#5F5F63', faint: '#8E8E93',
    accent: a.accent, accentPressed: a.pressed, accentText: a.text, accentSoft: a.soft,
    success: '#13865A', successSoft: '#E2F5EB', warning: '#A86200', warningSoft: '#FFF2DB',
    danger: '#C8323F', dangerSoft: '#FDE8EA'
  };
}

/** `black`: 纯黑, for OLED screens. Only the backgrounds differ. */
function dark(a: Shades, black: boolean): Colors {
  return {
    bg: black ? '#000000' : '#111111', pane: black ? '#060606' : '#161616', surface: black ? '#101010' : '#1C1C1C',
    surfaceAlt: black ? '#191919' : '#242424', fill: black ? '#1F1F1F' : '#2A2A2A', sunken: black ? '#000000' : '#0C0C0C',
    border: black ? '#242424' : '#2A2A2A', borderStrong: '#3A3A3A', text: '#F5F5F5', muted: '#A1A1A6', faint: '#6E6E73',
    accent: a.accent, accentPressed: a.pressed, accentText: a.text, accentSoft: a.soft,
    success: '#5FD39B', successSoft: '#1E3A2D', warning: '#F2C45F', warningSoft: '#3D331B',
    danger: '#FF8A8A', dangerSoft: '#45242A'
  };
}

export const RADIUS = 12;
export const RADIUS_LARGE = 18;
export const RADIUS_DIALOG = 22;
export const GAP = 12;
export const PAD = 16;
/** Between two cards: the second one's title stands there. */
export const CARDS = 18;

/** The curves every platform uses (theme.slint, Theme.kt): the usual one, a slight overshoot for what
 * pops up, and the long run-out of what flies across. */
export const EASE: curves.ICurve = curves.cubicBezierCurve(0.33, 1, 0.68, 1);
export const BACK: curves.ICurve = curves.cubicBezierCurve(0.34, 1.56, 0.64, 1);
export const GLIDE: curves.ICurve = curves.cubicBezierCurve(0.22, 1, 0.36, 1);

/** Another look or colour takes this long everywhere. */
const TURN = 380;

const HEX: RegExp = new RegExp('^#[0-9A-Fa-f]{6}$');

function whole(s: Shades): boolean {
  return [s.accent, s.pressed, s.text, s.soft].every((c: string) => typeof c === 'string' && HEX.test(c));
}

/** The palette as it was stored; undefined when it is missing, damaged or not the stored colour's. */
function stored(): Palette | undefined {
  try {
    const p = JSON.parse(prefs.shades) as Palette;
    const fits = p.color === prefs.accent && HEX.test(p.color) && typeof p.name === 'string' && typeof p.hue === 'number';
    return fits && whole(p.light) && whole(p.dark) ? p : undefined;
  } catch (e) {
    return undefined;
  }
}

function isDark(c: Configuration): boolean {
  return c.colorMode === ConfigurationConstant.ColorMode.COLOR_MODE_DARK;
}

@ObservedV2
export class Theme {
  @Trace c: Colors = dark(BLACK_WHITE.dark, false);
  /** Whether the look is dark now, whatever it follows. */
  @Trace dark: boolean = true;
  /** The picked accent colour in both looks. */
  @Trace palette: Palette = BLACK_WHITE;
  private systemDark: boolean = false;
  private ctx: common.UIAbilityContext | undefined = undefined;
  private window: window.Window | undefined = undefined;
  private ui: UIContext | undefined = undefined;
  private turning: boolean = false;
  private turned: number = -1;

  /** The stored look, before the first page is there. */
  begin(ctx: common.UIAbilityContext): void {
    this.ctx = ctx;
    this.systemDark = isDark(ctx.config);
    const palette = stored();
    if (palette === undefined) {
      prefs.accent = '';
    } else {
      this.palette = palette;
    }
    this.apply();
    // now and not when the page is there: the system fades in what is added while its mode changes
    this.tellSystem();
    ctx.getApplicationContext().on('environment', {
      onConfigurationUpdated: (c: Configuration) => {
        // while the look is fixed this is the app's own colour mode, not the system's
        if (prefs.theme === 'system' && isDark(c) !== this.systemDark) {
          this.change(() => {
            this.systemDark = isDark(c);
          });
        }
      },
      onMemoryLevel: () => {}
    });
  }

  /** The page is loaded: from here on the window and the system's bars and controls follow. */
  attach(stage: window.WindowStage): void {
    try {
      this.window = stage.getMainWindowSync();
      this.ui = this.window.getUIContext();
    } catch (e) {
      hilog.error(0, 'lumi', 'window: %{public}s', JSON.stringify(e));
    }
    this.tellWindow();
  }

  /** The user picked another look or colour (`set` stores it): everything fades to it. */
  change(set: () => void): void {
    this.turning = true;
    clearTimeout(this.turned);
    this.turned = setTimeout(() => {
      this.turning = false;
    }, TURN);
    if (this.ui === undefined) {
      set();
      this.apply();
    } else {
      this.ui.animateTo(this.motion(TURN), () => {
        set();
        this.apply();
      });
    }
    this.tellSystem();
    this.tellWindow();
    if (prefs.theme === 'system') {
      // it may have changed while the look was fixed, and then nothing tells
      setTimeout(() => {
        const now = this.ctx !== undefined && isDark(this.ctx.config);
        if (prefs.theme === 'system' && now !== this.systemDark) {
          this.change(() => {
            this.systemDark = now;
          });
        }
      }, TURN);
    }
  }

  /** The accent colour alone, at once: for a finger on the rainbow. */
  tint(palette: Palette): void {
    prefs.accent = palette.color;
    prefs.shades = JSON.stringify(palette);
    this.palette = palette;
    this.apply();
  }

  private apply(): void {
    this.dark = prefs.theme === 'dark' || (prefs.theme === 'system' && this.systemDark);
    this.c = this.look(this.dark, prefs.black);
  }

  /** A control that stands on the page itself: there `fill` could hardly be seen in the light look. */
  get onPage(): string {
    return this.dark ? this.c.fill : this.c.surface;
  }

  /** The colours of a look, in the picked accent. */
  look(isDark: boolean, black: boolean): Colors {
    return isDark ? dark(this.palette.dark, black) : light(this.palette.light);
  }

  /** What the system draws: the bars and its own controls (text cursor, file picker). */
  private tellSystem(): void {
    let mode = ConfigurationConstant.ColorMode.COLOR_MODE_NOT_SET;
    if (prefs.theme !== 'system') {
      mode = this.dark ? ConfigurationConstant.ColorMode.COLOR_MODE_DARK : ConfigurationConstant.ColorMode.COLOR_MODE_LIGHT;
    }
    try {
      this.ctx?.getApplicationContext().setColorMode(mode);
    } catch (e) {
      hilog.warn(0, 'lumi', 'color mode: %{public}s', JSON.stringify(e));
    }
  }

  /** The window behind the page, and the empty one before the first frame of the next start. */
  private tellWindow(): void {
    try {
      this.window?.setWindowBackgroundColor(this.c.bg);
      if (deviceInfo.sdkApiVersion >= 20) {
        window.setStartWindowBackgroundColor('entry', 'EntryAbility', ColorMetrics.resourceColor(this.c.bg)).catch(() => {});
      }
    } catch (e) {
      hilog.warn(0, 'lumi', 'look: %{public}s', JSON.stringify(e));
    }
  }

  level(level: string): string {
    switch (level) {
      case 'ERROR':
      case 'CRITICAL':
        return this.c.danger;
      case 'WARNING':
        return this.c.warning;
      case 'SUCCESS':
        return this.c.success;
      default:
        return this.c.text;
    }
  }

  /** The shared durations (140 / 240 / 380 ms); 0 when 界面动画 is off. */
  motion(ms: number, curve: curves.ICurve = EASE, delay: number = 0): AnimateParam {
    return { duration: prefs.motion ? ms : 0, curve: curve, delay: prefs.motion ? delay : 0 };
  }

  /** For what a control animates by itself: its colours still change together with the look. */
  own(ms: number, curve: curves.ICurve = EASE): AnimateParam {
    return this.turning ? this.motion(TURN) : this.motion(ms, curve);
  }

  /** What comes into view fades in and lifts 14 vp, `after` ms later than the first. */
  appear(after: number = 0): TransitionEffect {
    return this.enter(TransitionEffect.translate({ y: 14 }).animation(this.motion(380, EASE, after))
      .combine(TransitionEffect.OPACITY.animation(this.motion(380, EASE, after))));
  }

  /** A page switch: the new page slides in 36 vp from the side it is on (1 right, -1 left) and fades in.
   * 0: it is just there, because the page around it is what moves. */
  page(side: number): TransitionEffect {
    if (side === 0) {
      return TransitionEffect.IDENTITY;
    }
    return this.enter(TransitionEffect.translate({ x: 36 * side }).animation(this.motion(380))
      .combine(TransitionEffect.OPACITY.animation(this.motion(240))));
  }

  /** What goes makes room at once, as on the other platforms. */
  private enter(effect: TransitionEffect): TransitionEffect {
    return TransitionEffect.asymmetric(effect, TransitionEffect.IDENTITY);
  }
}

export const theme: Theme = new Theme();
