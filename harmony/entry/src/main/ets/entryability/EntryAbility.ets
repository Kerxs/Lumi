import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { run } from '../core/Run';
import { core } from '../core/Core';

export default class EntryAbility extends UIAbility {
  onCreate(want: Want, launchParam: AbilityConstant.LaunchParam): void {
    AppStorage.setOrCreate('context', this.context);
  }

  onWindowStageCreate(stage: window.WindowStage): void {
    stage.loadContent('pages/Index', (err) => {
      if (err.code) {
        hilog.error(0, 'lumi', 'page: %{public}s', JSON.stringify(err));
      }
    });
  }

  onForeground(): void {
    run.toForeground();
  }

  onBackground(): void {
    run.toBackground();
  }

  // Closing the window ends the app, and the run with it; minimized it goes on.
  onDestroy(): void {
    if (run.running) {
      core.call('stop');
    }
  }
}
