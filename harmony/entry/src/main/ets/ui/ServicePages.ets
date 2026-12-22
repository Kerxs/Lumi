import { GAP, RADIUS, theme } from './Theme';
import { Btn, Card, Hint, Input } from './Components';
import { ModelPicker } from './Fields';
import { nav } from './Nav';
import { core } from '../core/Core';
import { settings } from '../core/Settings';
import { LanAnswer, LanServer, Region, Saved, Service } from '../core/Types';

/** A line of a menu: a title, what is chosen, and › or ✓. */
@ComponentV2
export struct MenuLine {
  @Param title: string = '';
  @Param text: string = '';
  @Param mark: string = '›';
  @Param alert: boolean = false;
  @Event press: () => void = () => {};

  build() {
    Row({ space: 8 }) {
      Column({ space: 2 }) {
        Text(this.title).fontSize(15).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
        if (this.text.length > 0) {
          Text(this.text).fontSize(12).fontColor(theme.c.muted).maxLines(1).textOverflow({ overflow: TextOverflow.Ellipsis })
        }
      }.layoutWeight(1).alignItems(HorizontalAlign.Start)

      if (this.alert) {
        Circle({ width: 7, height: 7 }).fill(theme.c.danger).accessibilityText('需要设置')
      }
      Text(this.mark).fontSize(18).fontColor(theme.c.faint)
    }
    .width('100%')
    .padding({ left: 10, right: 10, top: 12, bottom: 12 })
    .borderRadius(RADIUS)
    .focusable(true)
    .hoverEffect(HoverEffect.Highlight)
    .onClick(() => this.press())
  }
}

/** Use this address, for the first choice or for the backup being edited. */
function pick(endpoint: string): void {
  if (nav.pickFor === 'backup') {
    nav.backupEndpoint = endpoint;
  } else {
    settings.set('tiku.endpoint', endpoint);
  }
  // back to the page that opened the picker (services, then services:<region>)
  nav.pages = nav.pages.filter((p: string) => !p.startsWith('services') && p !== 'lan');
}

/** 选择服务商: the regions, then the services of one. */
@ComponentV2
export struct ServicesPage {
  @Param region: string = '';

  private current(): string {
    return nav.pickFor === 'backup' ? nav.backupEndpoint : settings.form.service.endpoint;
  }

  private inUse(r: Region): string {
    const s = r.services.find((x: Service) => x.endpoint === this.current());
    if (s !== undefined) {
      return '正在使用：' + s.name;
    }
    return r.id === 'custom' && r.services.length === 0 ? '中转站、公司网关等，自己添加' : r.services.length + ' 个服务';
  }

  private services(): Service[] {
    return settings.form.regions.find((r: Region) => r.id === this.region)?.services ?? [];
  }

  build() {
    Column({ space: GAP }) {
      if (this.region.length === 0) {
        Card({ inner: 6 }) {
          Repeat<Region>(settings.form.regions).each((r: RepeatItem<Region>) => {
            MenuLine({ title: r.item.label, text: this.inUse(r.item), press: () => nav.open('services:' + r.item.id) })
          }).key((r: Region) => JSON.stringify(r))
          if (nav.pickFor === 'primary') {
            MenuLine({
              title: '局域网模型', text: '同一 Wi-Fi 电脑上的 llama.cpp、Ollama、LM Studio', press: () => nav.open('lan')
            })
          }
        }
        Hint({ text: '都需要兼容 OpenAI 接口。海外服务在国内通常需要网络代理。' })
      } else {
        if (this.services().length > 0) {
          Card({ inner: 6 }) {
            Repeat<Service>(this.services()).each((s: RepeatItem<Service>) => {
              Row() {
                Column() {
                  MenuLine({
                    title: s.item.name, text: s.item.endpoint, mark: s.item.endpoint === this.current() ? '✓' : '',
                    press: () => pick(s.item.endpoint)
                  })
                }.layoutWeight(1)

                if (s.item.custom === true) {
                  Btn({
                    text: '删除', kind: 'ghost', press: () => {
                      const value = core.call('removeCustomProvider', [settings.get('tiku.custom_providers'), s.item.endpoint]);
                      if (settings.form.service.endpoint === s.item.endpoint) {
                        settings.setAll(['tiku.custom_providers', 'tiku.endpoint'], [value, '']);
                      } else {
                        settings.set('tiku.custom_providers', value);
                      }
                    }
                  })
                }
              }.width('100%')
            }).key((s: Service) => s.endpoint + '\n' + s.name)
          }
        }
        if (this.region === 'custom') {
          AddService()
        } else {
          Hint({ text: '选好后到“API Key”里填写这个服务的密钥。' })
        }
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
struct AddService {
  @Local name: string = '';
  @Local url: string = '';
  @Local error: string = '';

  private save(): void {
    const r = JSON.parse(core.call('addCustomProvider', [settings.get('tiku.custom_providers'), this.name, this.url])) as Saved;
    if (r.ok !== true) {
      this.error = r.error ?? '';
      return;
    }
    settings.set('tiku.custom_providers', r.value);
    pick(r.endpoint ?? '');
  }

  build() {
    Card({ title: '添加自定义服务', subtitle: '中转站、公司内部网关等兼容 OpenAI 接口的服务' }) {
      Input({
        label: '名称', value: this.name, change: (v: string) => {
          this.name = v;
        }
      })
      Input({
        label: '接口地址', value: this.url, kind: InputType.URL, example: 'https://api.example.com/v1',
        hint: this.error.length > 0 ? this.error : '地址填到 /v1，不要带 /chat/completions', bad: this.error.length > 0,
        change: (v: string) => {
          this.url = v.trim();
          this.error = '';
        }
      })
      Btn({ text: '保存并使用', kind: 'primary', full: true, press: () => this.save() })
    }
  }
}

/** 局域网模型: ask a computer in the same network for its models. */
@ComponentV2
export struct LanPage {
  @Local host: string = '';
  @Local busy: boolean = false;
  @Local error: string = '';
  @Local found: LanServer[] = [];

  private async detect(): Promise<void> {
    this.busy = true;
    this.error = '';
    this.found = [];
    const r = JSON.parse(await core.later('detectLanModels', [this.host])) as LanAnswer;
    this.busy = false;
    this.found = r.found ?? [];
    this.error = r.ok ? '' : r.error ?? '检测失败';
  }

  private use(server: LanServer, model: string): void {
    const saved = settings.get('tiku.custom_providers');
    const name = '局域网 ' + server.endpoint.replace('http://', '').split(':')[0];
    const r = JSON.parse(core.call('addCustomProvider', [saved, name, server.endpoint])) as Saved;
    settings.setAll(['tiku.custom_providers', 'tiku.endpoint', 'tiku.model'],
      [r.ok === true ? r.value : saved, server.endpoint, model]);
    pick(server.endpoint);
  }

  build() {
    Card({ title: '检测', subtitle: '在电脑上先启动模型服务（llama.cpp、Ollama、LM Studio 等），填电脑的局域网地址' }) {
      Input({
        label: '电脑的局域网地址', value: this.host, example: '192.168.1.10', bad: this.error.length > 0,
        hint: this.error.length > 0 ? this.error : '检测后点一个模型即可使用', change: (v: string) => {
          this.host = v.trim();
        }
      })
      Btn({
        text: this.busy ? '正在检测…' : '检测', full: true, on: !this.busy && this.host.length > 0, press: () => {
          this.detect();
        }
      })
      Repeat<LanServer>(this.found).each((s: RepeatItem<LanServer>) => {
        Column() {
          Repeat<string>(s.item.models).each((m: RepeatItem<string>) => {
            MenuLine({ title: m.item, text: s.item.endpoint, press: () => this.use(s.item, m.item) })
          }).key((m: string) => m)
        }
      }).key((s: LanServer) => JSON.stringify(s))
    }
  }
}

/** Add or change one backup service. */
@ComponentV2
export struct BackupPage {
  @Local error: string = '';

  private name(): string {
    for (const r of settings.form.regions) {
      for (const s of r.services) {
        if (s.endpoint === nav.backupEndpoint) {
          return s.name;
        }
      }
    }
    return nav.backupEndpoint.length > 0 ? nav.backupEndpoint : '选择服务商';
  }

  private save(): void {
    const r = JSON.parse(core.call('saveBackup', [settings.backupList(), nav.backup.toString(), nav.backupEndpoint,
      nav.backupKey, nav.backupModel])) as Saved;
    this.error = r.error ?? '';
    if (this.error.length === 0) {
      settings.setBackups(r.value);
      nav.back();
    }
  }

  build() {
    Card() {
      Column() {
        MenuLine({
          title: this.name(), text: nav.backupEndpoint, press: () => {
            nav.pickFor = 'backup';
            nav.open('services');
          }
        })
      }.border({ width: 1, color: theme.c.border, radius: RADIUS })

      Input({
        label: 'API Key', secret: true, value: nav.backupKey, change: (v: string) => {
          nav.backupKey = v;
        }
      })
      ModelPicker({
        label: '模型名称', value: nav.backupModel, endpoint: nav.backupEndpoint, apiKey: nav.backupKey,
        change: (v: string) => {
          nav.backupModel = v;
        }
      })
      Hint({ text: this.error, color: theme.c.warning })
      Btn({ text: '保存', kind: 'primary', full: true, press: () => this.save() })
    }
  }
}
