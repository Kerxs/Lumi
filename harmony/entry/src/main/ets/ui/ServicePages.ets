import { CARDS, theme } from './Theme';
import { Btn, Card, Cell, Hint, Input, MenuLine, OptionRow, Options, ROW, Rule } from './Components';
import { ModelPicker } from './Fields';
import { nav } from './Nav';
import { core } from '../core/Core';
import { settings } from '../core/Settings';
import { LanAnswer, LanServer, Region, Saved, Service } from '../core/Types';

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
    Column({ space: CARDS }) {
      if (this.region.length === 0) {
        Card() {
          Repeat<Region>(settings.form.regions).each((r: RepeatItem<Region>) => {
            Column() {
              if (r.index > 0) {
                Rule()
              }
              MenuLine({ title: r.item.label, text: this.inUse(r.item), press: () => nav.open('services:' + r.item.id) })
            }.width('100%')
          }).key((r: Region) => JSON.stringify(r))
          if (nav.pickFor === 'primary') {
            Rule()
            MenuLine({
              title: '局域网模型', text: '同一 Wi-Fi 电脑上的 llama.cpp、Ollama、LM Studio', press: () => nav.open('lan')
            })
          }
        }
        Hint({ text: '都需要兼容 OpenAI 接口。海外服务在国内通常需要网络代理。' })
      } else {
        if (this.services().length > 0) {
          Card() {
            Options() {
              Repeat<Service>(this.services()).each((s: RepeatItem<Service>) => {
                Row() {
                  Column() {
                    OptionRow({
                      title: s.item.name, hint: s.item.endpoint, oneLine: true, current: s.item.endpoint === this.current(),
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
    Card({
      title: '添加自定义服务', subtitle: '中转站、公司内部网关等兼容 OpenAI 接口的服务', icon: $r('sys.symbol.plus')
    }) {
      Cell({ top: ROW, bottom: ROW }) {
        Input({
          label: '名称', value: this.name, change: (v: string) => {
            this.name = v;
          }
        })
      }
      Rule()
      Cell({ top: ROW }) {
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
    Card({
      title: '检测', subtitle: '在电脑上先启动模型服务（llama.cpp、Ollama、LM Studio 等），填电脑的局域网地址',
      icon: $r('sys.symbol.wifi')
    }) {
      Cell({ top: ROW }) {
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
      }
      if (this.found.length > 0) {
        Rule()
        Options() {
          Repeat<LanServer>(this.found).each((s: RepeatItem<LanServer>) => {
            Column({ space: 2 }) {
              Repeat<string>(s.item.models).each((m: RepeatItem<string>) => {
                OptionRow({
                  title: m.item, hint: s.item.endpoint, oneLine: true, press: () => this.use(s.item, m.item),
                  current: settings.get('tiku.endpoint') === s.item.endpoint && settings.get('tiku.model') === m.item
                })
              }).key((m: string) => m)
            }.width('100%')
          }).key((s: LanServer) => JSON.stringify(s))
        }
      }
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
      MenuLine({
        title: this.name(), text: nav.backupEndpoint, press: () => {
          nav.pickFor = 'backup';
          nav.open('services');
        }
      })
      Rule()
      Cell({ top: ROW, bottom: ROW }) {
        Input({
          label: 'API Key', secret: true, value: nav.backupKey, change: (v: string) => {
            nav.backupKey = v;
          }
        })
      }
      Rule()
      Cell({ top: ROW, bottom: ROW }) {
        ModelPicker({
          label: '模型名称', value: nav.backupModel, endpoint: nav.backupEndpoint, apiKey: nav.backupKey,
          change: (v: string) => {
            nav.backupModel = v;
          }
        })
      }
      Rule()
      Cell() {
        if (this.error.length > 0) {
          Hint({ text: this.error, color: theme.c.warning })
        }
        Btn({ text: '保存', kind: 'primary', full: true, press: () => this.save() })
      }
    }
  }
}
