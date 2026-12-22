import lumi from 'liblumi.so';
import { common } from '@kit.AbilityKit';
import { bundleManager } from '@kit.AbilityKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { dataKey } from './DataKey';

/** The run's folder and files, the same names as in the other apps. */
export class Paths {
  readonly config: string;
  readonly template: string;
  readonly data: string;
  readonly pause: string;
  readonly cookies: string;
  readonly model: string;
  readonly shared: string;
  readonly previewRefresh: string;

  constructor(files: string, cache: string) {
    this.config = files + '/config.ini';
    this.template = files + '/config_template.ini';
    this.data = files + '/data';
    this.pause = files + '/pause.flag';
    this.cookies = this.data + '/cookies.txt';
    this.model = files + '/ocr/common_old.onnx.xz';
    this.shared = cache + '/shared';
    this.previewRefresh = this.data + '/preview_refresh.flag';
  }
}

/** The task core (rust/crates/xxt-ffi): requests by name, strings in and out. */
class Core {
  paths: Paths = new Paths('', '');
  version: string = '';
  private context: common.UIAbilityContext | undefined = undefined;

  get ctx(): common.UIAbilityContext {
    return this.context as common.UIAbilityContext;
  }

  /** Whether this is a computer (HarmonyOS PC): another background task type, wider windows. */
  get computer(): boolean {
    return deviceInfo.deviceType === '2in1';
  }

  /** Must run before any other request. Throws when the key of the saved account cannot be read. */
  async setup(context: common.UIAbilityContext): Promise<void> {
    this.context = context;
    this.paths = new Paths(context.filesDir, context.cacheDir);
    this.version = bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT).versionName;
    this.unpack('config_template.ini', this.paths.template);
    this.unpack('ocr/common_old.onnx.xz', this.paths.model);
    const key = await dataKey(context);
    this.call('setup', [this.paths.data, key, this.paths.model, this.version, 'HarmonyOS ' + deviceInfo.distributionOSVersion]);
  }

  /** The core reads files, not the package: copied out once, again when the size changed (update). */
  private unpack(name: string, to: string): void {
    const bytes = this.ctx.resourceManager.getRawFileContentSync(name);
    if (fs.accessSync(to) && fs.statSync(to).size === bytes.byteLength && name !== 'config_template.ini') {
      return;
    }
    const folder = to.substring(0, to.lastIndexOf('/'));
    if (!fs.accessSync(folder)) {
      fs.mkdirSync(folder, true);
    }
    const file = fs.openSync(to, fs.OpenMode.READ_WRITE | fs.OpenMode.CREATE | fs.OpenMode.TRUNC);
    try {
      fs.writeSync(file.fd, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
    } finally {
      fs.closeSync(file);
    }
  }

  call(name: string, args: string[] = []): string {
    return lumi.call(name, JSON.stringify(args));
  }

  /** For requests that use the network or read much. */
  later(name: string, args: string[] = []): Promise<string> {
    return lumi.callAsync(name, JSON.stringify(args));
  }

  run(onEvent: (json: string) => void): Promise<number> {
    return lumi.run(this.paths.config, this.paths.data, this.paths.pause, onEvent);
  }

  async open(url: string): Promise<void> {
    try {
      await this.ctx.openLink(url, { appLinkingOnly: false });
    } catch (e) {
      hilog.warn(0, 'lumi', 'cannot open the link');
    }
  }
}

export const core: Core = new Core();
