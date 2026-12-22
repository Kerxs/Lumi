import { ConfigurationConstant } from '@kit.AbilityKit';
import { curves } from '@kit.ArkUI';
import { core } from '../core/Core';
import { prefs } from '../core/Prefs';

/** The colours of theme.slint / Theme.kt. */
export interface Colors {
  bg: string;
  pane: string;
  surface: string;
  surfaceAlt: string;
  sunken: string;
  border: string;
  borderStrong: string;
  text: string;
  muted: string;
  faint: string;
  accent: string;
  accentText: string;
  accentSoft: string;
  success: string;
  successSoft: string;
  warning: string;
  warningSoft: string;
  danger: string;
  dangerSoft: string;
}

const LIGHT: Colors = {
  bg: '#F5F5F5', pane: '#EFEFEF', surface: '#FFFFFF', surfaceAlt: '#F7F7F7', sunken: '#F0F0F0',
  border: '#E5E5E5', borderStrong: '#D4D4D4', text: '#111111', muted: '#5F5F63', faint: '#8E8E93',
  accent: '#111111', accentText: '#FFFFFF', accentSoft: '#EBEBEB',
  success: '#13865A', successSoft: '#E2F5EB', warning: '#A86200', warningSoft: '#FFF2DB',
  danger: '#C8323F', dangerSoft: '#FDE8EA'
};

const DARK: Colors = {
  bg: '#111111', pane: '#161616', surface: '#1C1C1C', surfaceAlt: '#242424', sunken: '#0C0C0C',
  border: '#2A2A2A', borderStrong: '#3A3A3A', text: '#F5F5F5', muted: '#A1A1A6', faint: '#6E6E73',
  accent: '#F5F5F5', accentText: '#111111', accentSoft: '#2C2C2C',
  success: '#5FD39B', successSoft: '#1E3A2D', warning: '#F2C45F', warningSoft: '#3D331B',
  danger: '#FF8A8A', dangerSoft: '#45242A'
};

export const RADIUS = 10;
export const RADIUS_LARGE = 14;
export const GAP = 12;
export const PAD = 16;

@ObservedV2
class Theme {
  @Trace c: Colors = LIGHT;
  private systemDark: boolean = false;

  /** The system changed, or the user picked another theme. */
  apply(systemDark?: boolean): void {
    if (systemDark !== undefined) {
      this.systemDark = systemDark;
    }
    const dark = prefs.theme === 'dark' || (prefs.theme === 'system' && this.systemDark);
    this.c = dark ? DARK : LIGHT;
    let mode = ConfigurationConstant.ColorMode.COLOR_MODE_NOT_SET;
    if (prefs.theme === 'dark') {
      mode = ConfigurationConstant.ColorMode.COLOR_MODE_DARK;
    } else if (prefs.theme === 'light') {
      mode = ConfigurationConstant.ColorMode.COLOR_MODE_LIGHT;
    }
    // the system's own controls (text cursor, file picker) follow
    core.ctx.getApplicationContext().setColorMode(mode);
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
  motion(ms: number): AnimateParam {
    return { duration: prefs.motion ? ms : 0, curve: curves.cubicBezierCurve(0.33, 1, 0.68, 1) };
  }
}

export const theme: Theme = new Theme();
