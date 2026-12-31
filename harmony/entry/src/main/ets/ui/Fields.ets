import { LengthMetrics } from '@kit.ArkUI';
import { CARDS, PAD, RADIUS, theme } from './Theme';
import { Btn, Card, Cell, Chip, Hint, Input, OptionRow, Options, Role, ROW, Rule, Segmented, spoken, SwitchRow, Tag } from './Components';
import { iconOf, nav } from './Nav';
import { core } from '../core/Core';
import { settings } from '../core/Settings';
import { Backup, Field, ModelList, Models, Option } from '../core/Types';

const BLANK: Field = { id: '', type: '', label: '', hint: '', value: '' };
const APART: FlexSpaceOptions = { main: LengthMetrics.vp(8), cross: LengthMetrics.vp(8) };

export function fieldKey(f: Field): string {
  return f.id + '/' + f.type + '/' + f.label;
}

/** The rows of a card, a line between them. */
@ComponentV2
export struct Fields {
  @Param fields: Field[] = [];
  /** Something stands above them in the card. */
  @Param follows: boolean = false;

  private live(f: Field): Field {
    return this.fields.find((x: Field) => fieldKey(x) === fieldKey(f)) ?? f;
  }

  private first(f: Field): boolean {
    return !this.follows && this.fields.length > 0 && fieldKey(this.fields[0]) === fieldKey(f);
  }

  build() {
    Column() {
      Repeat<Field>(this.fields).each((f: RepeatItem<Field>) => {
        Column() {
          if (!this.first(f.item)) {
            Rule()
          }
          FieldView({ f: this.live(f.item) })
        }.width('100%')
        .transition(TransitionEffect.asymmetric(TransitionEffect.OPACITY.animation(theme.motion(240)), TransitionEffect.IDENTITY))
      }).key((f: Field) => fieldKey(f))
    }.width('100%')
  }
}

/** The fields between two headings. */
interface Part {
  title: string;
  fields: Field[];
}

/** A heading starts a new card and is its title. */
function parts(fields: Field[]): Part[] {
  const all: Part[] = [];
  fields.forEach((f: Field) => {
    if (f.type === 'heading') {
      all.push({ title: f.label, fields: [] });
      return;
    }
    if (all.length === 0) {
      all.push({ title: '', fields: [] });
    }
    all[all.length - 1].fields.push(f);
  });
  return all.filter((p: Part) => p.fields.length > 0);
}

/** The cards of one group of settings; the "more" fields only while they are unfolded. */
@ComponentV2
export struct GroupCard {
  @Param group: string = '';
  /** Not right below a page header with the same words. */
  @Param titled: boolean = true;

  @Computed
  get cards(): Part[] {
    return parts((settings.group(this.group)?.fields ?? []).filter((f: Field) => f.more !== true || settings.moreOpen));
  }

  private live(p: Part): Part {
    return this.cards.find((x: Part) => x.title === p.title) ?? p;
  }

  private named(p: Part): boolean {
    return p.title.length > 0;
  }

  build() {
    Column({ space: CARDS }) {
      Repeat<Part>(this.cards).each((p: RepeatItem<Part>) => {
        Card({
          title: this.named(p.item) ? p.item.title : this.titled ? settings.group(this.group)?.title ?? '' : '',
          subtitle: this.named(p.item) ? '' : settings.group(this.group)?.subtitle ?? '',
          icon: this.named(p.item) || !this.titled ? undefined : iconOf(this.group)
        }) {
          Fields({ fields: this.live(p.item).fields })
        }
      }).key((p: Part) => p.title)
    }.width('100%')
  }
}

@ComponentV2
struct FieldView {
  @Param f: Field = BLANK;

  private wrong(): boolean {
    const n = Number(this.f.value);
    return this.f.value.trim().length === 0 || isNaN(n) || (this.f.min !== undefined && n < this.f.min) ||
      (this.f.max !== undefined && n > this.f.max);
  }

  private percent(): number {
    const n = Number(this.f.value);
    return isNaN(n) ? 0 : Math.round(n * 100);
  }

  build() {
    Column() {
      if (this.f.type === 'switch') {
        SwitchRow({
          label: this.f.label, hint: this.f.hint, value: this.f.value.toLowerCase() === 'true',
          change: (on: boolean) => settings.set(this.f.id, on ? 'true' : 'false')
        })
      } else if (this.f.type === 'percent') {
        Cell({ top: ROW, bottom: ROW, gap: 0 }) {
          Row() {
            Text(this.f.label).fontSize(15).fontColor(theme.c.text).layoutWeight(1)
            Text(this.percent() + '%').fontSize(15).fontWeight(600).fontColor(theme.c.accent)
          }.width('100%')

          Slider({ value: this.percent(), min: 0, max: 100, step: 5 })
            .height(44)
            .selectedColor(theme.c.accent)
            .trackColor(theme.c.fill)
            .blockColor(theme.c.accent)
            .accessibilityText(this.f.label)
            .onChange((v: number) => settings.set(this.f.id, (v / 100).toFixed(2)))
          if (this.f.hint.length > 0) {
            Hint({ text: this.f.hint })
          }
        }
      } else if (this.f.type === 'number') {
        Cell({ top: ROW, bottom: ROW }) {
          Input({
            label: this.f.label + (this.f.suffix ? '（' + this.f.suffix + '）' : ''), value: this.f.value, bad: this.wrong(),
            kind: (this.f.decimals ?? 0) > 0 ? InputType.NUMBER_DECIMAL : InputType.Number,
            hint: this.wrong() ? '范围 ' + this.f.min + ' – ' + this.f.max : this.f.hint,
            change: (v: string) => settings.set(this.f.id, v.trim())
          })
        }
      } else if (this.f.type === 'text' || this.f.type === 'secret') {
        Cell({ top: ROW, bottom: ROW }) {
          Input({
            label: this.f.label, value: this.f.value, hint: this.f.hint, secret: this.f.type === 'secret',
            change: (v: string) => settings.set(this.f.id, v)
          })
        }
      } else if (this.f.type === 'choice') {
        if (this.f.id === 'tiku.ai_mode') {
          Modes({ label: this.f.label, value: this.f.value })
        } else {
          Choice({ f: this.f })
        }
      } else if (this.f.type === 'providers') {
        Providers({ f: this.f })
      } else if (this.f.type === 'aiprovider') {
        ServiceRow({ label: this.f.label })
      } else if (this.f.type === 'model') {
        Cell({ top: ROW, bottom: ROW }) {
          ModelField({ label: this.f.label, value: this.f.value })
        }
      } else if (this.f.type === 'backupproviders') {
        Backups()
      } else if (this.f.type === 'more') {
        MoreRow({ label: this.f.label, hint: this.f.hint })
      } else if (this.f.type === 'aitest') {
        TestRow()
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

/** A few short choices share one line, more get a row each. */
@ComponentV2
struct Choice {
  @Param f: Field = BLANK;

  private few(): boolean {
    return (this.f.options ?? []).length <= 3;
  }

  build() {
    Column() {
      Cell({ top: ROW, bottom: this.few() ? ROW : 0, gap: this.few() ? 8 : 2 }) {
        Text(this.f.label).fontSize(15).fontColor(theme.c.text)
        if (this.few()) {
          Segmented({
            options: this.f.options ?? [], value: this.f.value, pick: (v: string) => settings.set(this.f.id, v)
          })
        }
        if (this.f.hint.length > 0) {
          Hint({ text: this.f.hint })
        }
      }
      if (!this.few()) {
        Options() {
          Repeat<Option>(this.f.options ?? []).each((o: RepeatItem<Option>) => {
            OptionRow({
              title: o.item.label, hint: o.item.hint ?? '', current: o.item.value === this.f.value,
              press: () => settings.set(this.f.id, o.item.value)
            })
          }).key((o: Option) => o.value)
        }
      }
    }.width('100%')
  }
}

interface Mode {
  key: string;
  name: string;
  tag: string;
  line: string;
  cost: number;
  price: string;
}

const MODES: Mode[] = [
  { key: 'economy', name: '经济', tag: '', line: '一次问 10 题，只要答案，最省', cost: 1, price: '费用 ×1' },
  { key: 'balanced', name: '均衡', tag: '推荐', line: '一次问 5 题，每题先写一句依据', cost: 2, price: '约 ×1.5' },
  { key: 'quality', name: '质量', tag: '', line: '一次问 3 题，写清依据并复核，最准', cost: 3, price: '约 ×2.2' }
];

/** 答题模式: how the AI is asked, a card each with its cost in dots. */
@ComponentV2
struct Modes {
  @Param label: string = '';
  @Param value: string = '';

  private on(m: Mode): boolean {
    return (this.value.length > 0 ? this.value : 'balanced') === m.key;
  }

  build() {
    Column() {
      Cell({ top: ROW, bottom: 0 }) {
        Text(this.label).fontSize(15).fontColor(theme.c.text)
      }
      Column({ space: 8 }) {
        ForEach(MODES, (m: Mode) => {
          Row({ space: 12 }) {
            Column({ space: 4 }) {
              Row({ space: 8 }) {
                Text(m.name).fontSize(15).fontWeight(600).fontColor(theme.c.text)
                if (m.tag.length > 0) {
                  Tag({ text: m.tag, front: theme.c.accent, back: theme.c.accentSoft })
                }
              }
              Text(m.line).fontSize(13).fontColor(theme.c.muted)
              Row({ space: 4 }) {
                ForEach([0, 1, 2], (i: number) => {
                  Circle().width(8).height(8).fill(i < m.cost ? theme.c.accent : theme.c.borderStrong)
                }, (i: number) => i.toString())
                Text(m.price).fontSize(12).fontColor(theme.c.muted)
              }
            }.layoutWeight(1).alignItems(HorizontalAlign.Start)
            Column().width(18).height(18)
              .border({ width: this.on(m) ? 5 : 1.5, color: this.on(m) ? theme.c.accent : theme.c.borderStrong, radius: 9 })
              .animation(theme.own(140))
          }
          .width('100%')
          .padding({ left: 14, right: 14, top: 12, bottom: 12 })
          .backgroundColor(theme.c.surfaceAlt)
          .border({ width: this.on(m) ? 2 : 1, color: this.on(m) ? theme.c.accent : theme.c.borderStrong, radius: RADIUS })
          .focusable(true)
          .hoverEffect(HoverEffect.Highlight)
          .accessibilityGroup(true)
          .accessibilityText(spoken([m.name, m.tag, m.line, m.price], this.on(m) ? '已选中' : '未选中'))
          .attributeModifier(new Role('one', this.on(m)))
          .onClick(() => settings.set('tiku.ai_mode', m.key))
        }, (m: Mode) => m.key)
      }.width('100%').padding({ left: PAD, right: PAD, top: ROW, bottom: ROW })
    }.width('100%')
  }
}

/** 答题方式: the mode, then the sources with their place in the order. */
@ComponentV2
struct Providers {
  @Param f: Field = BLANK;

  private modeHint(): string {
    return (this.f.modes ?? []).find((m: Option) => m.value === this.f.mode)?.hint ?? '';
  }

  private order(c: Option): number {
    return (this.f.choices ?? []).find((x: Option) => x.value === c.value)?.order ?? 0;
  }

  private some(): boolean {
    return (this.f.choices ?? []).length > 0;
  }

  build() {
    Column() {
      Cell({ top: ROW, bottom: this.some() ? 0 : ROW, gap: 8 }) {
        Text(this.f.label).fontSize(15).fontColor(theme.c.text)
        Segmented({
          options: this.f.modes ?? [], value: this.f.mode ?? 'none',
          pick: (v: string) => settings.set(this.f.id, core.call('answerMode', [this.f.value, v]))
        })
        if (this.modeHint().length > 0) {
          Hint({ text: this.modeHint() })
        }
      }
      if (this.some()) {
        Options() {
          Repeat<Option>(this.f.choices ?? []).each((o: RepeatItem<Option>) => {
            OptionRow({
              title: o.item.label, hint: o.item.hint ?? '', multi: true, order: this.order(o.item), current: this.order(o.item) > 0,
              press: () => settings.set(this.f.id, core.call('toggleProvider', [this.f.value, o.item.value]))
            })
          }).key((o: Option) => o.value)
        }
        Cell({ top: 0, bottom: ROW }) {
          Hint({ text: this.f.hint })
        }
      }
    }.width('100%')
  }
}

/** 模型服务商: the one in use; opens 选择服务商. */
@ComponentV2
struct ServiceRow {
  @Param label: string = '';

  build() {
    Cell({ top: ROW, bottom: ROW, gap: 8 }) {
      Text(this.label).fontSize(15).fontColor(theme.c.text)
      Row({ space: 8 }) {
        Column({ space: 2 }) {
          Text(settings.form.service.name.length > 0 ? settings.form.service.name :
            settings.form.service.endpoint.length > 0 ? '请重新选择' : '未选择')
            .fontSize(15).fontWeight(600).fontColor(theme.c.text)
          Text(settings.form.service.endpoint.length > 0 ? settings.form.service.endpoint : '国内、海外常用服务，或你自己的服务')
            .fontSize(12).fontColor(theme.c.muted).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Text('更换').fontSize(13).fontColor(theme.c.muted)
        SymbolGlyph($r('sys.symbol.chevron_right')).fontSize(14).fontColor([theme.c.muted])
      }
      .width('100%')
      .padding({ left: 14, right: 10, top: 10, bottom: 10 })
      .borderRadius(RADIUS)
      .backgroundColor(theme.c.fill)
      .focusable(true)
      .hoverEffect(HoverEffect.Highlight)
      .onClick(() => {
        nav.pickFor = 'primary';
        nav.open('services');
      })
      if ((settings.form.service.console ?? '').length > 0) {
        Chip({
          text: '获取 API Key ›', press: () => {
            core.open(settings.form.service.console ?? '');
          }
        })
      }
    }
  }
}

/** Type a model's name, or pick one the service lists (fetched by itself once address and key are there). */
/** The models of the service, several to choose: a name makes it the first choice, the mark behind it adds it
 * to those chosen or takes it away. */
@ComponentV2
struct ModelChoices {
  @Param names: string[] = [];

  @Computed
  get now(): ModelList {
    return settings.modelList();
  }

  private place(m: string): number {
    return this.now.models.indexOf(m) + 1;
  }

  private can(m: string): boolean {
    return this.place(m) > 0 ? this.now.models.length > 1 : !this.now.full;
  }

  private front(m: string): string {
    return this.place(m) === 1 ? theme.c.accentText : this.place(m) > 1 ? theme.c.accent : theme.c.text;
  }

  build() {
    Column({ space: 10 }) {
      Flex({ wrap: FlexWrap.Wrap, space: APART }) {
        Repeat<string>(this.names).each((m: RepeatItem<string>) => {
          Row() {
            Text((this.place(m.item) > 1 ? this.place(m.item) + ' · ' : '') + m.item).fontSize(13)
              .fontWeight(this.place(m.item) > 0 ? 600 : 400).fontColor(this.front(m.item))
              .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
              .height(36).padding({ left: 14 }).flexShrink(1)
              .onClick(() => settings.choose('pick', m.item))
            Row() {
              SymbolGlyph(this.place(m.item) > 0 ? $r('sys.symbol.xmark') : $r('sys.symbol.plus')).fontSize(16)
                .fontColor([this.front(m.item)]).opacity(this.can(m.item) ? 1 : 0.35)
            }
            .width(40).height(36).justifyContent(FlexAlign.Center).flexShrink(0)
            .enabled(this.can(m.item))
            .accessibilityGroup(true)
            .accessibilityText((this.place(m.item) > 0 ? '移除 ' : '添加 ') + m.item)
            .onClick(() => settings.choose('toggle', m.item))
          }
          .borderRadius(18)
          .backgroundColor(this.place(m.item) === 1 ? theme.c.accent : this.place(m.item) > 1 ? theme.c.accentSoft : theme.c.fill)
          .animation(theme.own(140))
        }).key((m: string) => m)
      }
      Hint({ text: this.now.note })
      if (this.now.canEnable) {
        Btn({ text: '启用多 AI 审题', kind: 'primary', press: () => settings.set('tiku.ai_review', 'true') })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
export struct ModelPicker {
  @Param label: string = '';
  @Param value: string = '';
  @Param endpoint: string = '';
  @Param apiKey: string = '';
  /** More than one can be chosen: the service of the run, not a backup. */
  @Param several: boolean = false;
  @Event change: (v: string) => void = () => {};
  @Local busy: boolean = false;
  @Local error: string = '';
  @Local hidden: number = 0;
  @Local models: string[] = [];
  private timer: number = -1;
  private asked: number = 0;

  aboutToAppear(): void {
    this.later();
  }

  aboutToDisappear(): void {
    clearTimeout(this.timer);
  }

  @Monitor('endpoint', 'apiKey')
  later(): void {
    clearTimeout(this.timer);
    this.asked += 1; // an answer for the old address is not wanted any more
    this.busy = false;
    this.models = [];
    this.error = '';
    if (this.endpoint.length > 0 && this.apiKey.trim().length > 0) {
      this.timer = setTimeout(() => {
        this.fetch();
      }, 900);
    }
  }

  private async fetch(): Promise<void> {
    this.busy = true;
    this.error = '';
    this.asked += 1;
    const mine = this.asked;
    const r = JSON.parse(await core.later('listModels', [this.endpoint, this.apiKey, settings.get('tiku.http_proxy')])) as Models;
    if (mine !== this.asked) {
      return;
    }
    this.busy = false;
    if (r.ok) {
      this.models = r.models ?? [];
      this.hidden = r.hidden ?? 0;
    } else {
      this.error = r.error ?? '';
    }
  }

  private text(): string {
    if (this.busy) {
      return '正在获取模型列表…';
    }
    if (this.error.length > 0) {
      return '获取模型列表失败：' + this.error;
    }
    if (this.models.length > 0) {
      return this.models.length + ' 个能答题的模型，点一个即可使用' +
        (this.hidden > 0 ? '（已隐藏 ' + this.hidden + ' 个向量、语音、绘图等模型）' : '');
    }
    return '填写模型名称；填好服务商和 API Key 后会列出可用的模型';
  }

  build() {
    Column({ space: 10 }) {
      Input({ label: this.label, value: this.value, hint: this.text(), change: (v: string) => this.change(v) })
      if (this.models.length > 0 && this.several) {
        ModelChoices({ names: this.models.slice(0, 80) })
      } else if (this.models.length > 0) {
        Flex({ wrap: FlexWrap.Wrap, space: APART }) {
          Repeat<string>(this.models.slice(0, 80)).each((m: RepeatItem<string>) => {
            Chip({ text: m.item, chosen: m.item === this.value, press: () => this.change(m.item) })
          }).key((m: string) => m)
        }
      }
      if (!this.busy && this.endpoint.length > 0) {
        Btn({
          text: '重新获取模型列表', press: () => {
            this.fetch();
          }
        })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
struct ModelField {
  @Param label: string = '';
  @Param value: string = '';

  build() {
    ModelPicker({
      label: this.label, value: this.value, endpoint: settings.get('tiku.endpoint'), apiKey: settings.get('tiku.key'), several: true,
      change: (v: string) => settings.set('tiku.model', v)
    })
  }
}

/** 备用服务商: tried in this order when the first choice fails. */
@ComponentV2
struct Backups {
  private edit(i: number): void {
    const b: Backup | undefined = i < 0 ? undefined : settings.form.backups[i];
    nav.backup = i;
    nav.backupEndpoint = b?.endpoint ?? '';
    nav.backupKey = b?.key ?? '';
    nav.backupModel = b?.model ?? '';
    nav.open('backup');
  }

  build() {
    Cell({ top: ROW, bottom: ROW, gap: 10 }) {
      Row({ space: PAD }) {
        Column({ space: 2 }) {
          Text('备用服务商').fontSize(15).fontColor(theme.c.text)
          Hint({ text: '上面的服务商出错（连不上、超时、Key 无效、额度不足）时按顺序换下一个' })
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Btn({ text: '添加', on: settings.form.canAddBackup, press: () => this.edit(-1) })
      }.width('100%')

      Repeat<Backup>(settings.form.backups).each((b: RepeatItem<Backup>) => {
        Column({ space: 10 }) {
          Row({ space: 10 }) {
            Tag({ text: (b.index + 2).toString(), front: theme.c.accent, back: theme.c.accentSoft })
            Column({ space: 1 }) {
              Text(b.item.name.length > 0 ? b.item.name : b.item.endpoint).fontSize(14).fontColor(theme.c.text)
                .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
              Hint({
                text: b.item.problem.length > 0 ? b.item.problem : b.item.model,
                color: b.item.problem.length > 0 ? theme.c.warning : ''
              })
            }.layoutWeight(1).alignItems(HorizontalAlign.Start)
          }.width('100%')

          Flex({ wrap: FlexWrap.Wrap, space: APART }) {
            if (b.index > 0) {
              Chip({
                text: '上移', press: () => settings.setBackups(core.call('moveBackup',
                  [settings.backupList(), b.index.toString(), '-1']))
              })
            }
            if (b.index < settings.form.backups.length - 1) {
              Chip({
                text: '下移', press: () => settings.setBackups(core.call('moveBackup',
                  [settings.backupList(), b.index.toString(), '1']))
              })
            }
            Chip({ text: '设为首选', press: () => settings.promote(b.index) })
            Chip({ text: '编辑', press: () => this.edit(b.index) })
            Chip({
              text: '删除', press: () => settings.setBackups(core.call('removeBackup',
                [settings.backupList(), b.index.toString()]))
            })
          }
        }
        .width('100%')
        .padding(ROW)
        .borderRadius(RADIUS)
        .backgroundColor(theme.c.surfaceAlt)
      }).key((b: Backup) => [b.endpoint, b.model, b.name, b.problem].join('\n'))
      if (settings.form.backups.length === 0) {
        Hint({ text: '还没有备用服务商：上面的服务商出错时，AI 答不了的题会随机作答或留空。', color: theme.c.faint })
      }
    }
  }
}

@ComponentV2
struct MoreRow {
  @Param label: string = '';
  @Param hint: string = '';

  build() {
    Row({ space: ROW }) {
      SymbolGlyph(settings.moreOpen ? $r('sys.symbol.chevron_up') : $r('sys.symbol.chevron_down')).fontSize(16).fontColor([theme.c.muted])
      Column({ space: 2 }) {
        Text(this.label).fontSize(15).fontColor(theme.c.text)
        if (!settings.moreOpen) {
          Hint({ text: this.hint + '，一般不用改', color: theme.c.faint })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .constraintSize({ minHeight: 52 })
    .padding({ left: PAD, right: PAD, top: ROW, bottom: ROW })
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .onClick(() => {
      settings.moreOpen = !settings.moreOpen;
    })
  }
}

/** One tiny question to the chosen model, so that a wrong key shows now and not during the run. */
@ComponentV2
struct TestRow {
  @Local state: string = 'idle';
  @Local message: string = '';

  @Computed
  get what(): string {
    return settings.get('tiku.endpoint') + '\n' + settings.get('tiku.key') + '\n' + settings.get('tiku.model');
  }

  @Monitor('what')
  changed(): void {
    this.state = 'idle';
  }

  private async test(): Promise<void> {
    const what = this.what;
    this.state = 'running';
    const began = Date.now();
    const why = await core.later('testAi', [settings.get('tiku.endpoint'), settings.get('tiku.key'),
      settings.get('tiku.model'), settings.get('tiku.http_proxy')]);
    if (what !== this.what) {
      return;
    }
    this.state = why.length === 0 ? 'ok' : 'error';
    this.message = why.length > 0 ? why : '✓ 可以使用，' + ((Date.now() - began) / 1000).toFixed(1) + ' 秒回答';
  }

  build() {
    Cell({ top: ROW, bottom: ROW, gap: 8 }) {
      Btn({
        text: this.state === 'running' ? '正在测试…' : '测试一下', full: true, kind: this.state === 'ok' ? 'secondary' : 'primary',
        on: this.state !== 'running' && settings.get('tiku.endpoint').length > 0 && settings.get('tiku.model').length > 0,
        press: () => {
          this.test();
        }
      })
      Hint({
        text: this.state === 'ok' || this.state === 'error' ? this.message : '选好模型后点一下，确认 API Key 和模型都能用',
        color: this.state === 'ok' ? theme.c.success : this.state === 'error' ? theme.c.danger : ''
      })
    }
  }
}
