/* The task core for the iOS and HarmonyOS apps (rust/crates/xxt-ffi). All text is UTF-8. */
#ifndef LUMI_CORE_H
#define LUMI_CORE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* An event of the run as JSON; called from the run's threads, valid during the call only. */
typedef void (*lumi_event_fn)(void *user, const char *json);

/* One request: `args` is a JSON array of strings (see src/lib.rs for the names). Returns the
 * answer, to be given back with lumi_free. Requests that use the network block. */
char *lumi_call(const char *name, const char *args);

/* One run; blocks until it ends (0 done, 1 crashed, 2 stopped, 3 another run is still active). */
int32_t lumi_run(const char *config, const char *data_dir, const char *pause_file,
                 lumi_event_fn on_event, void *user);

void lumi_free(char *text);

/* A pane of glass (rust/crates/xxt-core/src/glasspane.rs describes `pane`, JSON) over `under`, a picture
 * of what is under it: `size` bytes of RGBA, `across` pixels a row. The answer is RGBA, premultiplied,
 * width * height * 4 bytes, to be given back with lumi_free_glass. Null when the request makes no sense. */
uint8_t *lumi_glass(const uint8_t *under, size_t size, int32_t across, const char *pane, int32_t *width, int32_t *height);
void lumi_free_glass(uint8_t *pixels, int32_t width, int32_t height);

#ifdef __cplusplus
}
#endif
#endif
