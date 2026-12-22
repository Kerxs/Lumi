/* The task core for the iOS and HarmonyOS apps (rust/crates/xxt-ffi). All text is UTF-8. */
#ifndef LUMI_CORE_H
#define LUMI_CORE_H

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

#ifdef __cplusplus
}
#endif
#endif
