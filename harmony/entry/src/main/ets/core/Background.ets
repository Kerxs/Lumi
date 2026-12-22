import { backgroundTaskManager } from '@kit.BackgroundTasksKit';
import { notificationManager } from '@kit.NotificationKit';
import { wantAgent, WantAgent } from '@kit.AbilityKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { core } from './Core';

const ALERT_ID = 9001;
const PUSH_ID = 9002;

async function openApp(): Promise<WantAgent> {
  return wantAgent.getWantAgent({
    wants: [{ bundleName: core.ctx.abilityInfo.bundleName, abilityName: core.ctx.abilityInfo.name }],
    actionType: wantAgent.OperationType.START_ABILITY,
    requestCode: 0,
    actionFlags: [wantAgent.WantAgentFlags.UPDATE_PRESENT_FLAG]
  });
}

/**
 * The system's 长时任务 for a run the user started: dataTransfer on phones and tablets, taskKeeping
 * on computers. The system decides; when it says no or ends it, the run pauses in the background.
 */
class Background {
  active: boolean = false;
  /** The system or the user ended the task (API 15 and later tell). */
  onLost: () => void = () => {};
  private id: number = -1;
  private listening: boolean = false;

  async start(): Promise<boolean> {
    if (this.active) {
      return true;
    }
    try {
      const mode = core.computer ? 'taskKeeping' : 'dataTransfer';
      const n = await backgroundTaskManager.startBackgroundRunning(core.ctx, [mode], await openApp());
      this.id = n.notificationId;
      this.active = true;
      this.listen();
    } catch (e) {
      hilog.warn(0, 'lumi', 'no background task: %{public}s', JSON.stringify(e));
    }
    return this.active;
  }

  private listen(): void {
    if (this.listening || deviceInfo.sdkApiVersion < 15) {
      return;
    }
    this.listening = true;
    backgroundTaskManager.on('continuousTaskCancel', () => {
      if (this.active) {
        this.active = false;
        this.onLost();
      }
    });
  }

  /** dataTransfer has to show how far it is; without an update for 10 minutes the system ends it. */
  async progress(title: string, text: string, percent: number): Promise<void> {
    if (!this.active || core.computer) {
      return;
    }
    const data: Record<string, Object> = { 'title': title, 'fileName': text, 'progressValue': percent };
    try {
      await notificationManager.publish({
        id: this.id,
        notificationSlotType: notificationManager.SlotType.LIVE_VIEW,
        content: {
          notificationContentType: notificationManager.ContentType.NOTIFICATION_CONTENT_SYSTEM_LIVE_VIEW,
          systemLiveView: { typeCode: 8, title: title, text: text }
        },
        template: { name: 'downloadTemplate', data: data }
      });
    } catch (e) {
      hilog.warn(0, 'lumi', 'progress not shown: %{public}s', JSON.stringify(e));
    }
  }

  async stop(): Promise<void> {
    if (!this.active) {
      return;
    }
    this.active = false;
    try {
      await backgroundTaskManager.stopBackgroundRunning(core.ctx);
    } catch (e) {
      hilog.warn(0, 'lumi', 'background task: %{public}s', JSON.stringify(e));
    }
  }
}

export const background: Background = new Background();

export async function notificationsAllowed(): Promise<boolean> {
  try {
    return await notificationManager.isNotificationEnabled();
  } catch (e) {
    return false;
  }
}

/** The system asks once; after a no it is changed in the system's settings. */
export async function askNotifications(): Promise<boolean> {
  try {
    await notificationManager.requestEnableNotification(core.ctx);
  } catch (e) {
    hilog.info(0, 'lumi', 'notifications not allowed');
  }
  return notificationsAllowed();
}

async function show(id: number, title: string, text: string): Promise<void> {
  try {
    await notificationManager.publish({
      id: id,
      notificationSlotType: notificationManager.SlotType.SERVICE_INFORMATION,
      content: {
        notificationContentType: notificationManager.ContentType.NOTIFICATION_CONTENT_BASIC_TEXT,
        normal: { title: title, text: text }
      },
      wantAgent: await openApp(),
      tapDismissed: true
    });
  } catch (e) {
    hilog.info(0, 'lumi', 'notification not shown');
  }
}

/** Something waits for the user, or the run ended. */
export async function alertUser(title: string, text: string): Promise<void> {
  await show(ALERT_ID, title, text);
}

/** 推送服务 = 系统通知: the run's own messages. */
export async function push(text: string): Promise<void> {
  await show(PUSH_ID, 'Lumi 课光', text.replace('chaoxing :', '').trim());
}

export async function clearAlert(): Promise<void> {
  try {
    await notificationManager.cancel(ALERT_ID);
  } catch (e) {
    // none was shown
  }
}
