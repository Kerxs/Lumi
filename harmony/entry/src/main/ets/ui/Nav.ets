/** Where the user is: the tab, the settings page (a stack), the open dialog, the message at the bottom. */
@ObservedV2
class Nav {
  @Trace tab: string = 'run';
  @Trace pages: string[] = [];
  @Trace wide: boolean = false;
  /** '' | picker | feedback | logs | account | reset | update | hotfix | custom */
  @Trace dialog: string = '';
  @Trace toast: string = '';
  @Trace guide: boolean = false;
  /** The backup service being edited (-1: a new one), and what the service picker is for. */
  @Trace backup: number = -1;
  @Trace pickFor: string = 'primary';
  /** The backup editor's fields: the service picker writes the address. */
  @Trace backupEndpoint: string = '';
  @Trace backupKey: string = '';
  @Trace backupModel: string = '';
  private timer: number = -1;

  get page(): string {
    return this.pages.length > 0 ? this.pages[this.pages.length - 1] : '';
  }

  open(page: string): void {
    this.pages = this.pages.concat([page]);
  }

  /** Straight to a settings page (from a reminder). */
  settings(page: string): void {
    this.tab = 'settings';
    this.pages = [page];
  }

  back(): boolean {
    if (this.dialog.length > 0) {
      this.dialog = '';
      return true;
    }
    if (this.tab === 'settings' && this.pages.length > 0) {
      this.pages = this.pages.slice(0, this.pages.length - 1);
      return true;
    }
    return false;
  }

  say(text: string): void {
    if (text.length === 0) {
      return;
    }
    this.toast = text;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.toast = '';
    }, 3500);
  }
}

export const nav: Nav = new Nav();
