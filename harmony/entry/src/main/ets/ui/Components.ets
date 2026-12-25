import { deviceInfo } from '@kit.BasicServicesKit';
import { EASE, GAP, PAD, RADIUS, RADIUS_DIALOG, RADIUS_LARGE, theme } from './Theme';
import { clearGround, glass, Pane, Pressable } from './Glass';
import { prefs } from '../core/Prefs';
import { run } from '../core/Run';
import { Option } from '../core/Types';

/** What a card or dialog shows when nothing is given. */
@Builder
function nothing() {
}

const CLEAR = '#00000000';
/** The space above and below what stands in a row. */
export const ROW = 12;

// ---------------------------------------------------------------- for the screen reader

/** Newer systems are told what a row is and whether it is on; for older ones `spoken` says it. */
const TELLS: boolean = deviceInfo.sdkApiVersion >= 20;

/** A whole row is one control. kind: switch | one (of several) | many */
class Role implements AttributeModifier<RowAttribute> {
  private kind: string;
  private on: boolean;

  constructor(kind: string, on: boolean) {
    this.kind = kind;
    this.on = on;
  }

  applyNormalAttribute(row: RowAttribute): void {
    if (deviceInfo.sdkApiVersion < 20) {
      return;
    }
    if (this.kind === 'one') {
      row.accessibilityRole(AccessibilityRoleType.RADIO);
      row.accessibilitySelected(this.on);
    } else {
      row.accessibilityRole(this.kind === 'switch' ? AccessibilityRoleType.SWITCH : AccessibilityRoleType.CHECKBOX);
      row.accessibilityChecked(this.on);
    }
  }
}

function spoken(words: string[], state: string): string {
  return words.concat(TELLS ? [] : [state]).filter((s: string) => s.length > 0).join('，');
}

// ---------------------------------------------------------------- cards

/** The heading of a card: above it, not in it. */
@ComponentV2
export struct GroupTitle {
  @Param title: string = '';
  @Param subtitle: string = '';
  @Param icon: Resource | undefined = undefined;

  build() {
    Row({ space: 9 }) {
      if (this.icon !== undefined) {
        SymbolGlyph(this.icon).fontSize(17).fontColor([theme.c.muted]).margin({ top: 1 })
      }
      Column({ space: 2 }) {
        if (this.title.length > 0) {
          Text(this.title).fontSize(14).fontWeight(600).fontColor(theme.c.muted)
            .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        }
        if (this.subtitle.length > 0) {
          Text(this.subtitle).fontSize(12).fontColor(theme.c.faint)
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .alignItems(VerticalAlign.Top)
    .padding({ left: 8, right: 8 })
  }
}

/** A group of rows: its title above a rounded card. Rows reach the card's edges; what is not a row
 * stands in a Cell. */
@ComponentV2
export struct Card {
  @Param title: string = '';
  @Param subtitle: string = '';
  @Param icon: Resource | undefined = undefined;
  @BuilderParam content: () => void = nothing;

  build() {
    Column({ space: 9 }) {
      if (this.title.length > 0 || this.subtitle.length > 0) {
        GroupTitle({ title: this.title, subtitle: this.subtitle, icon: this.icon })
      }
      Column() {
        this.content()
      }
      .width('100%')
      .alignItems(HorizontalAlign.Start)
      .backgroundColor(theme.c.surface)
      .borderRadius(RADIUS_LARGE)
      .clip(true)
    }
    .width('100%')
    .transition(theme.appear())
  }
}

/** Text, fields and buttons in a card. */
@ComponentV2
export struct Cell {
  @Param top: number = PAD;
  @Param bottom: number = PAD;
  @Param gap: number = GAP;
  @BuilderParam content: () => void = nothing;

  build() {
    Column({ space: this.gap }) {
      this.content()
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding({ left: PAD, right: PAD, top: this.top, bottom: this.bottom })
  }
}

/** The line between two rows: it does not reach the card's edges. */
@ComponentV2
export struct Rule {
  @Param left: number = PAD;

  build() {
    Row() {
      Row().layoutWeight(1).height(1).backgroundColor(theme.c.border)
    }.width('100%').padding({ left: this.left, right: PAD })
  }
}

// ---------------------------------------------------------------- rows

@ComponentV2
export struct Hint {
  @Param text: string = '';
  @Param color: string = '';

  build() {
    if (this.text.length > 0) {
      Text(this.text).fontSize(12).fontColor(this.color.length > 0 ? this.color : theme.c.muted)
    }
  }
}

@ComponentV2
export struct Tag {
  @Param text: string = '';
  @Param front: string = '';
  @Param back: string = '';

  build() {
    Text(this.text).fontSize(11).fontColor(this.front).backgroundColor(this.back)
      .borderRadius(9).padding({ left: 7, right: 7, top: 2, bottom: 2 })
  }
}

/** On or off. It is only looked at: the row it stands in is what gets tapped. */
@ComponentV2
struct Switch {
  @Param on: boolean = false;

  build() {
    Row() {
      Row().width(20).height(20).borderRadius(10)
        .backgroundColor(this.on ? theme.c.accentText : '#FFFFFF')
        .translate({ x: this.on ? 20 : 0 })
        .animation(theme.own(240))
    }
    .width(46)
    .height(26)
    .padding({ left: 3 })
    .borderRadius(13)
    .backgroundColor(this.on ? theme.c.accent : theme.c.borderStrong)
    .animation(theme.own(240))
  }
}

/** A setting to turn on or off: a tap anywhere in the row does it. */
@ComponentV2
export struct SwitchRow {
  @Param label: string = '';
  @Param hint: string = '';
  @Param value: boolean = false;
  @Event change: (on: boolean) => void = () => {};

  build() {
    Row({ space: PAD }) {
      Column({ space: 2 }) {
        Text(this.label).fontSize(15).fontColor(theme.c.text)
        if (this.hint.length > 0) {
          Hint({ text: this.hint })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)

      Switch({ on: this.value })
    }
    .width('100%')
    .constraintSize({ minHeight: 52 })
    .padding({ left: PAD, right: PAD, top: ROW, bottom: ROW })
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .accessibilityGroup(true)
    .accessibilityText(spoken([this.label, this.hint], this.value ? '已开启' : '已关闭'))
    .attributeModifier(new Role('switch', this.value))
    .onClick(() => this.change(!this.value))
  }
}

/** The option rows of a card (or dialog): they light up when pressed, so they keep off its edges. */
@ComponentV2
export struct Options {
  @BuilderParam content: () => void = nothing;

  build() {
    Column({ space: 2 }) {
      this.content()
    }.width('100%').padding(6)
  }
}

/** One of several things to choose, in a row of its own: a picture, the name, a tick on the chosen one.
 * Where several can be chosen a circle: ticked, or with its number where the order counts. */
@ComponentV2
export struct OptionRow {
  @Param title: string = '';
  @Param hint: string = '';
  @Param tag: string = '';
  @Param current: boolean = false;
  @Param multi: boolean = false;
  @Param order: number = 0;
  /** An address: it does not wrap. */
  @Param oneLine: boolean = false;
  @Event press: () => void = () => {};
  @BuilderParam picture: () => void = nothing;
  @Local down: boolean = false;

  build() {
    Row({ space: 14 }) {
      this.picture()
      Column({ space: 2 }) {
        Flex({ alignItems: ItemAlign.Center }) {
          Text(this.title).fontSize(15).fontWeight(this.current ? 600 : 400).fontColor(theme.c.text)
          if (this.tag.length > 0) {
            Tag({ text: this.tag, front: theme.c.accent, back: theme.c.accentSoft }).margin({ left: 8 }).flexShrink(0)
          }
        }
        if (this.hint.length > 0) {
          Text(this.hint).fontSize(12).fontColor(theme.c.muted).maxLines(this.oneLine ? 1 : 6)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)

      Stack() {
        if (this.multi) {
          Column().width(22).height(22)
            .backgroundColor(this.current ? theme.c.accent : CLEAR)
            .border({ width: 1.5, color: this.current ? theme.c.accent : theme.c.borderStrong, radius: 11 })
            .animation(theme.own(140))
        }
        if (this.multi && this.order > 0) {
          Text(this.order.toString()).fontSize(12).fontWeight(600).fontColor(theme.c.accentText)
        } else {
          SymbolGlyph($r('sys.symbol.checkmark')).fontSize(this.multi ? 13 : 18)
            .fontColor([this.multi ? theme.c.accentText : theme.c.accent])
            .opacity(this.current ? 1 : 0)
            .animation(theme.own(240))
        }
      }.width(22).height(22)
    }
    .width('100%')
    .constraintSize({ minHeight: this.hint.length > 0 ? 56 : 48 })
    .padding({ left: PAD - 6, right: PAD - 6, top: 8, bottom: 8 })
    .borderRadius(RADIUS)
    .backgroundColor(this.down ? theme.c.surfaceAlt : CLEAR)
    .animation(theme.own(140))
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .accessibilityGroup(true)
    .accessibilityText(spoken([this.title, this.tag, this.order > 0 ? '第 ' + this.order + ' 个查询' : '', this.hint],
      this.current ? '已选中' : '未选中'))
    .attributeModifier(new Role(this.multi ? 'many' : 'one', this.current))
    .onTouch((e: TouchEvent) => {
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down;
      }
    })
    .onClick(() => this.press())
  }
}

/** A line of a menu: a title, what is chosen, and where it leads. `current`: its page is open beside it. */
@ComponentV2
export struct MenuLine {
  @Param title: string = '';
  @Param text: string = '';
  @Param icon: Resource | undefined = undefined;
  @Param alert: boolean = false;
  @Param current: boolean = false;
  @Event press: () => void = () => {};
  @Local down: boolean = false;

  build() {
    Row({ space: 14 }) {
      if (this.icon !== undefined) {
        SymbolGlyph(this.icon).fontSize(20).fontColor([this.current ? theme.c.accent : theme.c.muted])
      }
      Column({ space: 2 }) {
        Text(this.title).fontSize(15).fontWeight(this.current ? 600 : 400).fontColor(theme.c.text)
        if (this.text.length > 0) {
          Text(this.text).fontSize(12).fontColor(theme.c.muted).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)

      Row({ space: 8 }) {
        if (this.alert) {
          Circle({ width: 7, height: 7 }).fill(theme.c.danger).accessibilityText('需要设置')
        }
        SymbolGlyph($r('sys.symbol.chevron_right')).fontSize(16).fontColor([theme.c.faint])
      }
    }
    .width('100%')
    .constraintSize({ minHeight: 60 })
    .padding({ left: PAD, right: ROW, top: 10, bottom: 10 })
    .backgroundColor(this.down ? theme.c.surfaceAlt : this.current ? theme.c.accentSoft : CLEAR)
    .animation(theme.own(140))
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .onTouch((e: TouchEvent) => {
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down;
      }
    })
    .onClick(() => this.press())
  }
}

// ---------------------------------------------------------------- controls

/** kind: primary | secondary | danger | warning | ghost */
@ComponentV2
export struct Btn {
  @Param text: string = '';
  @Param kind: string = 'secondary';
  @Param on: boolean = true;
  @Param full: boolean = false;
  /** On the page, not on a card. */
  @Param bare: boolean = false;
  @Event press: () => void = () => {};
  @Local down: boolean = false;

  private back(): string {
    switch (this.kind) {
      case 'primary': // dimmed, the accent would swallow the words on it
        return !this.on ? (this.bare ? theme.onPage : theme.c.fill) : this.down ? theme.c.accentPressed : theme.c.accent;
      case 'danger':
        return theme.c.dangerSoft;
      case 'warning':
        return theme.c.warningSoft;
      case 'ghost':
        return this.down ? theme.c.fill : CLEAR;
      default:
        return glass.on ? clearGround(this.down) : this.down ? theme.c.borderStrong : this.bare ? theme.onPage : theme.c.fill;
    }
  }

  private front(): string {
    switch (this.kind) {
      case 'primary':
        return this.on ? theme.c.accentText : theme.c.text;
      case 'danger':
        return theme.c.danger;
      case 'warning':
        return theme.c.warning;
      default:
        return theme.c.text;
    }
  }

  build() {
    Button({ type: ButtonType.Normal, stateEffect: false }) {
      Text(this.text).fontSize(14).fontColor(this.front()).maxLines(1)
        .fontWeight(this.kind === 'primary' ? 600 : 400)
        .padding({ left: 16, right: 16 })
    }
    .height(44)
    .width(this.full ? '100%' : 'auto')
    .borderRadius(22)
    .attributeModifier(new Pressable(this.back(), this.kind === 'ghost' || !this.on))
    .enabled(this.on) // the system itself dims a disabled button, to 40 %
    .scale({ x: this.down ? this.swell() : 1, y: this.down ? this.swell() : 1 })
    .animation(theme.own(140))
    .onTouch((e: TouchEvent) => {
      if (e.type !== TouchType.Move) {
        this.down = e.type === TouchType.Down;
      }
    })
    .onClick(() => this.press())
  }

  /** Glass swells under the finger (the system's does so by itself), a solid button goes down. */
  private swell(): number {
    return !glass.on || this.kind === 'ghost' ? 0.97 : glass.native ? 1 : 1.03;
  }
}

/** A small pill among others: a model's name, what to do with a line. It is tapped in 44 vp. */
@ComponentV2
export struct Chip {
  @Param text: string = '';
  @Param chosen: boolean = false;
  @Event press: () => void = () => {};

  build() {
    Row() {
      Text(this.text).fontSize(13).fontWeight(this.chosen ? 600 : 400)
        .fontColor(this.chosen ? theme.c.accentText : theme.c.text)
        .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .height(36)
    .padding({ left: 14, right: 14 })
    .borderRadius(18)
    .backgroundColor(this.chosen ? theme.c.accent : theme.c.fill)
    .animation(theme.own(140))
    .responseRegion({ x: 0, y: -4, width: '100%', height: 44 })
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .onClick(() => this.press())
  }
}

/** A pill with one highlight, which slides to the picked segment. */
@ComponentV2
export struct Segmented {
  @Param options: Option[] = [];
  @Param value: string = '';
  /** On the page, not on a card. */
  @Param bare: boolean = false;
  @Event pick: (value: string) => void = () => {};
  @Local room: number = 0;

  private at(): number {
    return this.options.findIndex((o: Option) => o.value === this.value);
  }

  build() {
    Stack({ alignContent: Alignment.Start }) {
      if (this.room > 0 && this.at() >= 0) {
        Column()
          .width(this.room / this.options.length)
          .height(38)
          .borderRadius(19)
          .backgroundColor(theme.c.accent)
          .translate({ x: this.at() * this.room / this.options.length })
          .animation(theme.own(240))
      }
      Row() {
        Repeat<Option>(this.options).each((o: RepeatItem<Option>) => {
          Row() {
            Text(o.item.label).fontSize(13).minFontSize(10).maxFontSize(13).maxLines(1)
              .fontColor(o.item.value === this.value ? theme.c.accentText : theme.c.text)
              .fontWeight(o.item.value === this.value ? 600 : 400)
              .animation(theme.own(240))
          }
          .layoutWeight(1)
          .height(44)
          .padding({ left: 4, right: 4 })
          .borderRadius(19)
          .justifyContent(FlexAlign.Center)
          .focusable(true)
          .accessibilityGroup(true)
          .accessibilityText(spoken([o.item.label], o.item.value === this.value ? '已选中' : '未选中'))
          .attributeModifier(new Role('one', o.item.value === this.value))
          .onClick(() => this.pick(o.item.value))
        }).key((o: Option) => o.value)
      }
      .width('100%')
      .onAreaChange((_: Area, now: Area) => {
        this.room = Number(now.width);
      })
    }
    .width('100%')
    .height(44)
    .padding({ left: 3, right: 3 })
    .borderRadius(22)
    .backgroundColor(this.bare ? theme.onPage : theme.c.fill)
  }
}

/** One line of text to type, with its label above and a hint below. */
@ComponentV2
export struct Input {
  @Param label: string = '';
  @Param value: string = '';
  @Param hint: string = '';
  @Param bad: boolean = false;
  @Param secret: boolean = false;
  @Param kind: InputType = InputType.Normal;
  @Param example: string = '';
  @Event change: (value: string) => void = () => {};
  @Local typing: boolean = false;

  build() {
    Column({ space: 8 }) {
      if (this.label.length > 0) {
        Text(this.label).fontSize(15).fontColor(this.bad ? theme.c.danger : theme.c.text)
      }
      TextInput({ text: this.value, placeholder: this.example })
        .type(this.secret ? InputType.Password : this.kind)
        .height(44)
        .fontSize(14)
        .fontColor(theme.c.text)
        .placeholderColor(theme.c.faint)
        .placeholderFont({ size: 14 })
        .caretColor(theme.c.accent)
        .backgroundColor(theme.c.surface)
        .border({
          width: 1, color: this.bad ? theme.c.danger : this.typing ? theme.c.accent : theme.c.border, radius: RADIUS
        })
        .onFocus(() => {
          this.typing = true;
        })
        .onBlur(() => {
          this.typing = false;
        })
        .onChange((v: string) => {
          if (v !== this.value) {
            this.change(v);
          }
        })
      if (this.hint.length > 0) {
        Hint({ text: this.hint, color: this.bad ? theme.c.danger : '' })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

// ---------------------------------------------------------------- the run's panels

@ComponentV2
export struct Pill {
  @Param kind: string = 'idle';
  @Param text: string = '';
  /** The dot of a running task breathes: 1 to 0.25 and back in 1.4 s, by a clock and only while the
   * window is in view: no endless animation. */
  @Param breathes: boolean = false;
  @Local dot: number = 1;
  private turn: number = 0;
  private timer: number = -1;

  aboutToAppear(): void {
    this.pulse();
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
  }

  @Computed
  get pulsing(): boolean {
    return this.breathes && prefs.motion && run.foreground;
  }

  @Monitor('pulsing')
  pulse(): void {
    clearInterval(this.timer);
    this.turn = 0;
    this.dot = 1;
    if (this.pulsing) {
      this.timer = setInterval(() => {
        this.turn += 80 / 1400 * 2 * Math.PI;
        this.dot = 0.625 + 0.375 * Math.cos(this.turn);
      }, 80);
    }
  }

  private front(): string {
    return this.kind === 'running' ? theme.c.success : this.kind === 'paused' ? theme.c.accent :
      this.kind === 'error' ? theme.c.danger : theme.c.muted;
  }

  private back(): string {
    return this.kind === 'running' ? theme.c.successSoft : this.kind === 'paused' ? theme.c.accentSoft :
      this.kind === 'error' ? theme.c.dangerSoft : theme.onPage;
  }

  build() {
    Row({ space: 7 }) {
      Circle({ width: 8, height: 8 }).fill(this.front()).opacity(this.dot)
      Text(this.text).fontSize(13).fontWeight(FontWeight.Medium).fontColor(this.front())
    }
    .height(30)
    .padding({ left: 12, right: 12 })
    .borderRadius(15)
    .backgroundColor(this.back())
    .animation(theme.own(240))
  }
}

/** A number or a name with its label. It lights up for a moment when its value changes (not the clock,
 * which does so every second), and a `count` rolls to its new number. */
@ComponentV2
export struct Tile {
  @Param label: string = '';
  @Param icon: Resource = $r('sys.symbol.circle');
  @Param value: string = '';
  @Param count: number = -1;
  @Param flashes: boolean = true;
  @Param after: number = 0;
  @Local rolled: number = 0;
  @Local lit: boolean = false;
  private rolling: number = -1;
  private light: number = -1;

  aboutToAppear(): void {
    this.rolled = this.count;
  }

  aboutToDisappear(): void {
    clearInterval(this.rolling);
    clearTimeout(this.light);
  }

  @Monitor('count')
  roll(): void {
    clearInterval(this.rolling);
    const from = this.rolled;
    const began = Date.now();
    if (!prefs.motion) {
      this.rolled = this.count;
      return;
    }
    this.rolling = setInterval(() => {
      const t = Math.min(1, (Date.now() - began) / 600);
      this.rolled = Math.round(from + (this.count - from) * EASE.interpolate(t));
      if (t >= 1) {
        clearInterval(this.rolling);
      }
    }, 16);
    this.flash();
  }

  @Monitor('value')
  flash(): void {
    if (!this.flashes || !prefs.motion || this.shown().length === 0) {
      return;
    }
    this.lit = true;
    clearTimeout(this.light);
    this.light = setTimeout(() => {
      this.lit = false;
    }, 120);
  }

  private shown(): string {
    return this.count >= 0 ? this.rolled.toString() : this.value;
  }

  build() {
    Column({ space: 6 }) {
      Row({ space: 6 }) {
        SymbolGlyph(this.icon).fontSize(14).fontColor([theme.c.accent])
        Text(this.label).fontSize(12).fontColor(theme.c.muted)
      }
      Text(this.shown().length > 0 ? this.shown() : '—').fontSize(16).fontWeight(600)
        .fontColor(this.shown().length > 0 ? theme.c.text : theme.c.faint)
        .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
    .padding(14)
    .borderRadius(RADIUS_LARGE)
    .backgroundColor(this.lit ? theme.c.accentSoft : theme.c.surface)
    .animation(theme.own(this.lit ? 120 : 520))
    .transition(theme.appear(this.after))
  }
}

@ComponentV2
export struct Bar {
  @Param percent: number = 0;
  @Param color: string = theme.c.accent;
  /** On the page, not on a card. */
  @Param bare: boolean = false;

  build() {
    Row() {
      Row()
        .width(Math.max(0, Math.min(100, this.percent)) + '%')
        .height(6)
        .borderRadius(3)
        .backgroundColor(this.color)
        .animation(theme.own(380))
    }
    .width('100%')
    .height(6)
    .borderRadius(3)
    .clip(true)
    .backgroundColor(this.bare ? theme.onPage : theme.c.fill)
  }
}

/** A reminder to act on. */
@ComponentV2
export struct Banner {
  @Param text: string = '';
  @Param warn: boolean = true;
  @Event press: () => void = () => {};

  build() {
    Row() {
      Text(this.text).fontSize(12).lineHeight(18).fontColor(this.warn ? theme.c.warning : theme.c.accent)
    }
    .width('100%')
    .constraintSize({ minHeight: 44 })
    .padding({ left: PAD, right: PAD, top: 11, bottom: 11 })
    .borderRadius(RADIUS_LARGE)
    .backgroundColor(this.warn ? theme.c.warningSoft : theme.c.accentSoft)
    .transition(TransitionEffect.OPACITY.animation(theme.motion(240)))
    .focusable(true)
    .onClick(() => this.press())
  }
}

@ComponentV2
export struct Empty {
  @Param text: string = '';

  build() {
    Column() {
      Text(this.text).fontSize(13).fontColor(theme.c.faint).textAlign(TextAlign.Center)
    }
    .width('100%')
    .constraintSize({ minHeight: 140 })
    .justifyContent(FlexAlign.Center)
    .padding(PAD)
    .borderRadius(RADIUS_LARGE)
    .backgroundColor(theme.c.surface)
  }
}

// ---------------------------------------------------------------- dialogs

/** A dialog in the page: a dimmed layer with a card; the buttons are part of the content. */
@ComponentV2
export struct Modal {
  @Param title: string = '';
  @BuilderParam content: () => void = nothing;

  build() {
    Column() {
      Column() {
        Pane() {
          Column({ space: 14 }) {
            Text(this.title).fontSize(18).fontWeight(600).fontColor(theme.c.text).width('100%')
            this.content()
          }
          .width('100%')
          .alignItems(HorizontalAlign.Start)
          .padding(RADIUS_DIALOG)
        }
      }
      .width('100%')
      .constraintSize({ maxWidth: 460, maxHeight: '86%' })
      .transition(TransitionEffect.scale({ x: 0.96, y: 0.96 }).animation(theme.motion(240)))
      .onClick(() => {}) // a click on the card does not reach the layer behind it
    }
    .width('100%')
    .height('100%')
    .padding(20)
    .justifyContent(FlexAlign.Center)
    .backgroundColor(theme.dark ? '#73000000' : '#1F000000') // a light page turns grey soon
    .expandSafeArea([SafeAreaType.SYSTEM], [SafeAreaEdge.TOP, SafeAreaEdge.BOTTOM])
    .transition(TransitionEffect.OPACITY.animation(theme.motion(240)))
    .onClick(() => {})
  }
}

/** The buttons of a dialog, on the right. */
@ComponentV2
export struct Buttons {
  @Param yes: string = '';
  @Param no: string = '取消';
  @Param kind: string = 'primary';
  @Param on: boolean = true;
  @Event confirm: () => void = () => {};
  @Event cancel: () => void = () => {};

  build() {
    Row({ space: 8 }) {
      if (this.no.length > 0) {
        Btn({ text: this.no, press: () => this.cancel() })
      }
      Btn({ text: this.yes, kind: this.kind, on: this.on, press: () => this.confirm() })
    }.width('100%').justifyContent(FlexAlign.End)
  }
}
