import { LengthMetrics, RectShape } from '@kit.ArkUI';
import { CARDS, Colors, theme } from './Theme';
import { Card, Cell, Hint, Input, OptionRow, Options, Rule, SwitchRow } from './Components';
import { glass } from './Glass';
import { iconOf } from './Nav';
import { core } from '../core/Core';
import { prefs } from '../core/Prefs';
import { Palette, Preset } from '../core/Types';

// 外观与动画: the pictures of the looks to choose from, and the theme colour's swatches (look.slint).

const CLEAR = '#00000000';
const WRONG = '颜色写成 #RRGGBB，例如 #3B82F6';
const NEAR: FlexSpaceOptions = { main: LengthMetrics.vp(4), cross: LengthMetrics.vp(4) };

/** A piece of the small picture. A component and not a builder: a builder's plain values are not
 * told of another look. */
@ComponentV2
struct Block {
  @Param w: number = 0;
  @Param h: number = 0;
  @Param u: number = 1;
  @Param color: string = '';

  build() {
    Column()
      .width(this.w * this.u)
      .height(this.h * this.u)
      .borderRadius(Math.min(this.w, this.h) / 2 * this.u)
      .backgroundColor(this.color)
  }
}

/** The app in small, 60 by 42 units, in the light or the dark look. */
@ComponentV2
struct LookSide {
  @Param dark: boolean = true;
  @Param black: boolean = false;
  @Param glass: number = 0;
  @Param u: number = 1;

  @Computed
  get c(): Colors {
    return theme.look(this.dark, this.black);
  }

  private line(): string {
    return this.dark ? '#30FFFFFF' : '#22000000';
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      // two tiles with their bars
      ForEach([5, 31], (x: number) => {
        Stack({ alignContent: Alignment.TopStart }) {
          Column() {
            Block({ w: 10, h: 2, u: this.u, color: this.line() })
          }.position({ x: 3 * this.u, y: 3 * this.u })
          Column() {
            Block({ w: 18, h: 1.6, u: this.u, color: this.line() })
          }.position({ x: 3 * this.u, y: 6.5 * this.u })
          Column() {
            Block({ w: x === 5 ? 12.6 : 7.2, h: 1.6, u: this.u, color: this.c.accent })
          }.position({ x: 3 * this.u, y: 6.5 * this.u })
        }
        .width(24 * this.u)
        .height(11 * this.u)
        .borderRadius(2.5 * this.u)
        .backgroundColor(this.c.surface)
        .position({ x: x * this.u, y: 5 * this.u })
      }, (x: number) => x.toString())
      // three buttons
      Row({ space: this.u }) {
        ForEach([0, 1, 2], (i: number) => {
          Block({ w: 16, h: 6, u: this.u, color: i === 0 ? this.c.accent : this.line() })
        }, (i: number) => i.toString())
      }.position({ x: 5 * this.u, y: 20 * this.u })
      if (this.glass > 0) {
        // glass: colours under the bar, drawn long by its edge
        Row({ space: 4 * this.u }) {
          ForEach(['#3B82F6', '#A855F7', '#EC4899', '#F97316'], (c: string) => {
            Column().width(6 * this.u).height((this.glass > 1 ? 5.6 : 4.6) * this.u).borderRadius(2.4 * this.u)
              .backgroundColor(c).opacity(this.glass > 1 ? 0.85 : 0.5)
          }, (c: string) => c)
        }.position({ x: 12 * this.u, y: 28.4 * this.u })
      }
      // the tabs
      Row({ space: 8.4 * this.u }) {
        ForEach([0, 1, 2, 3], (i: number) => {
          Block({ w: 3.2, h: 3.2, u: this.u, color: i === 0 ? this.c.accent : this.line() })
        }, (i: number) => i.toString())
      }
      .width(50 * this.u)
      .height(8 * this.u)
      .padding({ left: 6 * this.u })
      .borderRadius(4 * this.u)
      .backgroundColor(this.glass > 0 ? '#73' + this.c.surface.substring(1) : this.c.surface)
      .border({ width: this.glass > 0 ? 1 : 0, color: this.line(), radius: 4 * this.u })
      .position({ x: 5 * this.u, y: 30 * this.u })
    }
    .width(60 * this.u)
    .height(42 * this.u)
    .backgroundColor(this.c.bg)
  }
}

/** `split`: the left half light, the right half dark (跟随系统). */
@ComponentV2
struct LookPicture {
  @Param dark: boolean = true;
  @Param black: boolean = false;
  @Param split: boolean = false;
  @Param glass: number = 0;
  @Param u: number = 1;

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      LookSide({ dark: this.dark && !this.split, black: this.black, glass: this.glass, u: this.u })
      if (this.split) {
        Stack({ alignContent: Alignment.TopStart }) {
          Column() {
            LookSide({ dark: true, black: this.black, u: this.u })
          }.width(60 * this.u).height(42 * this.u).position({ x: -30 * this.u, y: 0 })
        }
        .width(30 * this.u)
        .height(42 * this.u)
        .clip(true)
        .position({ x: 30 * this.u, y: 0 })
      }
    }
    .width(60 * this.u)
    .height(42 * this.u)
    .borderRadius(7 * this.u)
    .clip(true)
    .border({ width: 1, color: theme.c.borderStrong, radius: 7 * this.u })
    .accessibilityLevel('no-hide-descendants')
  }
}

/** What is chosen, beside the big picture. */
@ComponentV2
struct LookChip {
  @Param text: string = '';
  @Param dot: string = '';

  build() {
    Row({ space: 7 }) {
      if (this.dot.length > 0) {
        Circle({ width: 12, height: 12 }).fill(this.dot)
      }
      Text(this.text).fontSize(12).fontColor(theme.c.text).maxLines(1)
    }
    .height(28)
    .padding({ left: 12, right: 12 })
    .backgroundColor(theme.c.surface)
    .border({ width: 1, color: theme.c.border, radius: 14 })
  }
}

/** A round colour; the chosen one has a ring and a tick. `halves`: 黑白, both of its sides. */
@ComponentV2
struct Swatch {
  @Param name: string = '';
  @Param fill: string = '';
  @Param halves: boolean = false;
  @Param ring: string = '';
  @Param tick: string = '#FFFFFF';
  /** The one that opens the rainbow: a plus until its colour is the chosen one. */
  @Param plus: boolean = false;
  @Param current: boolean = false;
  @Event press: () => void = () => {};

  build() {
    Stack() {
      Column()
        .width(this.current ? 42 : 34)
        .height(this.current ? 42 : 34)
        .border({ width: 2, color: this.current ? this.ring : CLEAR, radius: 21 })
        .animation(theme.own(240))
      Column()
        .width(32)
        .height(32)
        .border({ width: 1, color: theme.dark ? '#26FFFFFF' : '#18000000', radius: 16 })
        .backgroundColor(this.fill)
        .linearGradient(this.halves ? {
          angle: 90, colors: [['#111111', 0], ['#111111', 0.5], ['#F5F5F5', 0.5], ['#F5F5F5', 1]]
        } : undefined)
      SymbolGlyph(this.plus && !this.current ? $r('sys.symbol.plus') : $r('sys.symbol.checkmark'))
        .fontSize(15)
        .fontColor([this.tick])
        .opacity(this.plus || this.current ? 1 : 0)
        .animation(theme.own(240))
      if (this.halves) {
        // the same tick in black, on the white half only
        Row() {
          SymbolGlyph($r('sys.symbol.checkmark'))
            .fontSize(15)
            .fontColor(['#111111'])
        }
        .width(44)
        .height(44)
        .justifyContent(FlexAlign.Center)
        .clipShape(new RectShape({ width: 22, height: 44 }).offset({ x: 22, y: 0 }))
        .opacity(this.current ? 1 : 0)
        .animation(theme.own(240))
      }
    }
    .width(44)
    .height(44)
    .borderRadius(22)
    .focusable(true)
    .hoverEffect(HoverEffect.Scale)
    .accessibilityGroup(true)
    .accessibilityText(this.name + (this.current ? '，已选中' : ''))
    .onClick(() => this.press())
  }
}

function made(text: string): Palette {
  return JSON.parse(core.call('palette', [text])) as Palette;
}

/** 主题颜色: the presets, and with “+” a rainbow and a field for any other colour. */
@ComponentV2
struct AccentPicker {
  @Local open: boolean = false;
  /** What was typed: the field keeps it (#38f), not what it became (#3388FF). */
  @Local code: string = prefs.accent;
  @Local wrong: boolean = false;
  private presets: Preset[] = made('').presets ?? [];

  aboutToAppear(): void {
    this.open = this.custom();
  }

  private custom(): boolean {
    return !this.presets.some((p: Preset) => p.color === prefs.accent);
  }

  private take(palette: Palette): void {
    theme.change(() => theme.tint(palette));
    prefs.save();
  }

  private preset(p: Preset): void {
    this.fold(false);
    this.wrong = false;
    this.code = p.color;
    this.take(made(p.color));
  }

  private typed(text: string): void {
    this.code = text;
    const palette = made(text);
    this.wrong = !palette.valid;
    // an emptied field is no choice yet: 黑白 has its own swatch
    if (palette.color.length > 0 && palette.color !== prefs.accent) {
      this.take(palette);
    }
  }

  private slide(hue: number, mode: SliderChangeMode): void {
    const palette = made('hue=' + Math.round(hue));
    this.wrong = false;
    this.code = palette.color;
    theme.tint(palette);
    if (mode === SliderChangeMode.End || mode === SliderChangeMode.Click) {
      prefs.save();
    }
  }

  private fold(open: boolean): void {
    this.getUIContext().animateTo(theme.motion(240), () => {
      this.open = open;
    });
  }

  build() {
    Cell({ top: 12, bottom: 12, gap: 0 }) {
      Flex({ wrap: FlexWrap.Wrap, space: NEAR }) {
        Repeat<Preset>(this.presets).each((p: RepeatItem<Preset>) => {
          Swatch({
            name: p.item.name, fill: p.item.color.length > 0 ? p.item.color : CLEAR, halves: p.item.color.length === 0,
            ring: p.item.color.length > 0 ? p.item.color : theme.c.text,
            current: prefs.accent === p.item.color, press: () => this.preset(p.item)
          })
        }).key((p: Preset) => p.name)
        Swatch({
          name: '自定义', plus: true, current: this.custom(), fill: this.custom() ? theme.c.accent : theme.c.fill,
          ring: theme.c.accent, tick: this.custom() ? theme.c.accentText : theme.c.text, press: () => this.fold(!this.open)
        })
      }
      if (this.open) {
        Column({ space: 8 }) {
          Row({ space: 12 }) {
            Slider({ value: theme.palette.hue, min: 0, max: 360, step: 1, style: SliderStyle.InSet })
              .layoutWeight(1)
              .height(44)
              .trackThickness(20)
              .trackColor(new LinearGradient([{ color: '#F04242', offset: 0 }, { color: '#F0F042', offset: 0.167 },
                { color: '#42F042', offset: 0.333 }, { color: '#42F0F0', offset: 0.5 }, { color: '#4242F0', offset: 0.667 },
                { color: '#F042F0', offset: 0.833 }, { color: '#F04242', offset: 1 }]))
              .selectedColor(CLEAR)
              .blockSize({ width: 20, height: 20 })
              .blockColor(prefs.accent.length > 0 ? theme.c.accent : CLEAR)
              .blockBorderColor('#FFFFFF')
              .blockBorderWidth(3)
              .accessibilityText('自定义颜色')
              .onChange((hue: number, mode: SliderChangeMode) => this.slide(hue, mode))
            Column() {
              Input({ value: this.code, example: '#3B82F6', bad: this.wrong, change: (v: string) => this.typed(v) })
            }.width(112)
          }.width('100%')

          if (this.wrong) {
            Hint({ text: WRONG, color: theme.c.warning })
          }
        }
        .width('100%')
        .alignItems(HorizontalAlign.Start)
        .padding({ top: 10 })
        .transition(TransitionEffect.OPACITY.animation(theme.motion(240)))
      }
    }
  }
}

/** The look in words. */
export function lookName(): string {
  return theme.dark ? prefs.black ? '纯黑' : '深色' : '浅色';
}

@ComponentV2
export struct LooksPage {
  private mode(value: string): void {
    theme.change(() => {
      prefs.theme = value;
    });
    prefs.save();
  }

  private pane(value: string): void {
    prefs.glass = value;
    prefs.save();
    glass.moving();
  }

  private black(on: boolean): void {
    theme.change(() => {
      prefs.black = on;
    });
    prefs.save();
  }

  build() {
    Column({ space: CARDS }) {
      Row({ space: 16 }) {
        LookPicture({ u: 2.2, dark: theme.dark, black: prefs.black, glass: 0 })
        Column({ space: 8 }) {
          Text('外观').fontSize(24).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
          Flex({ wrap: FlexWrap.Wrap, space: { main: LengthMetrics.vp(8), cross: LengthMetrics.vp(8) } }) {
            LookChip({ text: lookName() + (prefs.theme === 'system' ? ' · 跟随系统' : '') })
            LookChip({ text: theme.palette.name, dot: theme.c.accent })
          }
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)
      }.width('100%').padding({ left: 4 })

      Card({ title: '明暗', icon: $r('sys.symbol.eye') }) {
        Options() {
          OptionRow({ title: '跟随系统', current: prefs.theme === 'system', press: () => this.mode('system') }) {
            LookPicture({ split: true, black: prefs.black })
          }
          OptionRow({ title: '浅色', current: prefs.theme === 'light', press: () => this.mode('light') }) {
            LookPicture({ dark: false })
          }
          OptionRow({ title: '深色', current: prefs.theme === 'dark', press: () => this.mode('dark') }) {
            LookPicture({ black: prefs.black })
          }
        }
      }
      Card({ title: '深色背景', icon: $r('sys.symbol.eye_slash') }) {
        Options() {
          OptionRow({ title: '深灰', current: !prefs.black, press: () => this.black(false) }) {
            LookPicture()
          }
          OptionRow({ title: '纯黑', hint: 'OLED 屏幕更省电', current: prefs.black, press: () => this.black(true) }) {
            LookPicture({ black: true })
          }
        }
      }
      Card({ title: '主题颜色', subtitle: '用在按钮、进度条和选中的地方', icon: iconOf('ui') }) {
        AccentPicker()
      }
      Card({ title: '液态玻璃', subtitle: '按钮等可以点的地方变成玻璃', icon: $r('sys.symbol.circle') }) {
        Options() {
          OptionRow({ title: '关闭', current: prefs.glass === 'none', press: () => this.pane('none') }) {
            LookPicture({ dark: theme.dark, black: prefs.black })
          }
          OptionRow({ title: '标准', hint: '更柔和，字更清楚', current: prefs.glass === 'standard', press: () => this.pane('standard') }) {
            LookPicture({ dark: theme.dark, black: prefs.black })
          }
          OptionRow({ title: '极致', hint: '更透', current: prefs.glass === 'ultra', press: () => this.pane('ultra') }) {
            LookPicture({ dark: theme.dark, black: prefs.black })
          }
        }
        if (glass.on) {
          SwitchRow({
            label: '底板也用液态玻璃', hint: '底栏变成透明玻璃，弹窗变成磨砂玻璃；关闭时是实色', value: prefs.glassPanes, change: (on: boolean) => {
              prefs.glassPanes = on;
              prefs.save();
              glass.moving();
            }
          })
          Cell() {
            Hint({
              text: glass.native ? '正在使用系统自带的沉浸材质' : glass.works ? '系统没有沉浸材质，正在使用应用内置的玻璃' : '系统版本太低，按钮保持实色',
              color: glass.works ? theme.c.muted : theme.c.warning
            })
          }
        }
      }
      Card({ title: '动画', icon: $r('sys.symbol.play') }) {
        SwitchRow({
          label: '界面动画', hint: '页面和卡片的过渡；关掉后立即切换', value: prefs.motion, change: (on: boolean) => {
            prefs.motion = on;
            prefs.save();
          }
        })
        Rule()
        SwitchRow({
          label: '启动动画', hint: '打开应用时播放图标动画', value: prefs.splash, change: (on: boolean) => {
            prefs.splash = on;
            prefs.save();
          }
        })
      }
      Card({ title: '提醒', icon: iconOf('notify') }) {
        SwitchRow({
          label: '运行结束提醒', hint: '任务结束时用系统通知告诉你', value: prefs.alertOnFinish, change: (on: boolean) => {
            prefs.alertOnFinish = on;
            prefs.save();
          }
        })
      }
    }.width('100%')
  }
}
