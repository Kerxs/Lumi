/** The icon of a settings page: in the menu, and above the page's card. */
export function iconOf(page: string): Resource | undefined {
  switch (page) {
    case 'account':
      return $r('sys.symbol.person');
    case 'run':
      return $r('sys.symbol.slider_horizontal_2');
    case 'auto':
      return $r('sys.symbol.checkmark_circle');
    case 'tiku':
      return $r('sys.symbol.book');
    case 'answer':
      return $r('sys.symbol.list_checkmask');
    case 'notify':
      return $r('sys.symbol.bell');
    case 'ui':
      return $r('sys.symbol.paintpalette');
    case 'data':
      return $r('sys.symbol.lock');
    case 'update':
      return $r('sys.symbol.arrow_clockwise');
    case 'about':
      return $r('sys.symbol.info_circle');
    default:
      return undefined;
  }
}

/** Where the user is: the tab, the settings page (a stack), the open dialog, the message at the bottom. */
@ObservedV2
export class Nav {
  @Trace tab: string = 'run';
  @Trace pages: string[] = [];
  /** Which way the settings pages move: 1 deeper, -1 back, 0 when the whole tab changes. */
  @Trace turn: number = 0;
  @Trace wide: boolean = false;
  /** How much of the end of a page is under the glass bar. */
  @Trace under: number = 0;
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
    this.turn = 1;
    this.pages = this.pages.concat([page]);
  }

  /** From the menu: this page and no other. */
  only(page: string): void {
    this.turn = 1;
    this.pages = [page];
  }

  show(tab: string): void {
    this.turn = 0;
    this.tab = tab;
  }

  /** Straight to a settings page (from a reminder). */
  settings(page: string): void {
    this.show('settings');
    this.pages = [page];
  }

  back(): boolean {
    if (this.dialog.length > 0) {
      this.dialog = '';
      return true;
    }
    if (this.tab === 'settings' && this.pages.length > 0) {
      this.turn = -1;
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
