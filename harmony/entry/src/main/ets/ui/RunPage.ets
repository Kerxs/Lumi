import { pasteboard } from '@kit.BasicServicesKit';
import { BACK, GAP, PAD, RADIUS, RADIUS_LARGE, theme } from './Theme';
import { glass } from './Glass';
import { Banner, Bar, Btn, Card, Cell, Empty, GroupTitle, Pill, ROW, Segmented, Tag, Tile } from './Components';
import { nav } from './Nav';
import { run } from '../core/Run';
import { settings } from '../core/Settings';
import { prefs } from '../core/Prefs';
import { PreviewPlayer } from '../core/Preview';
import { LogLine, Option, Question, Row as TaskRow, VideoItem } from '../core/Types';

function two(n: number): string {
  return n.toString().padStart(2, '0');
}

function clock(s: number): string {
  return two(Math.floor(s / 3600)) + ':' + two(Math.floor(s / 60) % 60) + ':' + two(s % 60);
}

/** 课程任务: on a wide window the pictures are beside the controls, on a phone behind tabs. */
@ComponentV2
export struct RunPage {
  @Local pane: string = 'tasks';
  @Local side: number = 0; // none until a pane is picked

  private pick(v: string): void {
    const order = ['tasks', 'video', 'work', 'log'];
    this.side = order.indexOf(v) >= order.indexOf(this.pane) ? 1 : -1;
    this.pane = v;
  }

  build() {
    if (nav.wide) {
      Row({ space: GAP }) {
        Column({ space: GAP }) {
          Controls()
          Segmented({
            options: [{ value: 'tasks', label: '任务' }, { value: 'log', label: '日志' }],
            value: this.pane === 'log' ? 'log' : 'tasks', bare: true,
            pick: (v: string) => this.pick(v)
          })
          Column() {
            if (this.pane === 'log') {
              Column() {
                LogPane()
              }.width('100%').height('100%').transition(theme.page(this.side))
            } else {
              Column() {
                TaskPane()
              }.width('100%').height('100%').transition(theme.page(this.side))
            }
          }.layoutWeight(1).width('100%')
        }.layoutWeight(1).height('100%')

        Column({ space: GAP }) {
          VideoPane()
          Column() {
            WorkPane()
          }.layoutWeight(1).width('100%')
        }.layoutWeight(1).height('100%')
      }
      .width('100%')
      .height('100%')
      .padding(PAD)
    } else {
      Scroll() {
        Column({ space: GAP }) {
          Controls()
          Segmented({
            options: [{ value: 'tasks', label: '任务' }, { value: 'video', label: '视频' },
              { value: 'work', label: '答题' }, { value: 'log', label: '日志' }],
            value: this.pane, bare: true,
            pick: (v: string) => this.pick(v)
          })
          Column() {
            if (this.pane === 'video') {
              Column() {
                VideoPane()
              }.width('100%').transition(theme.page(this.side))
            } else if (this.pane === 'work') {
              Column() {
                WorkPane()
              }.width('100%').height('100%').transition(theme.page(this.side))
            } else if (this.pane === 'log') {
              Column() {
                LogPane()
              }.width('100%').height('100%').transition(theme.page(this.side))
            } else {
              Column() {
                TaskPane()
              }.width('100%').height('100%').transition(theme.page(this.side))
            }
          }.width('100%').height(this.pane === 'video' ? 'auto' : 440)
        }.width('100%').padding({ left: PAD, right: PAD, top: PAD, bottom: PAD + nav.under })
      }.width('100%').height('100%').scrollBar(BarState.Off).align(Alignment.Top).onDidScroll(() => glass.moved())
    }
  }
}

@ComponentV2
struct Controls {
  private async start(): Promise<void> {
    const why = await run.start();
    if (why.length > 0) {
      nav.say(why);
    }
  }

  private async detect(): Promise<void> {
    if (await settings.detect()) {
      nav.dialog = 'picker';
    } else {
      nav.say('识别课程失败：' + settings.detectError);
    }
  }

  build() {
    Column({ space: GAP }) {
      Row() {
        Column({ space: 2 }) {
          Text('课程任务').fontSize(22).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
          Text('开始、暂停和查看任务进度').fontSize(12).fontColor(theme.c.muted)
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Pill({ kind: run.kind, text: run.status, breathes: run.kind === 'running' })
      }.width('100%')

      if (settings.problem.length > 0) {
        Banner({ text: settings.problem + '。点这里去设置。', press: () => nav.settings(settings.alerts[0] ?? 'account') })
      }
      Row({ space: 8 }) {
        Column() {
          Btn({
            text: run.starting ? '正在启动…' : '开始运行', kind: 'primary', full: true, bare: true,
            on: !run.running && !run.starting, press: () => {
              this.start();
            }
          })
        }.layoutWeight(1)

        Column() {
          Btn({
            text: run.paused ? '继续' : '暂停', kind: run.paused ? 'primary' : 'warning', full: true, bare: true,
            on: run.running && !run.stopping, press: () => run.pause(!run.paused)
          })
        }.layoutWeight(1)

        Column() {
          Btn({
            text: run.stopping ? '正在停止…' : '停止', kind: 'danger', full: true,
            on: run.running && !run.stopping, press: () => run.stop()
          })
        }.layoutWeight(1)
      }.width('100%')

      Row({ space: 10 }) {
        Column({ space: 2 }) {
          Text('课程').fontSize(12).fontColor(theme.c.muted)
          Text(settings.courseText()).fontSize(14).fontColor(theme.c.text).maxLines(1)
            .textOverflow({ overflow: TextOverflow.Ellipsis })
        }.layoutWeight(1).alignItems(HorizontalAlign.Start)

        Btn({
          text: settings.detecting ? '识别中…' : '识别课程', on: !settings.detecting && !run.running, press: () => {
            this.detect();
          }
        })
      }
      .width('100%')
      .padding({ left: PAD, right: 10, top: 10, bottom: 10 })
      .backgroundColor(theme.c.surface)
      .borderRadius(RADIUS_LARGE)

      if (run.manual.length > 0) {
        Banner({
          text: '有 ' + run.manual.length + ' 项内容需要手动完成（文档、阅读、问卷等），点这里查看', warn: false,
          press: () => {
            run.manualOpen = true;
          }
        })
      }
      Row({ space: 8 }) {
        Tile({ label: '当前课程', icon: $r('sys.symbol.book'), value: run.course })
        Tile({ label: '当前章节', icon: $r('sys.symbol.doc_text'), value: run.chapter, after: 60 })
      }.width('100%')

      Row({ space: 8 }) {
        Tile({ label: '已完成任务', icon: $r('sys.symbol.checkmark_circle'), count: run.finished, after: 120 })
        Tile({ label: '运行时长', icon: $r('sys.symbol.clock'), value: run.running ? clock(run.seconds) : '', flashes: false, after: 180 })
      }.width('100%')
    }.width('100%')
  }
}

@ComponentV2
struct TaskPane {
  private live(r: TaskRow): TaskRow {
    return run.progress.find((x: TaskRow) => x.name === r.name) ?? r;
  }

  private text(r: TaskRow): string {
    switch (r.state) {
      case 'done':
        return '已完成';
      case 'pending':
        return '待确认';
      case 'failed':
        return '未完成，稍后重试';
      default:
        return r.total.length > 0 ? r.done + ' / ' + r.total : '进行中';
    }
  }

  private color(r: TaskRow): string {
    return r.state === 'done' ? theme.c.success : r.state === 'pending' ? theme.c.warning :
      r.state === 'failed' ? theme.c.muted : theme.c.accent;
  }

  build() {
    if (run.progress.length === 0) {
      Empty({ text: '还没有音视频任务' })
    } else {
      Column({ space: 9 }) {
        GroupTitle({
          title: '音视频任务', icon: $r('sys.symbol.video'),
          subtitle: run.progress.filter((r: TaskRow) => r.state === 'done').length + ' / ' + run.progress.length + ' 已完成'
        })
        List({ space: 16 }) {
          Repeat<TaskRow>(run.progress).each((r: RepeatItem<TaskRow>) => {
            ListItem() {
              Column({ space: 6 }) {
                Row({ space: 8 }) {
                  Text(r.item.name).fontSize(13).fontColor(theme.c.text).layoutWeight(1).maxLines(1)
                    .textOverflow({ overflow: TextOverflow.Ellipsis })
                  Text(this.text(this.live(r.item))).fontSize(12).fontColor(theme.c.muted)
                }.width('100%')

                Bar({ percent: this.live(r.item).percent, color: this.color(this.live(r.item)) })
              }
            }
          }).key((r: TaskRow) => r.name)
        }
        .layoutWeight(1)
        .width('100%')
        .scrollBar(BarState.Auto)
        .contentStartOffset(PAD)
        .contentEndOffset(PAD)
        .padding({ left: PAD, right: PAD })
        .backgroundColor(theme.c.surface)
        .borderRadius(RADIUS_LARGE)
      }
      .width('100%')
      .height('100%')
      .transition(theme.appear())
    }
  }
}

/** One muted, read-only video. */
@ComponentV2
struct VideoTile {
  @Param item: VideoItem = { title: '', sources: [], position: -1 };
  @Local state: string = 'loading';
  private player: PreviewPlayer = new PreviewPlayer();
  private surface: XComponentController = new XComponentController();
  private timer: number = -1;

  aboutToAppear(): void {
    this.player.onState = (s: string) => {
      this.state = s;
    };
    this.player.show(this.item.sources, this.item.position);
    this.timer = setInterval(() => this.player.sync(this.item.position, run.paused), 3000);
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
    this.player.close();
  }

  @Monitor('item')
  changed(): void {
    this.player.show(this.item.sources, this.item.position);
  }

  build() {
    Stack() {
      XComponent({ id: '', type: XComponentType.SURFACE, controller: this.surface })
        .onLoad(() => this.player.setSurface(this.surface.getXComponentSurfaceId()))
        .width('100%')
        .height('100%')
      if (this.state !== 'playing') {
        Text(this.state === 'loading' ? '正在加载…' : this.state === 'retrying' ? '加载失败，正在重试…' :
          '视频暂时无法加载，正在重试（不影响任务运行）').fontSize(12).fontColor('#CCFFFFFF')
      }
    }
    .width('100%')
    .aspectRatio(16 / 9)
    .backgroundColor('#000000')
    .borderRadius(RADIUS)
    .clip(true)
  }
}

@ComponentV2
struct Pager {
  @Param index: number = 0;
  @Param count: number = 0;
  @Event step: (by: number) => void = () => {};

  build() {
    if (this.count > 1) {
      Row() {
        Btn({ text: '‹', kind: 'ghost', press: () => this.step(-1) })
        Text((this.index + 1) + '/' + this.count).fontSize(12).fontColor(theme.c.muted)
        Btn({ text: '›', kind: 'ghost', press: () => this.step(1) })
      }
    }
  }
}

@ComponentV2
struct VideoPane {
  private live(v: VideoItem): VideoItem {
    return run.videos.find((x: VideoItem) => x.title === v.title) ?? v;
  }

  build() {
    Column({ space: 8 }) {
      Segmented({
        options: [{ value: 'single', label: '普通' }, { value: 'grid', label: '网格' }, { value: 'off', label: '关闭' }],
        value: prefs.preview, bare: true,
        pick: (v: string) => {
          prefs.preview = v;
          prefs.save();
        }
      })
      if (prefs.preview === 'off') {
        Empty({ text: '预览已关闭：不加载视频和题目，更省电省内存；任务照常运行' })
      } else if (run.videos.length === 0 || !run.foreground) {
        Empty({ text: run.running ? '等待视频任务…' : '运行后在这里显示当前视频（静音）' })
      } else if (prefs.preview === 'grid' && run.videos.length > 1) {
        Card({
          title: run.videos.length + ' 个视频同时预览', subtitle: '静音预览，不可操作', icon: $r('sys.symbol.video')
        }) {
          Cell() {
            Flex({ wrap: FlexWrap.Wrap, justifyContent: FlexAlign.SpaceBetween }) {
              Repeat<VideoItem>(run.videos).each((v: RepeatItem<VideoItem>) => {
                Column({ space: 2 }) {
                  VideoTile({ item: this.live(v.item) })
                  Text(v.item.title).fontSize(11).fontColor(theme.c.faint).maxLines(1)
                    .textOverflow({ overflow: TextOverflow.Ellipsis })
                }.width('49%').margin({ bottom: 6 })
              }).key((v: VideoItem) => v.title)
            }
          }
        }
      } else {
        // Repeat with one item: another video gets a player of its own
        Repeat<VideoItem>(run.videos.filter((v: VideoItem) => v.title === run.video)).each((v: RepeatItem<VideoItem>) => {
          Card({
            title: v.item.title.length > 0 ? v.item.title : '超星视频', subtitle: '静音预览，不可操作', icon: $r('sys.symbol.video')
          }) {
            Cell() {
              VideoTile({ item: this.live(v.item) })
              Row() {
                Text('与任务进度同步，1 倍速播放。').fontSize(12).fontColor(theme.c.faint).layoutWeight(1)
                Pager({
                  index: run.videos.findIndex((x: VideoItem) => x.title === run.video), count: run.videos.length,
                  step: (by: number) => run.stepVideo(by)
                })
              }.width('100%')
            }
          }
        }).key((v: VideoItem) => v.title)
      }
    }.width('100%')
  }
}

@ComponentV2
struct WorkPane {
  private live(q: Question): Question {
    return run.shownWork()?.questions.find((x: Question) => x.index === q.index) ?? q;
  }

  private phase(p: string): string {
    switch (p) {
      case 'questions':
        return '查找答案中';
      case 'filled':
        return '已填写，准备提交';
      case 'submitted':
        return '已提交';
      case 'saved':
        return '已保存（未提交）';
      case 'failed':
        return '提交失败';
      default:
        return p;
    }
  }

  private kind(p: string): string {
    return p === 'submitted' ? 'running' : p === 'failed' ? 'error' : p === 'questions' ? 'paused' : 'idle';
  }

  build() {
    if (prefs.preview === 'off') {
      Empty({ text: '预览已关闭（在“视频”里可以重新打开）' })
    } else if (run.shownWork() === undefined) {
      Empty({ text: '章节检测出现时在这里显示题目和答案' })
    } else {
      Column({ space: 8 }) {
        Row({ space: 6 }) {
          Column() {
            Text(run.shownWork()?.title).fontSize(15).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
              .maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
            Text('覆盖率 ' + run.shownWork()?.coverRate + '%').fontSize(12).fontColor(theme.c.muted)
          }.layoutWeight(1).alignItems(HorizontalAlign.Start)

          Pager({
            index: run.works.findIndex((w) => w.id === run.work), count: run.works.length,
            step: (by: number) => run.stepWork(by)
          })
          Pill({ kind: this.kind(run.shownWork()?.phase ?? ''), text: this.phase(run.shownWork()?.phase ?? '') })
        }.width('100%')

        List({ space: 8 }) {
          Repeat<Question>(run.shownWork()?.questions ?? []).each((q: RepeatItem<Question>) => {
            ListItem() {
              QuestionCard({ q: this.live(q.item), searching: run.shownWork()?.phase === 'questions', quiz: run.work, place: q.index })
            }
          }).key((q: Question) => run.work + '/' + q.index)
        }.layoutWeight(1).width('100%').scrollBar(BarState.Auto)
      }.width('100%').height('100%')
    }
  }
}

/** Answers that were shown already: they are simply there when the card comes back into view. */
const seen: Set<string> = new Set<string>();

/** The options of an answer light up, a written answer is typed out. */
@ComponentV2
struct QuestionCard {
  @Param q: Question = { index: 0, type: '', title: '', options: '', answer: '', source: '' };
  @Param searching: boolean = false;
  @Param quiz: number = 0;
  @Param place: number = 0;
  /** The key whose answer is out, and how much of it is written. */
  @Local out: string = '';
  @Local typed: number = 0;
  private wait: number = -1;
  private typing: number = -1;

  @Computed
  get answered(): string {
    return this.quiz + '/' + this.q.index + '/' + this.q.answer;
  }

  aboutToAppear(): void {
    this.reveal();
  }

  aboutToDisappear(): void {
    clearTimeout(this.wait);
    clearInterval(this.typing);
  }

  @Monitor('answered')
  reveal(): void {
    clearTimeout(this.wait);
    clearInterval(this.typing);
    const key = this.answered;
    const count = this.q.answer.length;
    if (!prefs.motion || seen.has(key)) {
      this.typed = count;
      this.out = key;
      return;
    }
    seen.add(key);
    this.typed = 0;
    this.wait = setTimeout(() => {
      this.out = key;
      if (count > 0) {
        this.typing = setInterval(() => {
          this.typed += 1;
          if (this.typed >= count) {
            clearInterval(this.typing);
          }
        }, Math.min(45, Math.max(16, 1200 / count)));
      }
    }, Math.min(this.place * 120, 600) + 260);
  }

  private revealed(): boolean {
    return this.out === this.answered;
  }

  private written(): string {
    const answer = this.q.answer;
    if (answer.length === 0) {
      return this.searching ? '查找中…' : '（未填写）';
    }
    const n = this.revealed() ? this.typed : 0;
    return answer.slice(0, n) + (n < answer.length ? '▍' : '');
  }

  private lit(o: Option): boolean {
    return o.value.length > 0 && this.revealed();
  }

  private options(): Option[] {
    const q = this.q;
    if (q.type === 'judgement') {
      return [{ value: q.answer === 'true' ? '1' : '', label: '正确' }, { value: q.answer === 'false' ? '1' : '', label: '错误' }];
    }
    if (q.type === 'single' || q.type === 'multiple') {
      const answer = q.answer.toUpperCase();
      return q.options.split('\n').map((s: string) => s.trim()).filter((s: string) => s.length > 0)
        .map((s: string): Option => {
          return { value: answer.includes(s.charAt(0).toUpperCase()) ? '1' : '', label: s };
        });
    }
    return [];
  }

  private typeName(): string {
    switch (this.q.type) {
      case 'single':
        return '单选题';
      case 'multiple':
        return '多选题';
      case 'judgement':
        return '判断题';
      case 'completion':
        return '填空题';
      case '':
        return '题目';
      default:
        return '简答题';
    }
  }

  @Builder
  source() {
    if (this.searching && this.q.answer.length === 0) {
      Tag({ text: '查找中', front: theme.c.muted, back: theme.c.sunken })
    } else if (this.q.source === 'cover' && this.q.origin === 'ai') {
      Tag({ text: 'AI匹配', front: theme.c.accent, back: theme.c.accentSoft })
    } else if (this.q.source === 'cover') {
      Tag({ text: '题库匹配', front: theme.c.success, back: theme.c.successSoft })
    } else {
      Tag({ text: '随机作答', front: theme.c.warning, back: theme.c.warningSoft })
    }
  }

  build() {
    Column({ space: 8 }) {
      Row({ space: 8 }) {
        Text(this.q.index + '.').fontSize(14).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
        Tag({ text: this.typeName(), front: theme.c.accent, back: theme.c.accentSoft })
        Blank()
        Row() {
          this.source()
        }.opacity(this.revealed() ? 1 : 0).animation(theme.motion(240))
      }.width('100%')

      Text(this.q.title).fontSize(14).fontColor(theme.c.text)
      if (this.options().length > 0) {
        ForEach(this.options(), (o: Option) => {
          Row({ space: 8 }) {
            SymbolGlyph(this.lit(o) ? $r('sys.symbol.checkmark_circle_fill') : $r('sys.symbol.circle'))
              .fontSize(16)
              .fontColor([this.lit(o) ? theme.c.accent : theme.c.faint])
              .scale({ x: this.lit(o) ? 1 : 0.92, y: this.lit(o) ? 1 : 0.92 })
              .animation(theme.motion(240, BACK))
            Text(o.label).fontSize(13).fontColor(theme.c.text).layoutWeight(1)
          }
          .width('100%')
          .padding({ left: 12, right: 12, top: 10, bottom: 10 })
          .borderRadius(RADIUS)
          .backgroundColor(this.lit(o) ? theme.c.accentSoft : theme.c.surfaceAlt)
          .animation(theme.own(380))
        }, (o: Option, i: number) => i + o.value + o.label)
      } else {
        Text(this.written())
          .width('100%')
          .fontSize(13)
          .fontColor(this.q.answer.length > 0 ? theme.c.text : theme.c.faint)
          .padding({ left: 12, right: 12, top: 10, bottom: 10 })
          .borderRadius(RADIUS)
          .backgroundColor(this.q.answer.length > 0 && this.revealed() ? theme.c.accentSoft : theme.c.surfaceAlt)
          .animation(theme.own(380))
      }
    }
    .width('100%')
    .alignItems(HorizontalAlign.Start)
    .padding(PAD)
    .backgroundColor(theme.c.surface)
    .borderRadius(RADIUS_LARGE)
  }
}

@ComponentV2
struct LogPane {
  @Local level: string = 'ALL';
  /** New lines are followed while the end is in view. */
  private atEnd: boolean = true;
  private list: ListScroller = new ListScroller();

  private shown(): LogLine[] {
    return run.logs.filter((l: LogLine) => {
      switch (this.level) {
        case 'INFO':
          return l.level === 'INFO' || l.level === 'SUCCESS' || l.level === 'DEBUG';
        case 'WARNING':
          return l.level === 'WARNING';
        case 'ERROR':
          return l.level === 'ERROR' || l.level === 'CRITICAL';
        default:
          return true;
      }
    });
  }

  @Computed
  get newest(): number {
    return run.logs.length > 0 ? run.logs[run.logs.length - 1].id ?? 0 : 0;
  }

  @Monitor('level')
  toEnd(): void {
    this.atEnd = true;
    setTimeout((): void => {
      this.list.scrollEdge(Edge.Bottom);
    }, 50);
  }

  @Monitor('newest')
  follow(): void {
    if (this.atEnd) {
      this.toEnd();
    }
  }

  private copy(): void {
    const text = this.shown().map((l: LogLine) => (l.time.length > 0 ? l.time + ' ' : '') + '[' + l.level + '] ' + l.message)
      .join('\n');
    try {
      pasteboard.getSystemPasteboard().setDataSync(pasteboard.createData(pasteboard.MIMETYPE_TEXT_PLAIN, text));
      nav.say('已复制');
    } catch (e) {
      nav.say('复制失败，请稍后再试');
    }
  }

  build() {
    Column({ space: 10 }) {
      Segmented({
        options: [{ value: 'ALL', label: '全部' }, { value: 'INFO', label: '信息' }, { value: 'WARNING', label: '警告' },
          { value: 'ERROR', label: '错误' }],
        value: this.level,
        pick: (v: string) => {
          this.level = v;
        }
      })
      Row({ space: 8 }) {
        Column() {
          Btn({ text: '复制', full: true, on: run.logs.length > 0, press: () => this.copy() })
        }.layoutWeight(1)

        Column() {
          Btn({ text: '清空', full: true, on: run.logs.length > 0, press: () => run.clearLogs() })
        }.layoutWeight(1)
      }.width('100%')

      List({ scroller: this.list, initialIndex: Math.max(0, this.shown().length - 1) }) {
        // virtual: only the lines in view exist, there may be 2000
        Repeat<LogLine>(this.shown()).each((r: RepeatItem<LogLine>) => {
          ListItem() {
            Row({ space: 8 }) {
              if (r.item.time.length > 0) {
                Text(r.item.time.slice(-12).slice(0, 8)).fontSize(11).fontColor(theme.c.faint).fontFamily('monospace')
              }
              Text(r.item.message).fontSize(12).fontColor(theme.level(r.item.level)).fontFamily('monospace').layoutWeight(1)
                .copyOption(CopyOptions.LocalDevice)
            }.width('100%').alignItems(VerticalAlign.Top).padding({ top: 3, bottom: 3 })
          }
        }).key((l: LogLine) => (l.id ?? 0).toString()).virtualScroll()
      }
      .layoutWeight(1)
      .width('100%')
      .scrollBar(BarState.Auto)
      .onScrollIndex((_: number, end: number) => {
        this.atEnd = end >= this.shown().length - 3;
      })
      .onAppear(() => this.toEnd())
    }
    .width('100%')
    .height('100%')
    .padding(ROW)
    .backgroundColor(theme.c.surface)
    .borderRadius(RADIUS_LARGE)
  }
}
