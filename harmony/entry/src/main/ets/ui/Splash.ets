import { AnimatorResult, curves } from '@kit.ArkUI';
import { BACK, EASE, GLIDE, theme } from './Theme';

const BRAND = 'Lumi 课光';

/** The splash is over: the brand row shows itself from here on. */
@ObservedV2
class SplashState {
  @Trace done: boolean = true;

  /** What may cover the page (an update, a hot fix) waits until the page is there. */
  async wait(): Promise<void> {
    while (!this.done) {
      await new Promise<void>((go: () => void) => {
        setTimeout(go, 100);
      });
    }
  }
}

export const splash: SplashState = new SplashState();

/** The brand in the top left (in the side bar of a wide window): the splash's icon and letters land
 * exactly on it. */
@ComponentV2
export struct BrandRow {
  @Param stacked: boolean = false;

  @Builder
  parts() {
    Image($r('app.media.brand_icon')).width(36).height(36).syncLoad(true).id('brand-icon')
    Text(BRAND).fontSize(this.stacked ? 12 : 15).fontWeight(FontWeight.Medium).fontColor(theme.c.text).id('brand-name')
  }

  build() {
    Column() {
      if (this.stacked) {
        Column({ space: 6 }) {
          this.parts()
        }
      } else {
        Row({ space: 10 }) {
          this.parts()
        }.width('100%')
      }
    }.opacity(splash.done ? 1 : 0)
  }
}

// The timeline in ms: the same as the desktop's splash.slint, Splash.kt and Splash.swift.
const NAME_AT = 1240;
const FLIGHT_AT = 1940;
const FLIGHT = 560;
const APART = 60; // the letters leave one after the other; the place of a space counts
const END = FLIGHT_AT + FLIGHT + (BRAND.length - 1) * APART;
const RING: curves.ICurve = curves.cubicBezierCurve(0.45, 0, 0.2, 1);

/** The icon's star on the 128-unit grid (`python assets/render_icon.py outline`), bent with the ring. */
const STAR: number[] = [
  101.5, 26.5, 100.4, 27.6, 98.1, 30.8, 96.1, 35.9, 95.6, 42.2, 96.4, 49.4, 97.5, 56.6, 98.0, 62.2, 98.0, 64.3, 97.9, 62.2,
  96.9, 56.7, 93.6, 50.7, 88.4, 47.2, 83.0, 47.3, 78.6, 49.7, 75.7, 52.3, 74.6, 53.4, 75.7, 52.3, 78.3, 49.4, 80.7, 45.0,
  80.8, 39.6, 77.3, 34.4, 71.3, 31.1, 65.8, 30.1, 63.7, 30.0, 65.8, 30.0, 71.4, 30.5, 78.6, 31.6, 85.8, 32.4, 92.1, 31.9,
  97.2, 29.9, 100.4, 27.6
];
const STAR_X = 88.04; // its middle, on the ring
const STAR_Y = 39.96;

/** A place in the splash's own coordinates (vp). */
interface Place {
  x: number;
  y: number;
  w: number;
  h: number;
}

function part(t: number, from: number, ms: number, curve: curves.ICurve): number {
  return curve.interpolate(Math.min(1, Math.max(0, (t - from) / ms)));
}

function mix(a: number, b: number, p: number): number {
  return a + (b - a) * p;
}

/** 光环合拢: the dark tile grows, the ring of light is drawn once round, the star lights up where its
 * ends met, the name slides out from behind the icon, and icon and letters fly to the brand row.
 * One clock gives every frame. */
@ComponentV2
export struct Splash {
  @Local t: number = 0;
  @Local wide: number = 0;
  @Local tall: number = 0;
  /** Where to fly to, looked up when it takes off. */
  @Local icon: Place | undefined = undefined;
  @Local name: Place | undefined = undefined;
  @Param small: number = 15; // the brand row's text size
  private nameWidth: number = 0;
  private nameHeight: number = 0;
  private light: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));
  private clock: AnimatorResult | undefined = undefined;

  aboutToAppear(): void {
    const ui = this.getUIContext();
    const size = ui.getMeasureUtils().measureTextSize({ textContent: BRAND, fontSize: 40, fontWeight: FontWeight.Medium });
    this.nameWidth = Math.ceil(ui.px2vp(Number(size.width)));
    this.nameHeight = ui.px2vp(Number(size.height));
  }

  aboutToDisappear(): void {
    this.clock?.cancel();
  }

  private begin(): void {
    if (this.clock !== undefined) {
      return;
    }
    const clock = this.getUIContext().createAnimator({
      duration: END, easing: 'linear', delay: 0, fill: 'forwards', direction: 'normal', iterations: 1, begin: 0, end: END
    });
    clock.onFrame = (t: number): void => {
      if (t >= FLIGHT_AT && this.icon === undefined) {
        this.icon = this.find('brand-icon');
        this.name = this.find('brand-name');
      }
      this.t = t;
      this.draw();
    };
    clock.onFinish = (): void => {
      splash.done = true;
    };
    this.clock = clock;
    // the page below is built with the first frame: the clock starts after it
    setTimeout((): void => {
      clock.play();
    }, 60);
    // whatever happens, the page must come
    setTimeout((): void => {
      splash.done = true;
    }, END + 3000);
  }

  private find(id: string): Place | undefined {
    const ui = this.getUIContext();
    try {
      const it = ui.getComponentUtils().getRectangleById(id);
      const own = ui.getComponentUtils().getRectangleById('splash-corner');
      return {
        x: ui.px2vp(it.windowOffset.x - own.windowOffset.x), y: ui.px2vp(it.windowOffset.y - own.windowOffset.y),
        w: ui.px2vp(it.size.width), h: ui.px2vp(it.size.height)
      };
    } catch (e) {
      return undefined;
    }
  }

  private flies(): boolean {
    return this.t >= FLIGHT_AT && this.icon !== undefined && this.name !== undefined;
  }

  /** How much of the name is still behind the icon. */
  private hidden(): number {
    return (27 + this.nameWidth) * (1 - part(this.t, NAME_AT, 320, GLIDE));
  }

  /** Icon, a gap of 27 and the name in size 40: shrunk with the icon (96 to 36) they are the brand
   * row's 10 and 15. Before the name is out, the icon stands in the middle. */
  private home(): Place {
    return {
      x: (this.wide - 96 - 27 - this.nameWidth + this.hidden()) / 2, y: this.tall / 2 - 60, w: 96, h: 96
    };
  }

  private box(): Place {
    const from = this.home();
    const to = this.icon;
    if (!this.flies() || to === undefined) {
      return from;
    }
    const p = part(this.t, FLIGHT_AT, FLIGHT, GLIDE);
    return { x: mix(from.x, to.x, p), y: mix(from.y, to.y, p), w: mix(from.w, to.w, p), h: mix(from.h, to.h, p) };
  }

  private glow(): number {
    return part(this.t, 980, 260, EASE);
  }

  private grown(): number {
    return part(this.t, 0, 300, BACK);
  }

  /** The drawn light: the ring from the star's place clockwise, and the star once it has closed. */
  private draw(): void {
    if (this.t > NAME_AT) {
      return;
    }
    const c = this.light;
    const k = 96 / 128;
    c.clearRect(0, 0, 96, 96);
    const sweep = part(this.t, 200, 640, RING) * 2 * Math.PI;
    if (sweep > 0.01) {
      c.beginPath();
      c.arc(48, 48, 34 * k, -Math.PI / 4, -Math.PI / 4 + sweep);
      c.globalAlpha = 0.25;
      c.strokeStyle = '#8C9CFF';
      c.lineWidth = 9 * k;
      c.stroke();
      c.globalAlpha = 1;
      c.strokeStyle = '#E2DCFF';
      c.lineWidth = 3.6 * k;
      c.stroke();
    }
    const open = part(this.t, 860, 300, BACK);
    if (open > 0) {
      c.beginPath();
      for (let i = 0; i < STAR.length; i += 2) {
        const x = (STAR_X + (STAR[i] - STAR_X) * open) * k;
        const y = (STAR_Y + (STAR[i + 1] - STAR_Y) * open) * k;
        if (i === 0) {
          c.moveTo(x, y);
        } else {
          c.lineTo(x, y);
        }
      }
      c.closePath();
      c.fillStyle = '#FFFFFF';
      c.fill();
    }
  }

  /** The name one character at a time, each a little later than the one before, in its real size: it
   * ends as the same text in the same place as the brand row's. Each piece is the whole name with
   * the other characters unseen, so that every character stands where it does in the name. */
  @Builder
  letter(i: number) {
    Text() {
      ForEach(BRAND.split(''), (c: string, k: number) => {
        Span(c).fontColor(k === i ? theme.c.text : '#00000000')
      }, (c: string, k: number) => k + c)
    }
    .fontSize(mix(40, this.small, part(this.t, FLIGHT_AT + i * APART, FLIGHT, GLIDE)))
    .fontWeight(FontWeight.Medium)
    .maxLines(1)
    .position({
      x: mix(this.home().x + 96 + 27, this.name?.x ?? 0, part(this.t, FLIGHT_AT + i * APART, FLIGHT, GLIDE)),
      y: mix(this.home().y + 48 - this.nameHeight / 2, this.name?.y ?? 0, part(this.t, FLIGHT_AT + i * APART, FLIGHT, GLIDE))
    })
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      Column()
        .width('100%')
        .height('100%')
        .backgroundColor(theme.c.bg)
        .opacity(1 - part(this.t, FLIGHT_AT, 420, EASE))
        .expandSafeArea([SafeAreaType.SYSTEM], [SafeAreaEdge.TOP, SafeAreaEdge.BOTTOM])
      // the corner the places are counted from: the background reaches under the status bar, and with it
      // the rectangle the system gives for the whole
      Column().width(1).height(1).id('splash-corner')
      if (this.wide > 0) {
        if (!this.flies()) {
          Stack({ alignContent: Alignment.TopStart }) {
            Text(BRAND).fontSize(40).fontWeight(FontWeight.Medium).fontColor(theme.c.text).maxLines(1)
              .translate({ x: -this.hidden() })
          }
          .width(this.nameWidth)
          .height(this.nameHeight)
          .clip(true)
          .opacity(part(this.t, NAME_AT, 320, GLIDE))
          .position({ x: this.home().x + 96 + 27, y: this.home().y + 48 - this.nameHeight / 2 })
        }
        Stack() {
          if (this.glow() < 1) {
            Image($r('app.media.brand_tile')).width(96).height(96).syncLoad(true)
              .opacity(Math.min(1, this.grown()))
              .scale({ x: 0.55 + 0.45 * this.grown(), y: 0.55 + 0.45 * this.grown() })
            Canvas(this.light).width(96).height(96)
          }
          // the icon's own picture, with its soft light: the very one that waits in the brand row
          Image($r('app.media.brand_icon')).width('100%').height('100%').syncLoad(true).opacity(this.glow())
        }
        .width(this.box().w)
        .height(this.box().h)
        .position({ x: this.box().x, y: this.box().y })
        if (this.flies()) {
          ForEach([0, 1, 2, 3, 5, 6], (i: number) => {
            this.letter(i)
          }, (i: number) => i.toString())
        }
      }
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.Block) // the page below is not to be touched before it is seen
    .accessibilityLevel('no-hide-descendants')
    .onAreaChange((_: Area, now: Area) => {
      this.wide = Number(now.width);
      this.tall = Number(now.height);
      this.begin();
    })
  }
}
