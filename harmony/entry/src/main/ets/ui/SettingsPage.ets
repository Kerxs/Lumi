import { picker, fileIo as fs } from '@kit.CoreFileKit';
import { CARDS, PAD, theme } from './Theme';
import { glass } from './Glass';
import { Banner, Btn, Card, Cell, Hint, MenuLine, Rule, SwitchRow } from './Components';
import { Fields, GroupCard } from './Fields';
import { lookName, LooksPage } from './Look';
import { BackupPage, LanPage, ServicesPage } from './ServicePages';
import { iconOf, nav } from './Nav';
import { checkUpdate, update } from '../core/Update';
import { askNotifications } from '../core/Background';
import { core } from '../core/Core';
import { prefs } from '../core/Prefs';
import { run } from '../core/Run';
import { settings } from '../core/Settings';
import { DataStats, Region } from '../core/Types';

interface Item {
  id: string;
  title: string;
}

interface Chapter {
  title: string;
  entries: Item[];
}

const MENU: Chapter[] = [
  { title: '账号与运行', entries: [{ id: 'account', title: '账号' }, { id: 'run', title: '运行参数' }] },
  {
    title: '任务',
    entries: [{ id: 'auto', title: '自动完成' }, { id: 'tiku', title: '答题来源' }, { id: 'answer', title: '答题' },
      { id: 'notify', title: '通知推送' }]
  },
  {
    title: '应用',
    entries: [{ id: 'ui', title: '外观与动画' }, { id: 'data', title: '数据与隐私' }, { id: 'update', title: '检查更新' },
      { id: 'about', title: '关于' }]
  }
];

function title(page: string): string {
  for (const c of MENU) {
    for (const e of c.entries) {
      if (e.id === page) {
        return e.title;
      }
    }
  }
  if (page === 'lan') {
    return '局域网模型';
  }
  if (page === 'backup') {
    return nav.backup < 0 ? '添加备用服务商' : '编辑备用服务商';
  }
  return settings.form.regions.find((r: Region) => 'services:' + r.id === page)?.label ?? '选择服务商';
}

/** 设置: a menu; a page takes its place on a phone and stands beside it on a wide window. */
@ComponentV2
export struct SettingsPage {
  private summary(id: string): string {
    const s = settings.form.summaries;
    switch (id) {
      case 'account':
        return s.account;
      case 'run':
        return settings.courseText() + ' · 1 倍速';
      case 'auto':
        return s.auto;
      case 'tiku':
        return s.tiku;
      case 'answer':
        return s.answer;
      case 'notify':
        return s.notify;
      case 'ui':
        return (prefs.theme === 'system' ? '跟随系统' : lookName()) + ' · ' + theme.palette.name + (prefs.motion ? ' · 动画开' : ' · 动画关');
      case 'data':
        return '导出 / 清除日志、账号数据、反馈';
      case 'update':
        return '当前 ' + core.version.replace('-', ' ') + (update.version.length > 0 ? ' · 有新版本' : '');
      default:
        return 'Lumi 课光 ' + update.label;
    }
  }

  @Builder
  menu() {
    Scroll() {
      Column({ space: CARDS }) {
        Column({ space: 2 }) {
          Text('设置').fontSize(22).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
          Text('修改后自动保存').fontSize(12).fontColor(theme.c.muted)
        }.width('100%').alignItems(HorizontalAlign.Start)

        ForEach(MENU, (c: Chapter) => {
          Card({ title: c.title }) {
            ForEach(c.entries, (e: Item) => {
              if (e.id !== c.entries[0].id) {
                Rule({ left: PAD + 34 }) // from where the titles begin
              }
              MenuLine({
                title: e.title, text: this.summary(e.id), icon: iconOf(e.id), alert: settings.alerts.includes(e.id),
                current: nav.wide && nav.pages[0] === e.id, press: () => nav.only(e.id)
              })
            }, (e: Item) => e.id)
          }
        }, (c: Chapter) => c.title)
        if (run.running) {
          Hint({ text: '正在运行的任务使用开始时的设置，修改在下次开始时生效。' })
        }
      }.width('100%').padding({ left: PAD, right: PAD, top: PAD, bottom: PAD + nav.under })
    }.height('100%').scrollBar(BarState.Off).align(Alignment.Top).onDidScroll(() => glass.moved())
  }

  @Builder
  page() {
    Scroll() {
      Column({ space: CARDS }) {
        Row({ space: 4 }) {
          if (!nav.wide || nav.pages.length > 1) {
            Btn({ text: '‹ 返回', kind: 'ghost', press: () => { nav.back(); } })
          }
          Text(title(nav.page)).fontSize(22).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
        }.width('100%')

        if (nav.page === 'account') {
          AccountPage()
        } else if (nav.page === 'run') {
          RunParams()
        } else if (nav.page === 'ui') {
          LooksPage()
        } else if (nav.page === 'data') {
          DataPage()
        } else if (nav.page === 'update') {
          UpdatePage()
        } else if (nav.page === 'about') {
          AboutPage()
        } else if (nav.page === 'lan') {
          LanPage()
        } else if (nav.page === 'backup') {
          BackupPage()
        } else if (nav.page.startsWith('services')) {
          ServicesPage({ region: nav.page.split(':')[1] ?? '' })
        } else {
          GroupCard({ group: nav.page, titled: false })
          if (nav.page === 'notify') {
            NotifyNote()
          }
        }
      }.width('100%').constraintSize({ maxWidth: 720 }).padding({ left: PAD, right: PAD, top: PAD, bottom: PAD + nav.under })
        .alignItems(HorizontalAlign.Start)
    }.width('100%').height('100%').scrollBar(BarState.Off).align(Alignment.Top).onDidScroll(() => glass.moved())
  }

  build() {
    if (nav.wide) {
      Row() {
        Column() {
          this.menu()
        }.width(320).height('100%')

        Column() {
          ForEach([nav.page], () => {
            Column() {
              this.page()
            }.width('100%').height('100%').transition(theme.page(nav.turn))
          }, (page: string) => page)
        }.layoutWeight(1).height('100%')
      }.width('100%').height('100%')
      .onAppear(() => {
        if (nav.pages.length === 0) {
          nav.pages = ['account'];
        }
      })
    } else if (nav.page.length === 0) {
      Column() {
        this.menu()
      }.width('100%').height('100%').transition(theme.page(nav.turn))
    } else {
      Column() {
        this.page()
      }.width('100%').height('100%').transition(theme.page(nav.turn))
    }
  }
}

@ComponentV2
export struct AccountFields {
  @Local hasCookies: boolean = false;

  aboutToAppear(): void {
    try {
      this.hasCookies = fs.accessSync(core.paths.cookies);
    } catch (e) {
      this.hasCookies = false;
    }
  }

  private async pick(): Promise<void> {
    try {
      const options = new picker.DocumentSelectOptions();
      options.maxSelectNumber = 1;
      const files = await new picker.DocumentViewPicker(core.ctx).select(options);
      if (files.length === 0) {
        return;
      }
      const from = fs.openSync(files[0], fs.OpenMode.READ_ONLY);
      try {
        if (fs.statSync(from.fd).size > 512 * 1024) {
          nav.say('文件太大，不像 cookies.txt');
          return;
        }
        fs.copyFileSync(from.fd, core.paths.cookies);
      } finally {
        fs.closeSync(from);
      }
      this.hasCookies = true;
      settings.refresh();
      nav.say('已导入 cookies.txt');
    } catch (e) {
      nav.say('导入失败，请重新选择文件');
    }
  }

  build() {
    Column() {
      Fields({ fields: settings.basic(['common.use_cookies', 'common.username', 'common.password']) })
      if (settings.on('common.use_cookies')) {
        Rule()
        Cell() {
          Hint({
            text: this.hasCookies ? '已导入 cookies.txt。开启后账号密码不参与登录。' : '还没有 cookies.txt，请先导入。',
            color: this.hasCookies ? theme.c.success : theme.c.warning
          })
          Btn({
            text: this.hasCookies ? '重新导入 cookies.txt' : '导入 cookies.txt', full: true, press: () => {
              this.pick();
            }
          })
        }
      }
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

@ComponentV2
struct AccountPage {
  build() {
    Card({ title: '超星账号', subtitle: '账号、密码和 cookies 加密保存在本应用的私有目录', icon: iconOf('account') }) {
      AccountFields()
    }
  }
}

@ComponentV2
struct RunParams {
  build() {
    Column({ space: CARDS }) {
      Card({ title: '课程', subtitle: '留空则开始运行时选择', icon: $r('sys.symbol.graduationcap') }) {
        Cell() {
          Text(settings.courseText()).fontSize(14).fontColor(theme.c.text)
          Btn({
            text: settings.detecting ? '正在识别课程…' : '识别课程', full: true, on: !settings.detecting && !run.running,
            press: () => {
              settings.detect().then((ok: boolean) => {
                if (ok) {
                  nav.dialog = 'picker';
                }
              });
            }
          })
          if (settings.detectError.length > 0) {
            Hint({ text: settings.detectError, color: theme.c.danger })
          }
        }
        Fields({ fields: settings.basic(['common.course_list']), follows: true })
      }
      Card({ title: '运行', subtitle: '并行和重试', icon: iconOf('run') }) {
        Cell() {
          Hint({ text: '视频统一按 1 倍速完整观看，看完并经平台确认后即完成。' })
        }
        Fields({ fields: settings.basic(['common.jobs', 'common.retry_interval', 'common.notopen_action']), follows: true })
      }
    }.width('100%')
  }
}

@ComponentV2
struct NotifyNote {
  build() {
    Card() {
      Cell() {
        Btn({
          text: '允许系统通知', full: true, press: () => {
            askNotifications().then((ok: boolean) => nav.say(ok ? '系统通知已允许' : '请在系统设置 → 通知里允许 Lumi 课光 发送通知'));
          }
        })
      }
    }
  }
}

@ComponentV2
struct DataPage {
  @Local used: string = '…';

  aboutToAppear(): void {
    core.later('dataStats').then((s: string) => {
      this.used = (JSON.parse(s) as DataStats).logSize;
    });
  }

  build() {
    Column({ space: CARDS }) {
      Card({
        title: '运行日志', subtitle: '当前占用 ' + this.used + '。日志可能包含课程和章节名称', icon: $r('sys.symbol.doc_text')
      }) {
        Cell() {
          Btn({
            text: '导出日志', full: true, kind: 'primary', press: () => {
              nav.dialog = 'export';
            }
          })
          Btn({
            text: '清除日志', full: true, press: () => {
              nav.dialog = 'logs';
            }
          })
        }
      }
      Card({ title: '账号数据', subtitle: '清除保存的账号、密码和 cookies', icon: iconOf('account') }) {
        Cell() {
          Btn({
            text: '清除账号数据', full: true, kind: 'danger', on: !run.running, press: () => {
              nav.dialog = 'account';
            }
          })
        }
      }
      Card({
        title: '恢复默认设置', subtitle: '答题、推送等设置恢复默认，账号信息保留', icon: $r('sys.symbol.arrow_counterclockwise')
      }) {
        Cell() {
          Btn({
            text: '恢复默认设置', full: true, on: !run.running, press: () => {
              nav.dialog = 'reset';
            }
          })
        }
      }
      Card({
        title: '匿名使用统计', icon: iconOf('data'),
        subtitle: '只统计数字（各类任务成功 / 失败次数和耗时、错误类型、内存、版本），不含账号、课程、题目和日志；默认开启'
      }) {
        TelemetrySwitch()
      }
      Card({
        title: '反馈问题', icon: $r('sys.symbol.ellipsis_message'),
        subtitle: '写下问题，自动附上版本、系统、答题设置和最近一次运行的错误，打开 GitHub 反馈页面由你提交'
      }) {
        Cell() {
          Btn({
            text: '反馈问题', full: true, press: () => {
              nav.dialog = 'feedback';
            }
          })
        }
      }
      if (run.running) {
        Hint({ text: '任务运行中，停止后才能清除账号数据或恢复默认设置。' })
      }
    }.width('100%')
  }
}

@ComponentV2
export struct TelemetrySwitch {
  build() {
    SwitchRow({
      label: '发送匿名统计', hint: '关闭后立即停止，并删除本机还没发送的数据', value: settings.get('common.telemetry') !== 'false',
      change: (on: boolean) => {
        settings.set('common.telemetry', on ? 'true' : 'false');
        settings.save();
        if (!on) {
          core.call('clearStats');
        }
      }
    })
  }
}

@ComponentV2
struct UpdatePage {
  build() {
    Card({
      title: 'Lumi 课光 ' + core.version.replace('-', ' '), subtitle: '从 GitHub Releases 检查新版本', icon: iconOf('update')
    }) {
      SwitchRow({
        label: '启动时自动检查更新', hint: '有新版本时提示', value: prefs.autoUpdate, change: (on: boolean) => {
          prefs.autoUpdate = on;
          prefs.save();
        }
      })
      Rule()
      Cell() {
        if (update.text.length > 0) {
          Hint({ text: update.text })
        }
        if (update.version.length > 0) {
          Banner({
            text: '有新版本 ' + update.version + '，点这里查看', warn: false, press: () => {
              nav.dialog = 'update';
            }
          })
        }
        Btn({
          text: '检查更新', kind: 'primary', full: true, on: !update.busy, press: () => {
            checkUpdate(true);
          }
        })
        Hint({ text: '系统不允许应用自己更新：下载新的安装包后，用与安装时相同的方法签名并安装，设置会保留。' })
      }
    }
  }
}

@ComponentV2
struct AboutPage {
  build() {
    Card({
      title: 'Lumi 课光 ' + update.label, subtitle: core.computer ? '鸿蒙电脑版' : '鸿蒙版', icon: iconOf('about')
    }) {
      Cell() {
        Text('基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，禁止用于盈利；与课程平台官方无任何关联。')
          .fontSize(14).fontColor(theme.c.text)
        Btn({
          text: '项目主页', full: true, press: () => {
            core.open('https://github.com/Kerxs/Lumi');
          }
        })
        Btn({
          text: '原仓库', full: true, press: () => {
            core.open('https://github.com/Samueli924/chaoxing');
          }
        })
        Btn({
          text: '重新打开开始引导', full: true, press: () => {
            nav.guide = true;
          }
        })
      }
    }
  }
}
