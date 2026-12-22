import { common, ConfigurationConstant } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { RADIUS, theme } from '../ui/Theme';
import { Btn } from '../ui/Components';
import { Dialogs } from '../ui/Dialogs';
import { Guide } from '../ui/Guide';
import { nav } from '../ui/Nav';
import { RunPage } from '../ui/RunPage';
import { SettingsPage } from '../ui/SettingsPage';
import { core } from '../core/Core';
import { GUIDE, prefs, STATEMENT } from '../core/Prefs';
import { settings } from '../core/Settings';
import { checkHotfix, checkUpdate } from '../core/Update';

const WIDE = 840;

@Entry
@ComponentV2
struct Index {
  @Local ready: boolean = false;
  @Local broken: string = '';

  aboutToAppear(): void {
    this.begin();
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
    prefs.load(ctx);
    theme.apply(ctx.config.colorMode === ConfigurationConstant.ColorMode.COLOR_MODE_DARK);
    ctx.getApplicationContext().on('environment', {
      onConfigurationUpdated: (c) => {
        if (prefs.theme === 'system') {
          theme.apply(c.colorMode === ConfigurationConstant.ColorMode.COLOR_MODE_DARK);
        }
      },
      onMemoryLevel: () => {}
    });
    settings.load();
    nav.guide = prefs.guide < GUIDE || prefs.statement < STATEMENT;
    this.ready = true;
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
        SymbolGlyph(sign).fontSize(22).fontColor([nav.tab === id ? theme.c.accent : theme.c.faint]).margin({ left: 4, right: 4 })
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
      nav.tab = id;
      if (id === 'settings' && !nav.wide) {
        nav.pages = [];
      }
    })
  }

  @Builder
  body() {
    Column() {
      if (nav.tab === 'settings') {
        SettingsPage()
      } else {
        RunPage()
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
        Column() {
          Image($r('app.media.brand_icon')).width(72).height(72)
        }.width('100%').height('100%').justifyContent(FlexAlign.Center)
      } else if (nav.guide) {
        Column() {
          Guide()
        }.width('100%').height('100%').alignItems(HorizontalAlign.Center)
      } else if (nav.wide) {
        Row() {
          Column({ space: 6 }) {
            Image($r('app.media.brand_icon')).width(40).height(40).margin({ top: 16, bottom: 10 })
            this.tab('run', '课程任务', $r('sys.symbol.house'))
            this.tab('settings', '设置', $r('sys.symbol.gearshape'))
          }.width(92).height('100%').backgroundColor(theme.c.pane)

          this.body()
        }.width('100%').height('100%')
      } else {
        Column() {
          this.body()
          Row() {
            this.tab('run', '课程任务', $r('sys.symbol.house'))
            this.tab('settings', '设置', $r('sys.symbol.gearshape'))
          }.width('100%').backgroundColor(theme.c.surface).border({ width: { top: 1 }, color: theme.c.border })
          .expandSafeArea([SafeAreaType.SYSTEM], [SafeAreaEdge.BOTTOM])
        }.width('100%').height('100%')
      }
      if (this.ready && !nav.guide) {
        Dialogs()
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
