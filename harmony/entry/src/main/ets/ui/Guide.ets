import { BACK, CARDS, GAP, PAD, RADIUS, theme } from './Theme';
import { Bar, Btn, Card, Cell, Hint } from './Components';
import { GroupCard } from './Fields';
import { LookCards, LookPicture } from './Look';
import { BrandRow } from './Splash';
import { Fireworks } from './Fireworks';
import { AccountFields, TelemetrySwitch } from './SettingsPage';
import { iconOf, nav } from './Nav';
import { askNotifications } from '../core/Background';
import { core } from '../core/Core';
import { GUIDE, prefs, STATEMENT } from '../core/Prefs';
import { settings } from '../core/Settings';
import { Typed } from '../core/Types';

const TITLES: Record<string, string> = {
  'statement': '欢迎与声明', 'look': '选一个喜欢的外观', 'account': '账号', 'tiku': '答题来源', 'ready': '开始使用'
};

function today(): string {
  const d = new Date();
  return d.getFullYear() + '-' + (d.getMonth() + 1).toString().padStart(2, '0') + '-' + d.getDate().toString().padStart(2, '0');
}

/** 开始引导: the statement, the look, the account, where answers come from, and what to expect. */
@ComponentV2
export struct Guide {
  @Local at: number = 0;
  @Local side: number = 0; // none until a button is pressed
  @Local written: string = '';
  @Local typed: Typed = JSON.parse(core.call('disclaimerTyped', [''])) as Typed;
  private pages: string[] = prefs.statement < STATEMENT ?
    ['statement', 'look', 'account', 'tiku', 'ready'] : ['look', 'account', 'tiku', 'ready'];
  private statement: string = core.call('disclaimer');
  /** 新年快乐 on its days, by the device's own date. */
  private greeting: string = core.call('greeting', [today()]);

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
      this.side = 1;
      this.at += 1;
      return;
    }
    prefs.guide = GUIDE;
    prefs.save();
    nav.guide = false;
    askNotifications();
  }

  build() {
    Stack() {
      Column({ space: GAP }) {
        Stack({ alignContent: Alignment.End }) {
          Row() {
            BrandRow()
          }.width('100%')
          if (this.greeting.length > 0) {
            Row({ space: 5 }) {
              SymbolGlyph($r('sys.symbol.star_fill')).fontSize(14).fontColor([theme.c.accentText])
              Text(this.greeting).fontSize(13).fontWeight(FontWeight.Medium).fontColor(theme.c.accentText)
            }
            .height(28)
            .padding({ left: 12, right: 12 })
            .borderRadius(14)
            .backgroundColor(theme.c.accent)
          }
        }.width('100%')
        Steps({ count: this.pages.length, at: this.at })
        Column({ space: 2 }) {
          Text(TITLES[this.page()]).fontSize(22).fontWeight(FontWeight.Bold).fontColor(theme.c.text)
          Text('开始引导 · 第 ' + (this.at + 1) + ' / ' + this.pages.length + ' 步').fontSize(12).fontColor(theme.c.muted)
        }.width('100%').alignItems(HorizontalAlign.Start)

        // another page is another scroll, which slides in from its side
        ForEach([this.at], () => {
          this.content()
        }, (at: number) => at.toString())

        Row({ space: 8 }) {
          if (this.at > 0) {
            Btn({
              text: '上一步', bare: true, press: () => {
                this.side = -1;
                this.at -= 1;
              }
            })
          }
          Blank()
          if (this.page() === 'account' || this.page() === 'tiku') {
            Btn({ text: '稍后配置', kind: 'ghost', press: () => this.next() })
          }
          Btn({
            text: this.at < this.pages.length - 1 ? '下一步' : '开始使用', kind: 'primary', bare: true, on: this.canNext(),
            press: () => this.next()
          })
        }.width('100%')
      }
      .width('100%')
      .height('100%')
      .constraintSize({ maxWidth: 760 })
      .padding(PAD)

      if (this.greeting.length > 0) {
        Fireworks()
      }
    }.width('100%').height('100%')
  }

  @Builder
  content() {
    Scroll() {
      Column({ space: this.page() === 'statement' ? GAP : CARDS }) {
        if (this.page() === 'statement') {
          Hint({ text: 'Lumi 课光 帮你自动完成超星里的视频、章节检测和作业。先读一遍下面的声明并完整填写一遍，再选外观、填账号、选答题来源，就可以开始了。' })
          Card() {
            Cell() {
              Text(this.statement).fontSize(13).fontColor(theme.c.text).copyOption(CopyOptions.LocalDevice)
            }
          }
          Row({ space: 12 }) {
            Column() {
              Hint({ text: '请在下面完整输入一遍上面的声明（空格和换行不计），也可以一键填写：' })
            }.layoutWeight(1).alignItems(HorizontalAlign.Start)
            Btn({
              text: '一键填写', bare: true, on: !this.typed.ok, press: () => {
                this.written = this.statement;
              }
            })
          }.width('100%')
          TextArea({ text: this.written, placeholder: '在这里输入免责声明全文' })
            .height(140)
            .fontSize(14)
            .fontColor(theme.c.text)
            .placeholderColor(theme.c.faint)
            .placeholderFont({ size: 14 })
            .caretColor(theme.c.accent)
            .backgroundColor(theme.c.surface)
            .border({ width: 1, color: theme.c.border, radius: RADIUS })
            .onChange((v: string) => {
              this.written = v;
              this.typed = JSON.parse(core.call('disclaimerTyped', [v])) as Typed;
            })
          Bar({ percent: this.typed.done * 100 / this.typed.total, color: this.typed.ok ? theme.c.success : theme.c.accent, bare: true })
          Hint({ text: this.typed.done + ' / ' + this.typed.total })
        } else if (this.page() === 'look') {
          Hint({ text: '点一下马上生效，之后也能在“设置 → 外观与动画”里修改。' })
          // what is picked below, at once
          Row() {
            LookPicture({
              u: 3.2, dark: theme.dark, black: prefs.black, glass: prefs.glass === 'ultra' ? 2 : prefs.glass === 'standard' ? 1 : 0
            })
          }.width('100%').justifyContent(FlexAlign.Center)
          LookCards()
        } else if (this.page() === 'account') {
          Card({
            title: '超星账号', subtitle: '课程可以在“课程任务”页“识别课程”后选择，或开始运行时再选', icon: iconOf('account')
          }) {
            AccountFields()
          }
        } else if (this.page() === 'tiku') {
          GroupCard({ group: 'tiku', titled: false })
          GroupCard({ group: 'answer' })
          if (this.problem().length > 0) {
            Hint({ text: this.problem(), color: theme.c.warning })
          }
          GroupCard({ group: 'auto' })
          Card({ title: '匿名统计', subtitle: '默认开启，只有数字，不含账号、课程、题目和日志', icon: iconOf('data') }) {
            TelemetrySwitch()
          }
        } else {
          Card({ title: '开始之前', icon: iconOf('about') }) {
            Cell() {
              Text('自动化不能保证 100% 成功：视频可能因验证码、网络或平台规则中断，章节检测和作业可能答错；随堂练习、阅读、问卷、讨论等内容需要你手动完成。')
                .fontSize(14).fontColor(theme.c.text)
              Text(core.computer ? '最小化窗口后任务继续运行；关闭窗口会结束任务。' :
                '开始运行后，系统会显示一条长时任务通知，切到后台或息屏时任务继续。划掉这条通知、或系统因省电结束它，任务会暂停，回到应用后自动继续。')
                .fontSize(14).fontColor(theme.c.text)
              Text('进入“课程任务”页，点“识别课程”选好要学的课程，再点“开始运行”。').fontSize(14).fontColor(theme.c.text)
              Hint({ text: '点“开始使用”后会询问是否允许通知：任务结束、出错或需要你处理时提醒。' })
            }
          }
        }
      }.width('100%').alignItems(HorizontalAlign.Start)
    }.layoutWeight(1).width('100%').scrollBar(BarState.Off).align(Alignment.Top).transition(theme.page(this.side))
  }
}

/** Where the guide is: a dot for each page, and the line to the next one fills when a page is done. */
@ComponentV2
struct Steps {
  @Param count: number = 0;
  @Param at: number = 0;

  private list(): number[] {
    const all: number[] = [];
    for (let i = 0; i < this.count; i++) {
      all.push(i);
    }
    return all;
  }

  build() {
    Row() {
      ForEach(this.list(), (i: number) => {
        Stack() {
          if (i < this.at) {
            SymbolGlyph($r('sys.symbol.checkmark')).fontSize(14).fontColor([theme.c.accentText])
          } else {
            Text((i + 1).toString()).fontSize(11).fontWeight(FontWeight.Medium)
              .fontColor(i === this.at ? theme.c.accentText : theme.c.muted)
          }
        }
        .width(26)
        .height(26)
        .borderRadius(13)
        .backgroundColor(i <= this.at ? theme.c.accent : theme.onPage)
        .animation(theme.own(240))
        .scale({ x: i === this.at ? 1.08 : 1, y: i === this.at ? 1.08 : 1 })
        .animation(theme.motion(240, BACK))

        if (i < this.count - 1) {
          Row() {
            Row().width(i < this.at ? '100%' : '0%').height(2).backgroundColor(theme.c.accent).animation(theme.motion(380))
          }.layoutWeight(1).height(2).borderRadius(1).clip(true).margin({ left: 4, right: 4 }).backgroundColor(theme.c.border)
        }
      }, (i: number) => i.toString())
    }.width('100%').accessibilityLevel('no-hide-descendants')
  }
}
