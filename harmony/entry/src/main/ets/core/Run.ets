import { connection } from '@kit.NetworkKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { core } from './Core';
import { prefs } from './Prefs';
import { settings } from './Settings';
import { alertUser, background, clearAlert, push } from './Background';
import { CourseItem, LogLine, ManualTask, Row, RunEvent, Snapshot, VideoItem, WorkItem } from './Types';

const LOG_LIMIT = 2000;
const POLL = 1000;
/** The long-running task's notification: often enough to be useful, far below the 10 minute limit. */
const PROGRESS_EVERY = 15;
/** After the user picked a quiz to look at, a new one does not take its place for this long. */
const PICKED_FOR = 30000;

/** The run, as xxt-ffi's view.rs tells it. */
@ObservedV2
export class Run {
  @Trace running: boolean = false;
  @Trace starting: boolean = false;
  @Trace stopping: boolean = false;
  @Trace paused: boolean = false;
  @Trace result: string = '';
  @Trace seconds: number = 0;
  @Trace course: string = '';
  @Trace chapter: string = '';
  @Trace finished: number = 0;
  @Trace progress: Row[] = [];
  @Trace videos: VideoItem[] = [];
  @Trace video: string = '';
  @Trace works: WorkItem[] = [];
  @Trace work: number = 0;
  @Trace prompt: string = '';
  @Trace courses: CourseItem[] | null = null;
  @Trace manual: ManualTask[] = [];
  @Trace manualOpen: boolean = false;
  @Trace logs: LogLine[] = [];
  @Trace foreground: boolean = true;
  private rev: number = 0;
  private worksRev: number = 0;
  private logNext: number = 0;
  private timer: number = -1;
  private ticks: number = 0;
  private pickedAt: number = 0;
  private pushedAt: number = 0;
  private network: connection.NetConnection | undefined = undefined;
  private lost: boolean = false;
  private tellNoBackground: boolean = false;

  get status(): string {
    if (this.stopping) {
      return '正在停止';
    }
    if (this.running) {
      return this.paused ? '已暂停' : '正在运行';
    }
    if (this.starting) {
      return '正在启动';
    }
    switch (this.result) {
      case 'done':
        return '已完成';
      case 'stopped':
        return '已停止';
      case 'error':
        return '已退出';
      default:
        return '未运行';
    }
  }

  get kind(): string {
    if (this.stopping || this.starting || (this.running && this.paused)) {
      return 'paused';
    }
    if (this.running) {
      return 'running';
    }
    return this.result === 'error' ? 'error' : 'idle';
  }

  /** '' when the run started, else why not. */
  async start(): Promise<string> {
    if (this.running || this.starting) {
      return '';
    }
    this.starting = true;
    const problem = settings.save() || settings.problem;
    if (problem.length > 0) {
      this.starting = false;
      return problem;
    }
    this.result = '';
    this.logNext = 0;
    background.onLost = () => this.backgroundLost();
    const allowed = await background.start();
    this.watchNetwork();
    const done = core.run((json: string) => this.event(json));
    this.tellNoBackground = !allowed;
    this.poll();
    this.timer = setInterval(() => this.tick(), POLL);
    done.then((code: number) => this.ended(code)).catch((e: Error) => {
      hilog.error(0, 'lumi', 'run: %{public}s', e.message);
      this.ended(1);
    });
    return '';
  }

  pause(on: boolean): void {
    core.call('pause', [on ? '1' : '']);
    this.poll();
  }

  /** The run ends at its next safe point (a request that is under way finishes first). */
  stop(): void {
    this.stopping = true;
    core.call('stop');
    clearAlert();
  }

  answer(text: string): void {
    core.call('answer', [text]);
    clearAlert();
    this.poll();
  }

  clearLogs(): void {
    core.call('clearRunLog');
    this.logs = [];
    this.poll();
  }

  private async ended(code: number): Promise<void> {
    clearInterval(this.timer);
    this.poll();
    this.starting = false;
    this.stopping = false;
    await background.stop();
    this.unwatchNetwork();
    // not again when a push has just said the same
    if (code !== 2 && prefs.alertOnFinish && Date.now() - this.pushedAt > 10000) {
      alertUser(code === 0 ? '任务已结束' : '任务异常结束', code === 0 ? '所有课程任务已处理完' : '打开应用查看日志');
    }
  }

  private event(json: string): void {
    const e = JSON.parse(json) as RunEvent;
    if (e.type === 'notify') {
      this.pushedAt = Date.now();
      push(e.text ?? '');
    } else if (e.type === 'prompt') {
      this.poll();
      this.tell('需要你确认', e.text ?? '');
    } else if (e.type === 'courselist') {
      this.poll();
      this.tell('请选择要学习的课程', '打开 Lumi 课光 选择课程后继续');
    }
  }

  private tell(title: string, text: string): void {
    if (!this.foreground) {
      alertUser(title, text);
    }
  }

  private tick(): void {
    this.poll();
    if (this.running && this.tellNoBackground) {
      this.tellNoBackground = false; // not earlier: a new run begins with an empty log
      core.call('note', ['WARNING', '系统没有允许后台运行：切到后台或息屏时任务会暂停，回来后自动继续。']);
    }
    this.ticks += 1;
    if (this.ticks % PROGRESS_EVERY === 1) {
      const row = this.progress.filter((r: Row) => r.state === 'running').pop();
      const title = this.paused ? '已暂停' : this.course.length > 0 ? '正在学习：' + this.course : '正在运行';
      background.progress(title, row?.name ?? (this.chapter.length > 0 ? this.chapter : '正在登录和读取课程…'),
        row?.percent ?? 0);
    }
  }

  private poll(): void {
    const s = JSON.parse(core.call('snapshot', [this.rev.toString(), this.worksRev.toString(),
      this.logNext.toString()])) as Snapshot;
    this.seconds = Math.floor(s.activeMs / 1000);
    if (s.running === undefined) {
      return;
    }
    this.rev = s.rev;
    this.worksRev = s.worksRev;
    this.running = s.running;
    if (s.running) {
      this.starting = false;
    }
    this.paused = s.paused ?? false;
    this.result = s.result ?? '';
    this.course = s.course ?? '';
    this.chapter = s.chapter ?? '';
    this.finished = s.finished ?? 0;
    this.progress = s.progress ?? [];
    this.videos = s.videos ?? [];
    if (!this.videos.some((v: VideoItem) => v.title === this.video)) {
      this.video = this.videos.length > 0 ? this.videos[0].title : '';
    }
    this.prompt = s.prompt ?? '';
    this.courses = s.courses ?? null;
    const manual = s.manual ?? [];
    if (manual.length > this.manual.length && !this.pushConfigured()) {
      this.manualOpen = true;
    }
    this.manual = manual;
    if (manual.length === 0) {
      this.manualOpen = false;
    }
    if (s.works !== undefined) {
      const newest = s.works.length > 0 ? s.works[s.works.length - 1].id : 0;
      const gone = !s.works.some((w: WorkItem) => w.id === this.work);
      if (gone || (newest !== this.work && Date.now() - this.pickedAt > PICKED_FOR)) {
        this.work = newest;
      }
      this.works = s.works;
    }
    this.takeLogs(s);
  }

  private takeLogs(s: Snapshot): void {
    const lines = s.logs ?? [];
    lines.forEach((l: LogLine, i: number) => {
      l.id = (s.logFrom ?? 0) + i;
    });
    const continued = s.logFrom === this.logNext && this.logNext > 0;
    this.logNext = s.logNext ?? 0;
    if (!continued) {
      this.logs = lines;
    } else if (lines.length > 0) {
      const all = this.logs.concat(lines);
      this.logs = all.length > LOG_LIMIT ? all.slice(all.length - LOG_LIMIT) : all;
    }
  }

  pushConfigured(): boolean {
    const p = settings.get('notification.provider');
    return p === 'Local' || (p.length > 0 && settings.get('notification.url').trim().length > 0);
  }

  // ---------------------------------------------------------------- the pictures

  shownVideo(): VideoItem | undefined {
    return this.videos.find((v: VideoItem) => v.title === this.video);
  }

  stepVideo(by: number): void {
    const n = this.videos.length;
    if (n > 1) {
      const at = this.videos.findIndex((v: VideoItem) => v.title === this.video);
      this.video = this.videos[(at + by + n) % n].title;
    }
  }

  shownWork(): WorkItem | undefined {
    return this.works.find((w: WorkItem) => w.id === this.work);
  }

  stepWork(by: number): void {
    const n = this.works.length;
    if (n > 1) {
      const at = this.works.findIndex((w: WorkItem) => w.id === this.work);
      this.work = this.works[(at + by + n) % n].id;
      this.pickedAt = Date.now();
    }
  }

  // ---------------------------------------------------------------- foreground, network

  toBackground(): void {
    this.foreground = false;
    if (this.running && !background.active) {
      core.call('suspend', ['1']);
    }
  }

  async toForeground(): Promise<void> {
    this.foreground = true;
    if (this.running && !background.active) {
      core.call('networkChanged');
      await background.start();
    }
    core.call('suspend', ['']);
    if (this.running) {
      this.poll();
    }
  }

  private backgroundLost(): void {
    core.call('note', ['WARNING', '系统结束了后台运行的许可，切到后台时任务会暂停，回来后自动继续。']);
    if (this.running && !this.foreground) {
      core.call('suspend', ['1']);
    }
  }

  private watchNetwork(): void {
    if (this.network !== undefined) {
      return;
    }
    this.lost = false;
    const net = connection.createNetConnection();
    this.network = net;
    let first = true;
    net.on('netLost', () => {
      if (!this.lost) {
        this.lost = true;
        core.call('note', ['WARNING', '网络已断开，任务会在网络恢复后继续']);
      }
    });
    net.on('netAvailable', () => {
      if (first && !this.lost) {
        first = false; // the network that was there when the run began
        return;
      }
      core.call('note', ['INFO', this.lost ? '网络已恢复' : '切换了网络，已重新连接']);
      this.lost = false;
      core.later('networkChanged');
    });
    net.register(() => {});
  }

  private unwatchNetwork(): void {
    this.network?.unregister(() => {});
    this.network = undefined;
  }
}

export const run: Run = new Run();
