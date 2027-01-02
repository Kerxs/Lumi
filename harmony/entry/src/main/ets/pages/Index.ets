import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { curves } from '@kit.ArkUI';
import { PAD, RADIUS, Theme, theme } from '../ui/Theme';
import { Btn } from '../ui/Components';
import { Dialogs } from '../ui/Dialogs';
import { Guide } from '../ui/Guide';
import { BAR, clearGround, glass, openTab, PAGE, Pane, shine } from '../ui/Glass';
import { nav, Nav } from '../ui/Nav';
import { RunPage } from '../ui/RunPage';
import { SettingsPage } from '../ui/SettingsPage';
import { BrandRow, Splash, splash } from '../ui/Splash';
import { core } from '../core/Core';
import { GUIDE, Prefs, prefs, STATEMENT } from '../core/Prefs';
import { Run, run } from '../core/Run';
import { settings } from '../core/Settings';
import { checkHotfix, checkUpdate } from '../core/Update';

const WIDE = 840;

@Entry
@ComponentV2
struct Index {
  @Local ready: boolean = false;
  @Local place: Nav = nav;
  @Local look: Prefs = prefs;
  @Local paint: Theme = theme;
  @Local task: Run = run;
  private follow: number = -1;
  // the mark in the bar: where it is (0 the first tab, 1 the second), and what is being done with it
  @Local at: number = 0;
  @Local across: number = 0;
  @Local held: boolean = false;
  @Local away: boolean = false;
  @Local sliding: boolean = false;
  private from: number = 0;
  // how flat the drop is pressed by the speed of the finger, 0 to 1. It springs back like jelly
  @Local flat: number = 0;
  private still: number = -1;
  @Local broken: string = '';

  aboutToAppear(): void {
    this.begin();
  }

  // a running task changes the page under the glass without a finger
  @Monitor('task.running')
  works(): void {
    clearInterval(this.follow);
    if (run.running) {
      this.follow = setInterval(() => glass.moved(), 1000);
    }
  }

  // 液态玻璃: the pages go on under the bar. What is under the glass changes without a finger: another page,
  // another look, a dialog
  @Monitor('place.tab', 'place.pages', 'place.wide', 'look.glass', 'paint.c')
  room(): void {
    nav.under = glass.on && !nav.wide ? BAR : 0;
    glass.moving();
  }

  onBackPress(): boolean {
    return nav.back();
  }

  private async begin(): Promise<void> {
    this.broken = '';
    const ctx = AppStorage.get<common.UIAbilityContext>('context') as common.UIAbilityContext;
    try {
      await core.setup(ctx);
    } catch (e) {
      // nothing is saved without its key: not even a new one in place of the old
      hilog.error(0, 'lumi', 'setup: %{public}s', JSON.stringify(e));
      this.broken = '系统密钥库暂时不可用，无法读取保存的账号。请解锁设备后重试。';
      return;
    }
    settings.load();
    nav.guide = prefs.guide < GUIDE || prefs.statement < STATEMENT;
    splash.done = !(prefs.splash && prefs.motion);
    this.ready = true;
    this.room();
    await splash.wait();
    if (await checkHotfix()) {
      nav.dialog = 'hotfix';
    } else if (prefs.autoUpdate && await checkUpdate(false) && nav.dialog.length === 0) {
      nav.dialog = 'update';
    }
  }

  @Builder
  tab(id: string, label: string, sign: Resource) {
    Column({ space: 2 }) {
      Stack() {
        Stack({ alignContent: Alignment.TopEnd }) {
          // a system symbol: characters like ▶ and ⚙ come out as coloured emoji
          SymbolGlyph(sign).fontSize(22).fontColor([nav.tab === id ? theme.c.accent : (glass.on && !nav.wide ? theme.c.muted : theme.c.faint)]).margin({ left: 4, right: 4 })
          if (id === 'settings' && settings.alerts.length > 0) {
            Circle({ width: 7, height: 7 }).fill(theme.c.danger)
          }
        }
      }.width(60).height(30)
      Text(label).fontSize(12).fontColor(nav.tab === id ? theme.c.accent : theme.c.muted)
    }
    .justifyContent(FlexAlign.Center)
    // the open tab is seen through the dome that lies on it: closer
    .scale(this.held && prefs.motion && Math.round(this.at) === (id === 'settings' ? 1 : 0) ? { x: 1.13, y: 1.13 } : { x: 1, y: 1 })
    .animation(theme.motion(240))
    .width(nav.wide ? 76 : '50%')
    .height(nav.wide ? 68 : 56)
    .borderRadius(RADIUS)
    .backgroundColor(nav.wide && nav.tab === id ? theme.c.accentSoft : '#00000000')
    .focusable(true)
    .accessibilityGroup(true)
    .accessibilityText(label)
    .onClick(() => {
      nav.show(id);
      if (id === 'settings' && !nav.wide) {
        nav.pages = [];
      }
    })
  }

  /** The mark goes to the open tab. */
  @Monitor('place.tab')
  slide(): void {
    if (this.sliding) {
      return;
    }
    this.away = true;
    this.getUIContext().animateTo({
      duration: prefs.motion ? 380 : 0, curve: curves.springMotion(0.38, 0.82), onFinish: () => {
        this.away = false;
      }
    }, () => {
      this.at = nav.tab === 'settings' ? 1 : 0;
    });
  }

  /** On the mark of the open tab, `x` from the start of the bar. */
  private onMark(x: number): boolean {
    return glass.on && this.across > 0 && Math.floor(x / (this.across / 2)) === Math.round(this.at);
  }

  private press(by: number): void {
    clearTimeout(this.still);
    if (!prefs.motion) {
      return;
    }
    this.getUIContext().animateTo({ curve: curves.springMotion(0.35, 0.48) }, () => {
      this.flat = Math.min(by, 1);
    });
    if (by > 0) {
      // a finger that stands still sends nothing
      this.still = setTimeout(() => this.press(0), 60);
    }
  }

  private letGo(): void {
    this.held = false;
    this.press(0);
    if (!this.sliding) {
      return;
    }
    const to = this.at >= 0.5 ? 'settings' : 'run';
    this.sliding = false;
    if (nav.tab === to) {
      this.slide();
    } else {
      nav.show(to);
    }
  }

  /**
   * The mark around the picture and the name of the open tab, as high as the bar: flat at rest; a drop of glass
   * that swells out of the bar under a finger and stays as large while it is pulled, the faster the longer and
   * flatter; on its way to the tab that was chosen it stays in the bar.
   */
  @Builder
  mark() {
    // two boxes: a second scale on one would take the place of the first
    Stack() {
      Column()
        .width('100%')
        .height('100%')
        .borderRadius(28)
        .backgroundColor(this.held || this.away || this.sliding ? clearGround() : openTab())
        .linearGradient(shine(this.held, this.held || this.away || this.sliding))
        .border({ width: 0.7, color: this.held || this.away || this.sliding ? (theme.dark ? '#2EFFFFFF' : '#1F000000') : '#00000000', radius: 28 })
        .scale(this.held && prefs.motion ? { x: 1.08, y: 1.36 } : { x: 1, y: 1 })
        .animation(theme.motion(240))
    }
    .width(this.across / 2 - 8)
    .height(56)
    .scale({ x: 1 + 0.16 * this.flat, y: 1 - 0.16 * this.flat })
    .translate({ x: 4 + this.at * this.across / 2 })
    .hitTestBehavior(HitTestMode.None)
  }

  @Builder
  tabs() {
    Stack({ alignContent: Alignment.Start }) {
      if (glass.on && this.across > 0) {
        this.mark()
      }
      Row() {
        this.tab('run', '课程任务', $r('sys.symbol.house'))
        this.tab('settings', '设置', $r('sys.symbol.gearshape'))
      }
      .width('100%')
    }
    .width('100%')
    .height(glass.on ? 68 : 'auto')
    .onAreaChange((_: Area, now: Area) => {
      this.across = Number(now.width);
      this.at = nav.tab === 'settings' ? 1 : 0;
    })
    .onTouch((e: TouchEvent) => {
      if (e.type === TouchType.Down) {
        this.held = this.onMark(e.touches[0].x);
      } else if (e.type === TouchType.Up || e.type === TouchType.Cancel) {
        this.letGo();
      }
    })
    .parallelGesture(PanGesture({ direction: PanDirection.Horizontal, distance: 8 })
      .onActionStart(() => {
        if (this.held) {
          this.sliding = true;
          this.from = this.at;
        }
      })
      .onActionUpdate((e: GestureEvent) => {
        if (this.sliding) {
          const to = Math.min(1, Math.max(0, this.from + e.offsetX / (this.across / 2)));
          // at the end of the bar it stands, however fast the finger goes on
          this.press(to === this.at ? 0 : Math.abs(e.velocityX) / 1100);
          this.at = to;
        }
      }))
    .backgroundColor(glass.on ? '#00000000' : theme.c.surface)
    .border({ width: { top: glass.on ? 0 : 1 }, color: theme.c.border })
    .expandSafeArea(glass.on ? [] : [SafeAreaType.SYSTEM], [SafeAreaEdge.BOTTOM])
  }

  @Builder
  body() {
    Column() {
      if (nav.tab === 'settings') {
        Column() {
          SettingsPage()
        }.width('100%').height('100%').transition(theme.page(1))
      } else {
        Column() {
          RunPage()
        }.width('100%').height('100%').transition(theme.page(-1))
      }
    }.layoutWeight(1)
  }

  build() {
    Stack({ alignContent: Alignment.Bottom }) {
      if (this.broken.length > 0) {
        Column({ space: 14 }) {
          Text(this.broken).fontSize(14).fontColor(theme.c.text).textAlign(TextAlign.Center)
          Btn({
            text: '重试', kind: 'primary', press: () => {
              this.begin();
            }
          })
        }.width('100%').height('100%').justifyContent(FlexAlign.Center).padding(24)
      } else if (!this.ready) {
        Column().width('100%').height('100%')
      } else if (nav.guide) {
        Column() {
          Guide()
        }.width('100%').height('100%').alignItems(HorizontalAlign.Center).transition(theme.page(-1))
      } else if (nav.wide) {
        Row() {
          Column({ space: 6 }) {
            BrandRow({ stacked: true }).margin({ top: 16, bottom: 10 })
            this.tab('run', '课程任务', $r('sys.symbol.house'))
            this.tab('settings', '设置', $r('sys.symbol.gearshape'))
          }.width(92).height('100%').backgroundColor(theme.c.pane)

          this.body()
        }.width('100%').height('100%').transition(theme.page(1))
      } else {
        Stack({ alignContent: Alignment.Bottom }) {
          Column() {
            BrandRow().padding({ left: PAD, right: PAD, top: 10, bottom: 2 })
            this.body()
            if (!glass.on) {
              this.tabs()
            }
          }.width('100%').height('100%').id(PAGE).backgroundColor(theme.c.bg)

          if (glass.on) {
            // 液态玻璃: the bar floats, and the page goes on under it
            Column() {
              Pane({ kind: 'bar', radius: 34 }) {
                this.tabs()
              }
            }.padding({ left: 20, right: 20, bottom: 8 })
          }
        }.width('100%').height('100%').transition(theme.page(1))
      }
      if (this.ready && !nav.guide) {
        Dialogs()
      }
      if (this.ready && !splash.done) {
        Splash({ small: nav.wide && !nav.guide ? 12 : 15 })
      }
      if (nav.toast.length > 0) {
        Text(nav.toast)
          .fontSize(13)
          .fontColor(theme.c.accentText)
          .backgroundColor(theme.c.accent)
          .borderRadius(RADIUS)
          .padding({ left: 16, right: 16, top: 11, bottom: 11 })
          .margin({ left: 20, right: 20, bottom: 76 })
          .constraintSize({ maxWidth: 520 })
          .transition(TransitionEffect.OPACITY.animation(theme.motion(240)))
          .hitTestBehavior(HitTestMode.None)
      }
    }
    .width('100%')
    .height('100%')
    .backgroundColor(theme.c.bg)
    .expandSafeArea([SafeAreaType.SYSTEM], [SafeAreaEdge.TOP, SafeAreaEdge.BOTTOM])
    .onAreaChange((_: Area, now: Area) => {
      nav.wide = Number(now.width) >= WIDE;
    })
  }
}
