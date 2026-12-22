import { media } from '@kit.MediaKit';
import { audio } from '@kit.AudioKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { core } from './Core';

const REFERER = 'https://mooc1.chaoxing.com/ananas/modules/video/index.html?v=2025-0725-1842';
const AGENT = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.0.0 Safari/537.36';
/** Seconds before each new try; the third failure also asks the run for fresh addresses. */
const WAITS = [2, 4, 8, 16, 30];
const REFRESH_EVERY = 90000;
let refreshedAt = 0;

function askForFreshAddress(): void {
  if (Date.now() - refreshedAt < REFRESH_EVERY) {
    return;
  }
  refreshedAt = Date.now();
  try {
    const f = fs.openSync(core.paths.previewRefresh, fs.OpenMode.READ_WRITE | fs.OpenMode.CREATE);
    fs.writeSync(f.fd, 'refresh');
    fs.closeSync(f);
  } catch (e) {
    hilog.info(0, 'lumi', 'preview refresh not asked');
  }
}

/** The player may be closed while it obeys; its error event tells of real trouble. */
function quietly(work: Promise<void>): void {
  work.catch(() => {});
}

/** A muted, read-only picture of the video that a task is watching, kept at the task's position. */
export class PreviewPlayer {
  onState: (state: string) => void = () => {};
  private player: media.AVPlayer | undefined = undefined;
  private surface: string = '';
  private sources: string[] = [];
  private at: number = 0;
  private failures: number = 0;
  private position: number = -1;
  private ready: boolean = false;
  private playing: boolean = false;
  private timer: number = -1;
  private closed: boolean = false;

  setSurface(id: string): void {
    this.surface = id;
    this.open();
  }

  show(sources: string[], position: number): void {
    this.position = position;
    if (JSON.stringify(sources) !== JSON.stringify(this.sources)) {
      this.sources = sources;
      this.at = 0;
      this.failures = 0;
      this.open();
    }
  }

  /** Follow the task: pause with it, catch up when more than 3 seconds away. */
  sync(position: number, paused: boolean): void {
    this.position = position;
    const p = this.player;
    if (p === undefined || !this.ready) {
      return;
    }
    if (paused) {
      if (this.playing) {
        quietly(p.pause());
      }
      return;
    }
    if (position >= 0 && Math.abs(p.currentTime / 1000 - position) > 3) {
      p.seek(position * 1000, media.SeekMode.SEEK_CLOSEST);
    }
    if (!this.playing) {
      quietly(p.play());
    }
  }

  async close(): Promise<void> {
    this.closed = true;
    clearTimeout(this.timer);
    await this.drop();
  }

  private async drop(): Promise<void> {
    const p = this.player;
    this.player = undefined;
    this.ready = false;
    this.playing = false;
    if (p !== undefined) {
      try {
        await p.release();
      } catch (e) {
        hilog.info(0, 'lumi', 'preview release');
      }
    }
  }

  private async open(): Promise<void> {
    clearTimeout(this.timer);
    if (this.closed || this.surface.length === 0 || this.sources.length === 0) {
      return;
    }
    await this.drop();
    this.onState('loading');
    try {
      // the user's music goes on: the preview has no sound
      await audio.getAudioManager().getSessionManager()
        .activateAudioSession({ concurrencyMode: audio.AudioConcurrencyMode.CONCURRENCY_MIX_WITH_OTHERS });
      const p = await media.createAVPlayer();
      if (this.closed) {
        await p.release();
        return;
      }
      this.player = p;
      p.on('error', () => this.failed(p));
      p.on('stateChange', (state: string) => this.changed(p, state));
      const headers: Record<string, string> = { 'Referer': REFERER, 'User-Agent': AGENT };
      await p.setMediaSource(media.createMediaSourceWithUrl(this.sources[this.at % this.sources.length], headers));
    } catch (e) {
      this.failed(this.player);
    }
  }

  private changed(p: media.AVPlayer, state: string): void {
    if (p !== this.player) {
      return;
    }
    this.playing = state === 'playing';
    if (state === 'initialized') {
      p.surfaceId = this.surface;
      p.prepare().catch(() => this.failed(p));
    } else if (state === 'prepared') {
      this.ready = true;
      this.failures = 0;
      p.setVolume(0);
      if (this.position > 0) {
        p.seek(this.position * 1000, media.SeekMode.SEEK_CLOSEST);
      }
      quietly(p.play());
    } else if (state === 'playing') {
      this.onState('playing');
    }
  }

  private failed(p: media.AVPlayer | undefined): void {
    if (this.closed || p !== this.player) {
      return;
    }
    this.drop();
    this.failures += 1;
    this.at += 1; // the next address
    this.onState(this.failures < 3 ? 'retrying' : 'error');
    if (this.failures === 3) {
      askForFreshAddress();
    }
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.open(), WAITS[Math.min(this.failures, WAITS.length) - 1] * 1000);
  }
}
