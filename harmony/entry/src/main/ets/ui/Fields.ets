import { GAP, RADIUS, theme } from './Theme';
import { Tag, Btn, Card, Hint, Input, Segmented, SwitchRow } from './Components';
import { nav } from './Nav';
import { core } from '../core/Core';
import { settings } from '../core/Settings';
import { Backup, Field, Models, Option } from '../core/Types';

const BLANK: Field = { id: '', type: '', label: '', hint: '', value: '' };

export function fieldKey(f: Field): string {
  return f.id + '/' + f.type + '/' + f.label;
}

/** A list of settings; the "more" ones only while they are unfolded. */
@ComponentV2
export struct Fields {
  @Param fields: Field[] = [];

  private live(f: Field): Field {
    return this.fields.find((x: Field) => fieldKey(x) === fieldKey(f)) ?? f;
  }

  build() {
    Column({ space: 12 }) {
      Repeat<Field>(this.fields.filter((f: Field) => f.more !== true || settings.moreOpen)).each((f: RepeatItem<Field>) => {
        FieldView({ f: this.live(f.item) })
      }).key((f: Field) => fieldKey(f))
    }.width('100%')
  }
}

@ComponentV2
export struct GroupCard {
  @Param group: string = '';

  build() {
    Card({ title: settings.group(this.group)?.title ?? '', subtitle: settings.group(this.group)?.subtitle ?? '' }) {
      Fields({ fields: settings.group(this.group)?.fields ?? [] })
    }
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
      if (this.f.type === 'heading') {
        Text(this.f.label).fontSize(14).fontWeight(FontWeight.Medium).fontColor(theme.c.text).padding({ top: 4 })
      } else if (this.f.type === 'switch') {
        SwitchRow({
          label: this.f.label, hint: this.f.hint, value: this.f.value.toLowerCase() === 'true',
          change: (on: boolean) => settings.set(this.f.id, on ? 'true' : 'false')
        })
      } else if (this.f.type === 'percent') {
        Column({ space: 4 }) {
          Row() {
            Text(this.f.label).fontSize(14).fontColor(theme.c.text).layoutWeight(1)
            Text(this.percent() + '%').fontSize(14).fontWeight(FontWeight.Medium).fontColor(theme.c.accent)
          }.width('100%')

          Slider({ value: this.percent(), min: 0, max: 100, step: 5 })
            .selectedColor(theme.c.accent)
            .trackColor(theme.c.sunken)
            .blockColor(theme.c.accent)
            .onChange((v: number) => settings.set(this.f.id, (v / 100).toFixed(2)))
          Hint({ text: this.f.hint })
        }.width('100%').alignItems(HorizontalAlign.Start)
      } else if (this.f.type === 'number') {
        Input({
          label: this.f.label + (this.f.suffix ? '（' + this.f.suffix + '）' : ''), value: this.f.value, bad: this.wrong(),
          kind: (this.f.decimals ?? 0) > 0 ? InputType.NUMBER_DECIMAL : InputType.Number,
          hint: this.wrong() ? '范围 ' + this.f.min + ' – ' + this.f.max : this.f.hint,
          change: (v: string) => settings.set(this.f.id, v.trim())
        })
      } else if (this.f.type === 'text' || this.f.type === 'secret') {
        Input({
          label: this.f.label, value: this.f.value, hint: this.f.hint, secret: this.f.type === 'secret',
          change: (v: string) => settings.set(this.f.id, v)
        })
      } else if (this.f.type === 'choice') {
        if (this.f.id === 'tiku.ai_mode') {
          ModeCards({ value: this.f.value })
        } else {
          Choice({ f: this.f })
        }
      } else if (this.f.type === 'providers') {
        Providers({ f: this.f })
      } else if (this.f.type === 'aiprovider') {
        ServiceRow({ label: this.f.label })
      } else if (this.f.type === 'model') {
        ModelField({ label: this.f.label, value: this.f.value })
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

@ComponentV2
struct Chip {
  @Param text: string = '';
  @Param chosen: boolean = false;
  @Event press: () => void = () => {};

  build() {
    Text(this.text)
      .fontSize(13)
      .fontColor(this.chosen ? theme.c.accent : theme.c.text)
      .padding({ left: 12, right: 12, top: 7, bottom: 7 })
      .margin({ right: 8, bottom: 8 })
      .backgroundColor(this.chosen ? theme.c.accentSoft : theme.c.surface)
      .border({ width: 1, color: this.chosen ? theme.c.accent : theme.c.border, radius: 8 })
      .focusable(true)
      .onClick(() => this.press())
  }
}

@ComponentV2
struct Choice {
  @Param f: Field = BLANK;

  build() {
    Column({ space: 6 }) {
      Text(this.f.label).fontSize(14).fontColor(theme.c.text)
      if ((this.f.options ?? []).length <= 3) {
        Segmented({
          options: this.f.options ?? [], value: this.f.value, pick: (v: string) => settings.set(this.f.id, v)
        })
      } else {
        Flex({ wrap: FlexWrap.Wrap }) {
          Repeat<Option>(this.f.options ?? []).each((o: RepeatItem<Option>) => {
            Chip({
              text: o.item.label, chosen: o.item.value === this.f.value,
              press: () => settings.set(this.f.id, o.item.value)
            })
          }).key((o: Option) => o.value)
        }
      }
      Hint({ text: this.f.hint })
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

interface Mode {
  key: string;
  name: string;
  line: string;
  cost: string;
}

const MODES: Mode[] = [
  { key: 'economy', name: '经济', line: '一次问 10 题，只要答案，最省', cost: '费用 ×1' },
  { key: 'balanced', name: '均衡（推荐）', line: '一次问 5 题，每题先写一句依据', cost: '约 ×1.5' },
  { key: 'quality', name: '质量', line: '一次问 3 题，写清依据并复核，最准', cost: '约 ×2.2' }
];

@ComponentV2
struct ModeCards {
  @Param value: string = '';

  build() {
    Column({ space: 8 }) {
      Text('答题模式').fontSize(14).fontColor(theme.c.text)
      ForEach(MODES, (m: Mode) => {
        Column({ space: 4 }) {
          Text(m.name).fontSize(15).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
          Text(m.line).fontSize(13).fontColor(theme.c.muted)
          Text(m.cost).fontSize(12).fontColor(theme.c.muted)
        }
        .width('100%')
        .alignItems(HorizontalAlign.Start)
        .padding({ left: 14, right: 14, top: 12, bottom: 12 })
        .border({ width: this.value === m.key ? 2 : 1, color: this.value === m.key ? theme.c.accent : theme.c.border, radius: RADIUS })
        .focusable(true)
        .onClick(() => settings.set('tiku.ai_mode', m.key))
      }, (m: Mode) => m.key)
    }.width('100%').alignItems(HorizontalAlign.Start)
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

  private ticked(): number {
    return (this.f.choices ?? []).filter((c: Option) => (c.order ?? 0) > 0).length;
  }

  build() {
    Column({ space: 8 }) {
      Text(this.f.label).fontSize(14).fontColor(theme.c.text)
      Segmented({
        options: this.f.modes ?? [], value: this.f.mode ?? 'none',
        pick: (v: string) => settings.set(this.f.id, core.call('answerMode', [this.f.value, v]))
      })
      Hint({ text: this.modeHint() })
      Repeat<Option>(this.f.choices ?? []).each((o: RepeatItem<Option>) => {
        Row({ space: 8 }) {
          Checkbox()
            .select(this.order(o.item) > 0)
            .selectedColor(theme.c.accent)
            .focusable(false)
            .hitTestBehavior(HitTestMode.None)
          Column({ space: 1 }) {
            Text(o.item.label + (this.order(o.item) > 0 && this.ticked() > 1 ? '（第 ' + this.order(o.item) + ' 个查询）' : ''))
              .fontSize(14).fontColor(theme.c.text)
            Hint({ text: o.item.hint ?? '' })
          }.layoutWeight(1).alignItems(HorizontalAlign.Start)
        }
        .width('100%')
        .padding({ top: 2, bottom: 2 })
        .focusable(true)
        .onClick(() => settings.set(this.f.id, core.call('toggleProvider', [this.f.value, o.item.value])))
      }).key((o: Option) => o.value)
      if ((this.f.choices ?? []).length > 0) {
        Hint({ text: this.f.hint })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

/** 模型服务商: the one in use; opens 选择服务商. */
@ComponentV2
struct ServiceRow {
  @Param label: string = '';

  build() {
    Column({ space: 6 }) {
      Text(this.label).fontSize(14).fontColor(theme.c.text)
      Row({ space: 8 }) {
        Column({ space: 2 }) {
          Text(settings.form.service.name.length > 0 ? settings.form.service.name :
            settings.form.service.endpoint.length > 0 ? '请重新选择' : '未选择')
            .fontSize(15).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
          Text(settings.form.service.endpoint.length > 0 ? settings.form.service.endpoint : '国内、海外常用服务，或你自己的服务')
            .fontSize(12).fontColor(theme.c.muted).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Text('更换 ›').fontSize(13).fontColor(theme.c.muted)
      }
      .width('100%')
      .padding({ left: 14, right: 14, top: 12, bottom: 12 })
      .border({ width: 1, color: theme.c.border, radius: RADIUS })
      .focusable(true)
      .onClick(() => {
        nav.pickFor = 'primary';
        nav.open('services');
      })
      if ((settings.form.service.console ?? '').length > 0) {
        Text('获取 API Key ›').fontSize(13).fontColor(theme.c.accent).padding({ top: 4, bottom: 4 })
          .onClick(() => {
            core.open(settings.form.service.console ?? '');
          })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

/** Type a model's name, or pick one the service lists (fetched by itself once address and key are there). */
@ComponentV2
export struct ModelPicker {
  @Param label: string = '';
  @Param value: string = '';
  @Param endpoint: string = '';
  @Param apiKey: string = '';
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
    Column({ space: 8 }) {
      Input({ label: this.label, value: this.value, hint: this.text(), change: (v: string) => this.change(v) })
      if (this.models.length > 0) {
        Flex({ wrap: FlexWrap.Wrap }) {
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
      label: this.label, value: this.value, endpoint: settings.get('tiku.endpoint'), apiKey: settings.get('tiku.key'),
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
    Column({ space: 8 }) {
      Row({ space: GAP }) {
        Column({ space: 2 }) {
          Text('备用服务商').fontSize(14).fontColor(theme.c.text)
          Hint({ text: '上面的服务商出错（连不上、超时、Key 无效、额度不足）时按顺序换下一个' })
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Btn({ text: '添加', on: settings.form.canAddBackup, press: () => this.edit(-1) })
      }.width('100%')

      Repeat<Backup>(settings.form.backups).each((b: RepeatItem<Backup>) => {
        Column({ space: 6 }) {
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

          Flex({ wrap: FlexWrap.Wrap }) {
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
        .padding({ left: 12, right: 4, top: 10, bottom: 2 })
        .border({ width: 1, color: b.item.problem.length > 0 ? theme.c.warning : theme.c.border, radius: RADIUS })
      }).key((b: Backup) => [b.endpoint, b.model, b.name, b.problem].join('\n'))
      if (settings.form.backups.length === 0) {
        Hint({ text: '还没有备用服务商：上面的服务商出错时，AI 答不了的题会随机作答或留空。', color: theme.c.faint })
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
struct MoreRow {
  @Param label: string = '';
  @Param hint: string = '';

  build() {
    Row({ space: 8 }) {
      SymbolGlyph(settings.moreOpen ? $r('sys.symbol.chevron_up') : $r('sys.symbol.chevron_down')).fontSize(16).fontColor([theme.c.muted])
      Column({ space: 2 }) {
        Text(this.label).fontSize(14).fontColor(theme.c.text)
        if (!settings.moreOpen) {
          Hint({ text: this.hint + '，一般不用改', color: theme.c.faint })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)
    }
    .width('100%')
    .padding({ top: 10, bottom: 10 })
    .focusable(true)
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
    Column({ space: 6 }) {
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
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}
