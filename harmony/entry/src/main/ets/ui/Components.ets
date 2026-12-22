import { GAP, RADIUS, RADIUS_LARGE, theme } from './Theme';
import { Option } from '../core/Types';

/** What a card or dialog shows when nothing is given. */
@Builder
function nothing() {
}

/** A white card with a title, as in the other apps. */
@ComponentV2
export struct Card {
  @Param title: string = '';
  @Param subtitle: string = '';
  @Param inner: number = 14;
  @BuilderParam content: () => void = nothing;

  build() {
    Column({ space: 10 }) {
      if (this.title.length > 0) {
        Column({ space: 1 }) {
          Text(this.title).fontSize(16).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
            .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
          if (this.subtitle.length > 0) {
            Text(this.subtitle).fontSize(12).fontColor(theme.c.muted)
          }
        }.width('100%').alignItems(HorizontalAlign.Start)
      }
      this.content()
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding(this.inner)
    .backgroundColor(theme.c.surface)
    .borderRadius(RADIUS_LARGE)
    .border({ width: 1, color: theme.c.border, radius: RADIUS_LARGE })
  }
}

/** kind: primary | secondary | danger | warning | ghost */
@ComponentV2
export struct Btn {
  @Param text: string = '';
  @Param kind: string = 'secondary';
  @Param on: boolean = true;
  @Param full: boolean = false;
  @Event press: () => void = () => {};

  private back(): string {
    switch (this.kind) {
      case 'primary':
        return theme.c.accent;
      case 'danger':
        return theme.c.dangerSoft;
      case 'warning':
        return theme.c.warningSoft;
      case 'ghost':
        return '#00000000';
      default:
        return theme.c.surface;
    }
  }

  private front(): string {
    if (!this.on) {
      return theme.c.faint;
    }
    switch (this.kind) {
      case 'primary':
        return theme.c.accentText;
      case 'danger':
        return theme.c.danger;
      case 'warning':
        return theme.c.warning;
      default:
        return theme.c.text;
    }
  }

  build() {
    Button({ type: ButtonType.Normal, stateEffect: true }) {
      Text(this.text).fontSize(14).fontColor(this.front()).maxLines(1)
        .fontWeight(this.kind === 'primary' ? FontWeight.Medium : FontWeight.Regular)
        .padding({ left: 14, right: 14 })
    }
    .height(42)
    .width(this.full ? '100%' : 'auto')
    .borderRadius(RADIUS)
    .border({ width: this.kind === 'secondary' ? 1 : 0, color: theme.c.border, radius: RADIUS })
    .backgroundColor(this.back())
    .opacity(this.on ? 1 : 0.55)
    .enabled(this.on)
    .animation(theme.motion(140))
    .onClick(() => this.press())
  }
}

@ComponentV2
export struct Pill {
  @Param kind: string = 'idle';
  @Param text: string = '';

  private front(): string {
    return this.kind === 'running' ? theme.c.success : this.kind === 'paused' ? theme.c.accent :
      this.kind === 'error' ? theme.c.danger : theme.c.muted;
  }

  private back(): string {
    return this.kind === 'running' ? theme.c.successSoft : this.kind === 'paused' ? theme.c.accentSoft :
      this.kind === 'error' ? theme.c.dangerSoft : theme.c.surfaceAlt;
  }

  build() {
    Row({ space: 7 }) {
      Circle({ width: 8, height: 8 }).fill(this.front())
      Text(this.text).fontSize(13).fontWeight(FontWeight.Medium).fontColor(this.front())
    }
    .height(30)
    .padding({ left: 12, right: 12 })
    .borderRadius(15)
    .backgroundColor(this.back())
    .animation(theme.motion(240))
  }
}

@ComponentV2
export struct Tag {
  @Param text: string = '';
  @Param front: string = '';
  @Param back: string = '';

  build() {
    Text(this.text).fontSize(11).fontColor(this.front).backgroundColor(this.back)
      .borderRadius(4).padding({ left: 6, right: 6, top: 2, bottom: 2 })
  }
}

@ComponentV2
export struct Tile {
  @Param label: string = '';
  @Param value: string = '';

  build() {
    Column({ space: 6 }) {
      Text(this.label).fontSize(12).fontColor(theme.c.muted)
      Text(this.value.length > 0 ? this.value : '—').fontSize(16).fontWeight(FontWeight.Medium)
        .fontColor(this.value.length > 0 ? theme.c.text : theme.c.faint)
        .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
    }
    .alignItems(HorizontalAlign.Start)
    .layoutWeight(1)
    .padding(12)
    .backgroundColor(theme.c.surface)
    .border({ width: 1, color: theme.c.border, radius: RADIUS_LARGE })
  }
}

@ComponentV2
export struct Segmented {
  @Param options: Option[] = [];
  @Param value: string = '';
  @Event pick: (value: string) => void = () => {};

  build() {
    Row({ space: 2 }) {
      Repeat<Option>(this.options).each((o: RepeatItem<Option>) => {
        Button({ type: ButtonType.Normal, stateEffect: true }) {
          Text(o.item.label).fontSize(13).maxLines(1)
            .fontColor(o.item.value === this.value ? theme.c.text : theme.c.muted)
            .fontWeight(o.item.value === this.value ? FontWeight.Medium : FontWeight.Regular)
        }
        .layoutWeight(1)
        .height(34)
        .borderRadius(RADIUS - 2)
        .backgroundColor(o.item.value === this.value ? theme.c.surface : '#00000000')
        .border({
          width: 1, radius: RADIUS - 2,
          color: o.item.value === this.value ? theme.c.border : '#00000000'
        })
        .animation(theme.motion(240))
        .accessibilityText(o.item.label)
        .onClick(() => this.pick(o.item.value))
      }).key((o: Option) => o.value)
    }
    .width('100%')
    .padding(3)
    .borderRadius(RADIUS)
    .backgroundColor(theme.c.sunken)
  }
}

@ComponentV2
export struct Bar {
  @Param percent: number = 0;
  @Param color: string = theme.c.accent;

  build() {
    Progress({ value: Math.max(0, Math.min(100, this.percent)), total: 100, type: ProgressType.Linear })
      .color(this.color)
      .backgroundColor(theme.c.sunken)
      .style({ strokeWidth: 6, enableSmoothEffect: true })
      .width('100%')
  }
}

/** A reminder to act on. */
@ComponentV2
export struct Banner {
  @Param text: string = '';
  @Param warn: boolean = true;
  @Event press: () => void = () => {};

  build() {
    Text(this.text)
      .width('100%')
      .fontSize(12)
      .lineHeight(18)
      .fontColor(this.warn ? theme.c.warning : theme.c.accent)
      .padding({ left: 14, right: 14, top: 10, bottom: 10 })
      .backgroundColor(this.warn ? theme.c.warningSoft : theme.c.accentSoft)
      .border({ width: 1, color: this.warn ? theme.c.warning : theme.c.accent, radius: RADIUS_LARGE })
      .onClick(() => this.press())
  }
}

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
export struct SwitchRow {
  @Param label: string = '';
  @Param hint: string = '';
  @Param value: boolean = false;
  @Event change: (on: boolean) => void = () => {};

  build() {
    Row({ space: GAP }) {
      Column({ space: 2 }) {
        Text(this.label).fontSize(14).fontColor(theme.c.text)
        Hint({ text: this.hint })
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)

      Toggle({ type: ToggleType.Switch, isOn: this.value })
        .selectedColor(theme.c.accent)
        .switchPointColor(this.value ? theme.c.accentText : theme.c.muted)
        .accessibilityText(this.label)
        .onChange((on: boolean) => {
          if (on !== this.value) {
            this.change(on);
          }
        })
    }.width('100%')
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
    .padding(16)
    .backgroundColor(theme.c.surface)
    .border({ width: 1, color: theme.c.border, radius: RADIUS_LARGE })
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

  build() {
    Column({ space: 4 }) {
      Text(this.label).fontSize(12).fontColor(this.bad ? theme.c.danger : theme.c.muted)
      TextInput({ text: this.value, placeholder: this.example })
        .type(this.secret ? InputType.Password : this.kind)
        .height(44)
        .fontSize(14)
        .fontColor(theme.c.text)
        .placeholderColor(theme.c.faint)
        .caretColor(theme.c.accent)
        .backgroundColor(theme.c.surface)
        .border({ width: 1, color: this.bad ? theme.c.danger : theme.c.border, radius: RADIUS })
        .onChange((v: string) => {
          if (v !== this.value) {
            this.change(v);
          }
        })
      Hint({ text: this.hint, color: this.bad ? theme.c.danger : '' })
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

/** A dialog in the page: a dimmed layer with a card; the buttons are part of the content. */
@ComponentV2
export struct Modal {
  @Param title: string = '';
  @BuilderParam content: () => void = nothing;

  build() {
    Column() {
      Column({ space: GAP }) {
        Text(this.title).fontSize(18).fontWeight(FontWeight.Medium).fontColor(theme.c.text).width('100%')
        this.content()
      }
      .width('100%')
      .constraintSize({ maxWidth: 460, maxHeight: '86%' })
      .padding(20)
      .backgroundColor(theme.c.surface)
      .borderRadius(RADIUS_LARGE)
      .onClick(() => {}) // a click on the card does not reach the layer behind it
    }
    .width('100%')
    .height('100%')
    .padding(20)
    .justifyContent(FlexAlign.Center)
    .backgroundColor('#73000000')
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
        Btn({ text: this.no, kind: 'ghost', press: () => this.cancel() })
      }
      Btn({ text: this.yes, kind: this.kind, on: this.on, press: () => this.confirm() })
    }.width('100%').justifyContent(FlexAlign.End)
  }
}
