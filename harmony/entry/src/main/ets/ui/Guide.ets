import { GAP, PAD, RADIUS, theme } from './Theme';
import { Bar, Btn, Card, Hint } from './Components';
import { GroupCard } from './Fields';
import { AccountFields, TelemetrySwitch } from './SettingsPage';
import { nav } from './Nav';
import { askNotifications } from '../core/Background';
import { core } from '../core/Core';
import { GUIDE, prefs, STATEMENT } from '../core/Prefs';
import { settings } from '../core/Settings';
import { Typed } from '../core/Types';

const TITLES: Record<string, string> = {
  'statement': '欢迎与声明', 'account': '账号', 'tiku': '答题来源', 'ready': '开始使用'
};

/** 开始引导: the statement, the account, where answers come from, and what to expect. */
@ComponentV2
export struct Guide {
  @Local at: number = 0;
  @Local typed: Typed = JSON.parse(core.call('disclaimerTyped', [''])) as Typed;
  private pages: string[] = prefs.statement < STATEMENT ? ['statement', 'account', 'tiku', 'ready'] : ['account', 'tiku', 'ready'];
  private statement: string = core.call('disclaimer');

  private page(): string {
    return this.pages[this.at];
  }

  private problem(): string {
    return this.page() === 'tiku' ? core.call('guideProblem', [settings.json()]) : '';
  }

  private canNext(): boolean {
    return this.page() === 'statement' ? this.typed.ok : this.problem().length === 0;
  }

  private next(): void {
    if (this.page() === 'statement') {
      prefs.statement = STATEMENT;
      prefs.save();
    }
    nav.say(settings.save());
    if (this.at < this.pages.length - 1) {
      this.at += 1;
      return;
    }
    prefs.guide = GUIDE;
    prefs.save();
    nav.guide = false;
    askNotifications();
  }

  build() {
    Column({ space: GAP }) {
      Row({ space: 10 }) {
        Image($r('app.media.brand_icon')).width(34).height(34)
        Text('Lumi 课光').fontSize(18).fontWeight(FontWeight.Medium).fontColor(theme.c.text)
      }.width('100%')

      Bar({ percent: (this.at + 1) * 100 / this.pages.length })
      Column({ space: 2 }) {
        Text(TITLES[this.page()]).fontSize(22).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
        Text('开始引导 · 第 ' + (this.at + 1) + ' / ' + this.pages.length + ' 步').fontSize(12).fontColor(theme.c.muted)
      }.width('100%').alignItems(HorizontalAlign.Start)

      Scroll() {
        Column({ space: GAP }) {
          if (this.page() === 'statement') {
            Hint({ text: '欢迎使用 Lumi 课光。先读一遍下面的声明并照着输入一遍，然后填账号、选答题来源，就可以开始了。' })
            Card() {
              Text(this.statement).fontSize(13).fontColor(theme.c.text).copyOption(CopyOptions.LocalDevice)
            }
            Hint({ text: '请在下面完整输入一遍上面的声明（空格和换行不计）：' })
            TextArea({ placeholder: '在这里输入免责声明全文' })
              .height(140)
              .fontSize(14)
              .fontColor(theme.c.text)
              .placeholderColor(theme.c.faint)
              .caretColor(theme.c.accent)
              .backgroundColor(theme.c.surface)
              .border({ width: 1, color: theme.c.border, radius: RADIUS })
              .onChange((v: string) => {
                this.typed = JSON.parse(core.call('disclaimerTyped', [v])) as Typed;
              })
            Bar({ percent: this.typed.done * 100 / this.typed.total, color: this.typed.ok ? theme.c.success : theme.c.accent })
            Hint({ text: this.typed.done + ' / ' + this.typed.total })
          } else if (this.page() === 'account') {
            Card({ title: '超星账号', subtitle: '课程可以在“课程任务”页“识别课程”后选择，或开始运行时再选' }) {
              AccountFields()
            }
          } else if (this.page() === 'tiku') {
            GroupCard({ group: 'tiku' })
            GroupCard({ group: 'answer' })
            Hint({ text: this.problem(), color: theme.c.warning })
            GroupCard({ group: 'auto' })
            Card({ title: '匿名统计', subtitle: '默认开启，只有数字，不含账号、课程、题目和日志' }) {
              TelemetrySwitch()
            }
          } else {
            Card({ title: '开始之前' }) {
              Text('自动化不能保证 100% 成功：视频可能因验证码、网络或平台规则中断，章节检测和作业可能答错；随堂练习、阅读、问卷、讨论等内容需要你手动完成。')
                .fontSize(14).fontColor(theme.c.text)
              Text(core.computer ? '最小化窗口后任务继续运行；关闭窗口会结束任务。' :
                '开始运行后，系统会显示一条长时任务通知，切到后台或息屏时任务继续。划掉这条通知、或系统因省电结束它，任务会暂停，回到应用后自动继续。')
                .fontSize(14).fontColor(theme.c.text)
              Hint({ text: '点“开始使用”后会询问是否允许通知：任务结束、出错或需要你处理时提醒。' })
            }
          }
        }.width('100%').alignItems(HorizontalAlign.Start)
      }.layoutWeight(1).width('100%').scrollBar(BarState.Off).align(Alignment.Top)

      Row({ space: 8 }) {
        if (this.at > 0) {
          Btn({
            text: '上一步', press: () => {
              this.at -= 1;
            }
          })
        }
        Blank()
        if (this.page() === 'account' || this.page() === 'tiku') {
          Btn({ text: '稍后配置', kind: 'ghost', press: () => this.next() })
        }
        Btn({
          text: this.at < this.pages.length - 1 ? '下一步' : '开始使用', kind: 'primary', on: this.canNext(),
          press: () => this.next()
        })
      }.width('100%')
    }
    .width('100%')
    .height('100%')
    .constraintSize({ maxWidth: 760 })
    .padding(PAD)
  }
}
