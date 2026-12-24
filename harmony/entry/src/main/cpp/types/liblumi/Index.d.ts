/** One request of rust/crates/xxt-ffi; args is a JSON array of strings. Not for requests that use the network. */
export const call: (name: string, args: string) => string;
/** The same on another thread. */
export const callAsync: (name: string, args: string) => Promise<string>;
/** One run: 0 done, 1 crashed, 2 stopped, 3 another run is active. onEvent gets each event as JSON. */
export const run: (config: string, dataDir: string, pauseFile: string, onEvent: (json: string) => void) => Promise<number>;
/** A pane of glass over a picture (RGBA, `across` pixels a row): `pane` is JSON, see glasspane.rs. */
export interface GlassPicture { width: number; height: number; pixels: ArrayBuffer; }
export const glass: (under: ArrayBuffer, across: number, pane: string) => GlassPicture | undefined;
