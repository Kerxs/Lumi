import { common } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PAD, RADIUS, Theme, theme } from '../ui/Theme';
import { Btn } from '../ui/Components';
import { Dialogs } from '../ui/Dialogs';
import { Guide } from '../ui/Guide';
import { BAR, glass, PAGE, Pane } from '../ui/Glass';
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
  @Monitor('place.tab', 'place.pages', 'place.wide', 'look.glass', 'look.glassPanes', 'paint.c')
  room(): void {
    nav.under = glass.floats && !nav.wide ? BAR : 0;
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
      Stack({ alignContent: Alignment.TopEnd }) {
        // a system symbol: characters like ▶ and ⚙ come out as coloured emoji
        SymbolGlyph(sign).fontSize(22).fontColor([nav.tab === id ? theme.c.accent : (glass.floats && !nav.wide ? theme.c.muted : theme.c.faint)]).margin({ left: 4, right: 4 })
        if (id === 'settings' && settings.alerts.length > 0) {
          Circle({ width: 7, height: 7 }).fill(theme.c.danger)
        }
      }
      Text(label).fontSize(12).fontColor(nav.tab === id ? theme.c.accent : theme.c.muted)
    }
    .justifyContent(FlexAlign.Center)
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

  @Builder
  tabs() {
    Row() {
      this.tab('run', '课程任务', $r('sys.symbol.house'))
      this.tab('settings', '设置', $r('sys.symbol.gearshape'))
    }
    .width('100%')
    .height(glass.floats ? 68 : 'auto')
    .backgroundColor(glass.floats ? '#00000000' : theme.c.surface)
    .border({ width: { top: glass.floats ? 0 : 1 }, color: theme.c.border })
    .expandSafeArea(glass.floats ? [] : [SafeAreaType.SYSTEM], [SafeAreaEdge.BOTTOM])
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
            if (!glass.floats) {
              this.tabs()
            }
          }.width('100%').height('100%').id(PAGE).backgroundColor(theme.c.bg)

          if (glass.floats) {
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
