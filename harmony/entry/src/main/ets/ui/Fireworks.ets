import { prefs } from '../core/Prefs';
import { splash } from './Splash';
import { theme } from './Theme';

interface Rocket {
  x: number;
  y: number;
  at: number;
  tint: string;
  /** On the light look. */
  deep: string;
  reach: number;
}

const ROCKETS: Rocket[] = [
  { x: 0.24, y: 0.3, at: 0.0, tint: '#FFC857', deep: '#D98E00', reach: 0.22 },
  { x: 0.74, y: 0.22, at: 0.35, tint: '#FF5D73', deep: '#E0304E', reach: 0.26 },
  { x: 0.5, y: 0.36, at: 0.8, tint: '#5AC8FA', deep: '#0A84D6', reach: 0.24 },
  { x: 0.16, y: 0.18, at: 1.3, tint: '#B78CFF', deep: '#7C4DFF', reach: 0.2 },
  { x: 0.86, y: 0.4, at: 1.6, tint: '#6EE7A0', deep: '#12A150', reach: 0.22 },
  { x: 0.52, y: 0.17, at: 2.1, tint: '#FFC857', deep: '#D98E00', reach: 0.3 },
];
const SECONDS = 4;

/** 新年快乐: a few fireworks over the guide, once (desktop fireworks.slint, the same numbers).
 * Six rockets, each rises for 0.5 s and bursts into 24 sparks for 1.4 s; 4 s in all, once. It takes no touches. */
@ComponentV2
export struct Fireworks {
  @Local over: boolean = false;
  private pen: CanvasRenderingContext2D = new CanvasRenderingContext2D(new RenderingContextSettings(true));
  private timer: number = -1;
  private start: number = 0;

  private stop(): void {
    clearInterval(this.timer);
    this.timer = -1;
  }

  private begin(): void {
    if (!prefs.motion) {
      this.over = true;
      return;
    }
    this.timer = setInterval(() => {
      if (!splash.done) {
        return;
      }
      const now = Date.now();
      if (this.start === 0) {
        this.start = now;
      }
      const t = (now - this.start) / 1000;
      this.pen.clearRect(0, 0, this.pen.width, this.pen.height);
      if (t >= SECONDS) {
        this.stop();
        this.over = true;
        return;
      }
      ROCKETS.forEach((r: Rocket) => this.rocket(r, t - r.at));
      this.pen.globalAlpha = 1;
    }, 16);
  }

  private rocket(r: Rocket, t: number): void {
    if (t <= 0 || t >= 1.9) {
      return;
    }
    const g = this.pen;
    const x = g.width * r.x;
    const y = g.height * r.y;
    g.fillStyle = theme.dark ? r.tint : r.deep;
    if (t < 0.5) {
      g.globalAlpha = 0.9 - t;
      g.fillRect(x - 1.5, y + (g.height - y) * Math.pow(1 - t / 0.5, 2), 3, 14);
      return;
    }
    const p = (t - 0.5) / 1.4;
    const reach = Math.min(g.width, g.height) * r.reach;
    for (let tail = 0; tail < 4; tail++) {
      const q = Math.max(0, p - tail * 0.045);
      const far = reach * (1 - Math.pow(1 - q, 3));
      const radius = (6 - tail * 1.2) / 2 * (1 - 0.4 * p);
      g.globalAlpha = (1 - Math.pow(p, 2.5)) * (1 - tail * 0.24);
      for (let i = 0; i < 24; i++) {
        const a = i * Math.PI / 12;
        const d = far * (i % 2 === 0 ? 1 : 0.6);
        g.beginPath();
        g.arc(x + d * Math.cos(a), y + d * Math.sin(a) + reach * 0.3 * q * q, radius, 0, Math.PI * 2);
        g.fill();
      }
    }
  }

  aboutToDisappear(): void {
    this.stop();
  }

  build() {
    Column() {
      if (!this.over) {
        Canvas(this.pen).width('100%').height('100%').hitTestBehavior(HitTestMode.None).onReady(() => {
          // also after a change of size
          if (this.timer < 0) {
            this.begin();
          }
        })
      }
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.None)
    .accessibilityLevel('no-hide-descendants')
  }
}
