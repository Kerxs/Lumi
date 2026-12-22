import { picker, fileIo as fs } from '@kit.CoreFileKit';
import { RADIUS, theme } from './Theme';
import { Btn, Buttons, Hint, Modal } from './Components';
import { nav } from './Nav';
import { core } from '../core/Core';
import { prefs } from '../core/Prefs';
import { run } from '../core/Run';
import { settings } from '../core/Settings';
import { update } from '../core/Update';
import { CourseItem, Link, ManualTask } from '../core/Types';

/** A dialog of the run answers by itself after this many seconds, so that the run goes on. */
const SECONDS = 60;

/** Courses to tick; nothing ticked: all of them. */
@ComponentV2
struct CourseList {
  @Param courses: CourseItem[] = [];
  @Param picked: string[] = [];
  @Event change: (ids: string[]) => void = () => {};

  private toggle(id: string): void {
    this.change(this.picked.includes(id) ? this.picked.filter((p: string) => p !== id) : this.picked.concat([id]));
  }

  build() {
    Column({ space: 6 }) {
      Hint({ text: '不勾选则学习全部课程。同一课程有多个班级时会分别完成。' })
      List({ space: 6 }) {
        Repeat<CourseItem>(this.courses).each((c: RepeatItem<CourseItem>) => {
          ListItem() {
            Row({ space: 8 }) {
              Checkbox().select(this.picked.includes(c.item.courseId)).selectedColor(theme.c.accent)
                .focusable(false).hitTestBehavior(HitTestMode.None)
              Column({ space: 1 }) {
                Text(c.item.title).fontSize(14).fontColor(theme.c.text)
                Text('ID ' + c.item.courseId).fontSize(11).fontColor(theme.c.faint)
              }.layoutWeight(1).alignItems(HorizontalAlign.Start)
            }
            .width('100%')
            .padding({ left: 8, right: 8, top: 6, bottom: 6 })
            .backgroundColor(this.picked.includes(c.item.courseId) ? theme.c.accentSoft : theme.c.surfaceAlt)
            .border({ width: 1, color: this.picked.includes(c.item.courseId) ? theme.c.accent : theme.c.border, radius: RADIUS })
            .focusable(true)
            .onClick(() => this.toggle(c.item.courseId))
          }
        }).key((c: CourseItem) => c.courseId + '/' + c.clazzId)
      }.width('100%').constraintSize({ maxHeight: 380 }).scrollBar(BarState.Auto)
    }.width('100%').alignItems(HorizontalAlign.Start)
  }
}

/** After 识别课程. */
@ComponentV2
struct PickerDialog {
  @Local picked: string[] = settings.courseIds();

  build() {
    Modal({ title: '选择要学习的课程' }) {
      CourseList({
        courses: prefs.courses, picked: this.picked, change: (ids: string[]) => {
          this.picked = ids;
        }
      })
      Buttons({
        yes: '确定', confirm: () => {
          settings.set('common.course_list', this.picked.join(','));
          nav.dialog = '';
        }, cancel: () => {
          nav.dialog = '';
        }
      })
    }
  }
}

/** The run asks which courses. */
@ComponentV2
struct RunCourses {
  @Local picked: string[] = [];

  build() {
    Modal({ title: '选择要学习的课程' }) {
      CourseList({
        courses: run.courses ?? [], picked: this.picked, change: (ids: string[]) => {
          this.picked = ids;
        }
      })
      Buttons({ yes: '开始', no: '停止运行', confirm: () => run.answer(this.picked.join(',')), cancel: () => run.stop() })
    }
  }
}

/** The run asks yes or no. */
@ComponentV2
struct RunPrompt {
  @Local left: number = SECONDS;
  private timer: number = -1;

  aboutToAppear(): void {
    this.timer = setInterval(() => {
      this.left -= 1;
      if (this.left <= 0) {
        clearInterval(this.timer);
        run.answer('y');
      }
    }, 1000);
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
  }

  build() {
    Modal({ title: '需要确认' }) {
      Text(run.prompt).fontSize(14).fontColor(theme.c.text).width('100%')
      Buttons({
        yes: '继续（' + this.left + '）', no: '不继续', confirm: () => run.answer('y'), cancel: () => run.answer('n')
      })
    }
  }
}

@ComponentV2
struct ManualDialog {
  @Local left: number = SECONDS;
  private timer: number = -1;

  aboutToAppear(): void {
    this.timer = setInterval(() => {
      this.left -= 1;
      if (this.left <= 0) {
        run.manualOpen = false;
      }
    }, 1000);
  }

  aboutToDisappear(): void {
    clearInterval(this.timer);
  }

  build() {
    Modal({ title: '有内容需要手动完成' }) {
      Hint({ text: '下面的内容程序无法自动完成，需要你到超星手动完成：' })
      List({ space: 6 }) {
        Repeat<ManualTask>(run.manual).each((t: RepeatItem<ManualTask>) => {
          ListItem() {
            Column({ space: 2 }) {
              Text(t.item.kind + (t.item.name.length > 0 ? '「' + t.item.name + '」' : '')).fontSize(14).fontColor(theme.c.text)
              Text(t.item.course + ' / ' + t.item.chapter).fontSize(12).fontColor(theme.c.faint)
            }
            .width('100%')
            .alignItems(HorizontalAlign.Start)
            .padding(10)
            .backgroundColor(theme.c.surfaceAlt)
            .borderRadius(RADIUS)
          }
        }).key((t: ManualTask) => t.course + '/' + t.chapter + '/' + t.kind + '/' + t.name)
      }.width('100%').constraintSize({ maxHeight: 360 })
      Buttons({
        yes: '知道了（' + this.left + '）', no: run.pushConfigured() ? '' : '设置通知', confirm: () => {
          run.manualOpen = false;
        }, cancel: () => {
          run.manualOpen = false;
          nav.settings('notify');
        }
      })
    }
  }
}

@ComponentV2
struct FeedbackDialog {
  @Local text: string = '';
  @Local log: boolean = true;

  build() {
    Modal({ title: '反馈问题' }) {
      Hint({ text: '写下遇到的问题，会打开 GitHub 的反馈页面并填好，你在网页上看过、改好后再提交。' })
      TextArea({ text: this.text, placeholder: '遇到了什么问题，在哪一步，原本希望怎样' })
        .height(120)
        .fontSize(14)
        .fontColor(theme.c.text)
        .placeholderColor(theme.c.faint)
        .caretColor(theme.c.accent)
        .backgroundColor(theme.c.surfaceAlt)
        .border({ width: 1, color: theme.c.border, radius: RADIUS })
        .onChange((v: string) => {
          this.text = v;
        })
      Row({ space: 8 }) {
        Checkbox().select(this.log).selectedColor(theme.c.accent).onChange((on: boolean) => {
          this.log = on;
        })
        Text('附上最近一次运行的警告和错误（账号已打码，密码和 Key 已隐藏，可能含课程和章节名称）')
          .fontSize(13).fontColor(theme.c.text).layoutWeight(1)
      }.width('100%')

      Hint({ text: '还会附上版本、系统和答题相关设置（服务商、模型、答题模式等），不含账号、密码和 API Key。' })
      Buttons({
        yes: '打开反馈页面', confirm: () => {
          nav.dialog = '';
          const r = JSON.parse(core.call('feedback', [settings.json(), this.text, this.log ? '1' : ''])) as Link;
          core.open(r.url);
        }, cancel: () => {
          nav.dialog = '';
        }
      })
    }
  }
}

@ComponentV2
struct Question {
  @Param title: string = '';
  @Param text: string = '';
  @Param yes: string = '';
  @Param kind: string = 'danger';
  @Event confirm: () => void = () => {};

  build() {
    Modal({ title: this.title }) {
      Scroll() {
        Text(this.text).fontSize(14).fontColor(theme.c.text).width('100%')
      }.constraintSize({ maxHeight: 380 }).width('100%')

      Buttons({
        yes: this.yes, kind: this.kind, confirm: () => {
          nav.dialog = '';
          this.confirm();
        }, cancel: () => {
          nav.dialog = '';
        }
      })
    }
  }
}

/** The newest run logs in one zip, saved where the user wants it. */
async function exportLogs(): Promise<void> {
  const zip = await core.later('exportLogs', [core.paths.shared]);
  if (zip.length === 0) {
    nav.say('还没有运行日志');
    return;
  }
  try {
    const options = new picker.DocumentSaveOptions();
    options.newFileNames = ['lumi-logs.zip'];
    const to = await new picker.DocumentViewPicker(core.ctx).save(options);
    if (to.length === 0) {
      return;
    }
    const from = fs.openSync(zip, fs.OpenMode.READ_ONLY);
    const file = fs.openSync(to[0], fs.OpenMode.READ_WRITE);
    try {
      fs.copyFileSync(from.fd, file.fd);
    } finally {
      fs.closeSync(from);
      fs.closeSync(file);
    }
    nav.say('日志已保存');
  } catch (e) {
    nav.say('日志没有保存成功');
  }
}

/** The one dialog that is open. The run's questions come before the user's own. */
@ComponentV2
export struct Dialogs {
  build() {
    if (run.courses !== null) {
      RunCourses()
    } else if (run.prompt.length > 0) {
      RunPrompt()
    } else if (run.manualOpen && run.manual.length > 0) {
      ManualDialog()
    } else if (nav.dialog === 'picker') {
      PickerDialog()
    } else if (nav.dialog === 'feedback') {
      FeedbackDialog()
    } else if (nav.dialog === 'export') {
      Question({
        title: '导出运行日志', yes: '导出', kind: 'primary',
        text: '把最近 3 份运行日志打包成一个 zip，保存后可以发给开发者排查问题。\n\n日志里账号已打码、密码和 Key 已替换成 ***，但可能包含课程和章节名称。',
        confirm: () => {
          exportLogs();
        }
      })
    } else if (nav.dialog === 'logs') {
      Question({
        title: '清除运行日志', yes: '清除', text: '将删除保存的运行日志文件，界面里的日志也会清空。', confirm: () => {
          const n = core.call('clearLogs');
          run.clearLogs();
          nav.say('已清除运行日志（' + n + ' 个文件）');
        }
      })
    } else if (nav.dialog === 'account') {
      Question({
        title: '清除账号数据', yes: '清除',
        text: '将清除保存的账号、密码和 cookies.txt，并关闭 cookies 登录。清除后需要重新填写账号才能运行。', confirm: () => {
          settings.save(); // nothing may be written after the clearing
          core.call('clearAccountData', [core.paths.config]);
          settings.load();
          nav.say('已清除账号、密码和 cookies');
        }
      })
    } else if (nav.dialog === 'reset') {
      Question({
        title: '恢复默认设置', yes: '恢复', text: '除账号外的设置都会恢复为默认值。', confirm: () => {
          settings.save();
          const why = core.call('resetConfig', [core.paths.config, core.paths.template]);
          settings.load();
          nav.say(why.length > 0 ? why : '已恢复默认设置（账号信息保留）');
        }
      })
    } else if (nav.dialog === 'update') {
      Question({
        title: '有新版本 ' + update.version, yes: '打开下载页面', kind: 'primary',
        text: update.notes.length > 0 ? update.notes : '在 GitHub 上可以下载新的安装包。', confirm: () => {
          core.open(update.url);
        }
      })
    } else if (nav.dialog === 'hotfix') {
      Modal({ title: '热更新' }) {
        Text(update.label).fontSize(14).fontWeight(FontWeight.Medium).fontColor(theme.c.text).width('100%')
        Text('更新内容\n' + update.fixNotes).fontSize(14).fontColor(theme.c.text).width('100%')
        Row() {
          Btn({
            text: '知道了', kind: 'primary', press: () => {
              nav.dialog = '';
            }
          })
        }.width('100%').justifyContent(FlexAlign.End)
      }
    }
  }
}
