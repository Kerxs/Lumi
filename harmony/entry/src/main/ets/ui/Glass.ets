import { image } from '@kit.ImageKit';
import { uiMaterial, UIContext } from '@kit.ArkUI';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import lumi from 'liblumi.so';
import { prefs } from '../core/Prefs';
import { RADIUS_DIALOG, theme } from './Theme';

// 液态玻璃: the bar with the tabs, the dialogs and the buttons. Where the system has a material of its own for
// that (HarmonyOS 26, on devices that support it) it is that one, and how it bends and colours what is under
// it is the system's matter. Elsewhere the app draws it: ArkUI can blur what is under a component but not bend
// it, so a picture of it goes to the core, which draws the pane as the other apps do (glasspane.rs).
// What is pressed is of glass, and with 底板也用液态玻璃 also the grounds of the bar and the dialogs, which are solid at
// first. Cards never are.

/** The id of what lies under everything that floats. */
export const PAGE = 'lumi-page';
/** The room the bar takes from the end of a page, with the gap above it. */
export const BAR = 84;

/** Pixels per vp of the pictures: what they show is soft anyway. */
const FINE = 1.75;
/** Between two looks at a page that moves by itself. */
const PAUSE = 24;

function supported(): boolean {
  try {
    return deviceInfo.sdkApiVersion >= 26 && uiMaterial.isImmersiveMaterialSupported();
  } catch (e) {
    hilog.warn(0, 'lumi', 'material: %{public}s', JSON.stringify(e));
    return false;
  }
}

const NATIVE: boolean = supported();

@ObservedV2
class Glass {
  /** The system has a material for this. */
  readonly native: boolean = NATIVE;
  /** Goes up whenever the page may look different. */
  @Trace turn: number = 0;
  /** A part of a component can be pictured since API 15. */
  readonly works: boolean = NATIVE || deviceInfo.sdkApiVersion >= 15;
  private timer: number = -1;
  private rest: number = -1;

  get on(): boolean {
    return this.works && prefs.glass !== 'none';
  }

  /** What floats is of glass too. */
  get floats(): boolean {
    return prefs.glassPanes && this.on;
  }

  /** Also once more when it has come to rest: the last picture may be of the frame before. */
  moved(): void {
    if (!this.floats || this.native) {
      return;
    }
    this.turn = this.turn + 1;
    clearTimeout(this.rest);
    this.rest = setTimeout(() => {
      this.turn = this.turn + 1;
    }, 120);
  }

  /** The page moves by itself for a while: another tab, another look. */
  moving(ms: number = 480): void {
    if (!this.floats || this.native) {
      return;
    }
    clearInterval(this.timer);
    const end = Date.now() + ms;
    this.timer = setInterval(() => {
      this.moved();
      if (Date.now() > end) {
        clearInterval(this.timer);
      }
    }, PAUSE);
  }

  /**
   * The pane of this size and place over the page as it is now; undefined when there is no picture. The page
   * is pictured on the system's threads: waiting for it here would hold up what the finger moves.
   */
  async draw(ui: UIContext, kind: string, area: Area, radius: number): Promise<image.PixelMap | undefined> {
    try {
      const page = ui.getComponentUtils().getRectangleById(PAGE);
      const at = area.globalPosition;
      // the page's corner is where the window's is, but for the system's bars
      const left = ui.vp2px(Number(at.x)) - page.windowOffset.x;
      const top = ui.vp2px(Number(at.y)) - page.windowOffset.y;
      const wide = ui.vp2px(Number(area.width));
      const high = ui.vp2px(Number(area.height));
      const box: SnapBox = {
        left: Math.max(0, Math.floor(left)), top: Math.max(0, Math.floor(top)),
        right: Math.min(page.size.width, Math.ceil(left + wide)), bottom: Math.min(page.size.height, Math.ceil(top + high))
      };
      if (box.right - box.left < 8 || box.bottom - box.top < 8) {
        return undefined;
      }
      const scale = Math.min(1, FINE / ui.vp2px(1));
      // made smaller afterwards: with a scale of its own the system pictures another part than the region
      const under = await ui.getComponentSnapshot().get(PAGE, { region: box });
      await under.scale(scale, scale);
      const pixels = new ArrayBuffer(under.getPixelBytesNumber());
      under.readPixelsToBufferSync(pixels);
      const across = under.getImageInfoSync().size.width;
      under.release();
      const pane = lumi.glass(pixels, across, JSON.stringify({
        x: (left - box.left) * scale, y: (top - box.top) * scale, width: wide * scale, height: high * scale,
        radius: ui.vp2px(radius) * scale, unit: ui.vp2px(1) * scale, level: prefs.glass === 'ultra' ? 2 : 1, kind: kind,
        tint: theme.dark ? (prefs.black ? '#252525' : '#303030') : '#FFFFFF'
      } as PaneRequest));
      if (pane === undefined) {
        return undefined;
      }
      return image.createPixelMapSync(pane.pixels, {
        size: { width: pane.width, height: pane.height }, srcPixelFormat: image.PixelMapFormat.RGBA_8888,
        pixelFormat: image.PixelMapFormat.RGBA_8888, alphaType: image.AlphaType.PREMUL
      });
    } catch (e) {
      hilog.warn(0, 'lumi', 'glass: %{public}s', JSON.stringify(e));
      return undefined;
    }
  }
}

interface SnapBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface PaneRequest {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  unit: number;
  level: number;
  kind: string;
  tint: string;
}

export const glass: Glass = new Glass();

/** The system's material as the ground of what floats. */
class Material implements AttributeModifier<CommonAttribute> {
  private thin: boolean = prefs.glass === 'ultra';

  applyNormalAttribute(it: CommonAttribute): void {
    it.systemMaterial(new uiMaterial.ImmersiveMaterial({
      // not ULTRA_THIN: the words under a dialog would mix with its own
      style: this.thin ? uiMaterial.ImmersiveStyle.THIN : uiMaterial.ImmersiveStyle.REGULAR
    }));
  }
}

/** The ground of a plain button of glass: the text's colour at 7 % (dark 15 %), so that the pane or the card under it is seen. */
export function clearGround(pressed: boolean): string {
  return theme.dark ? (pressed ? '#3DF5F5F5' : '#26F5F5F5') : pressed ? '#1D111111' : '#12111111';
}

/** Around the open tab at rest: calm and dark, or in a colour its soft shade. */
export function openTab(): string {
  return prefs.accent.length > 0 ? theme.c.accentSoft : theme.dark ? '#8C000000' : '#1C111111';
}

/** The light on the edge of the drop around the open tab; nothing without 液态玻璃. */
export function shine(): LinearGradientOptions {
  return {
    direction: GradientDirection.Bottom,
    colors: !glass.on ? [[CLEAR_EDGE, 0], [CLEAR_EDGE, 1]] : [['#8CFFFFFF', 0], ['#59FFFFFF', 0.03], ['#0DFFFFFF', 0.09],
      [CLEAR_EDGE, 0.5], ['#0AFFFFFF', 0.91], ['#59FFFFFF', 0.97], ['#8CFFFFFF', 1]]
  };
}

const CLEAR_EDGE: string = '#00FFFFFF';

/** The ground of a button: `color`, with 液态玻璃 in the system's material or with a little light on it. */
export class Pressable implements AttributeModifier<ButtonAttribute> {
  private glass: boolean = glass.on;
  private color: string;
  private bright: boolean;
  private plain: boolean;

  constructor(color: string, plain: boolean) {
    this.color = color;
    // a bright ground cannot get brighter, and shade makes it look dirty; on a dark one much light looks like dust
    this.bright = color.length > 7 ? !theme.dark : parseInt(color.substring(1), 16) > 0x808080;
    this.plain = plain;
  }

  applyNormalAttribute(it: ButtonAttribute): void {
    if (!this.glass || this.plain) {
      it.backgroundColor(this.color);
    } else if (glass.native) {
      it.systemMaterial(new uiMaterial.ImmersiveMaterial({
        style: uiMaterial.ImmersiveStyle.THIN,
        // an opaque colour would hide the material
        materialColor: this.color.length === 7 ? '#B3' + this.color.substring(1) : this.color,
        applyShadow: false, interactive: true, lightEffect: {}
      }));
    } else {
      it.backgroundColor(this.color).linearGradient({
        direction: GradientDirection.Bottom,
        // the fine light above and below (measured on a phone's control centre); a border can only have one colour
        colors: [['#8CFFFFFF', 0], ['#66FFFFFF', 0.018], [this.bright ? '#4DFFFFFF' : '#1AFFFFFF', 0.045], ['#00FFFFFF', 0.5], ['#00FFFFFF', 0.95],
          ['#66FFFFFF', 0.982], ['#8CFFFFFF', 1]]
      }).border({ width: 0.7, color: '#14FFFFFF', radius: 100 });
    }
  }
}

@Builder
function nothing() {
}

/** What floats over the page, on its ground: solid with a thin border, or glass. */
@ComponentV2
export struct Pane {
  /** 'bar' or 'dialog'. */
  @Param kind: string = 'dialog';
  @Param radius: number = RADIUS_DIALOG;
  @BuilderParam content: () => void = nothing;
  @Local page: Glass = glass;
  @Local picture: image.PixelMap | undefined = undefined;
  @Local area: Area | undefined = undefined;
  private busy: boolean = false;
  private again: boolean = false;

  @Monitor('page.turn', 'page.floats')
  moved(): void {
    if (glass.native) {
      return;
    }
    this.draw();
  }

  /** One picture at a time; what moved meanwhile is in the next one. */
  private async draw(): Promise<void> {
    if (this.busy) {
      this.again = true;
      return;
    }
    this.busy = true;
    do {
      this.again = false;
      this.picture = this.area === undefined || !glass.floats || glass.native ? undefined
        : await glass.draw(this.getUIContext(), this.kind, this.area, this.radius);
    } while (this.again);
    this.busy = false;
  }

  /** Neither drawn by the app nor by the system. */
  private solid(): boolean {
    return this.picture === undefined && !(glass.floats && glass.native);
  }

  build() {
    Stack() {
      if (this.picture !== undefined && this.area !== undefined) {
        Image(this.picture)
          .width(this.area.width)
          .height(this.area.height)
          .objectFit(ImageFit.Fill)
          .syncLoad(true)
          .draggable(false)
          .hitTestBehavior(HitTestMode.Transparent)
          .accessibilityLevel('no')
      }
      if (glass.floats && glass.native) {
        Column() {
          this.content()
        }
        .borderRadius(this.radius)
        .attributeModifier(new Material())
      } else {
        Column() {
          this.content()
        }
        .borderRadius(this.radius)
        .backgroundColor(this.solid() ? theme.c.surface : '#00000000')
        .border({ width: 1, color: this.solid() ? theme.c.border : '#00000000', radius: this.radius })
        .onAreaChange((_: Area, now: Area) => {
          this.area = now;
          this.draw();
        })
      }
    }
    .borderRadius(this.radius)
    .shadow(this.picture === undefined ? undefined : { radius: 24, color: theme.dark ? '#66000000' : '#29000000', offsetY: 6 })
  }
}
