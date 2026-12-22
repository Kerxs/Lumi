import { core } from './Core';
import { Notice, UpdateAnswer } from './Types';

/** The newest release, and the hot fix in use. */
@ObservedV2
class Update {
  @Trace busy: boolean = false;
  @Trace text: string = '';
  @Trace version: string = '';
  @Trace notes: string = '';
  @Trace url: string = '';
  /** "Version 1.2.0", with the hot fix in use. */
  @Trace label: string = '';
  @Trace fixNotes: string = '';
}

export const update: Update = new Update();

/** True when there is a newer version. `byUser`: say also what went wrong. */
export async function checkUpdate(byUser: boolean): Promise<boolean> {
  if (update.busy) {
    return false;
  }
  update.busy = true;
  update.text = byUser ? '正在检查…' : '';
  const r = JSON.parse(await core.later('checkUpdate', [core.version, 'Lumi-HarmonyOS-'])) as UpdateAnswer;
  update.busy = false;
  update.version = r.version;
  update.notes = r.notes;
  update.url = r.url;
  if (byUser) {
    update.text = r.error.length > 0 ? r.error : r.version.length > 0 ? '' : '已是最新版本';
  }
  return r.version.length > 0;
}

/** Take the values of a hot fix for this version. True when there is a new one to tell about. */
export async function checkHotfix(): Promise<boolean> {
  const r = JSON.parse(await core.later('hotfix', [core.paths.config])) as Notice;
  update.label = r.label;
  update.fixNotes = r.notes;
  return r.notes.length > 0;
}
