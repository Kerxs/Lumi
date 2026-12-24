// The ArkTS side of the task core (lumi_core.h): strings in, strings out.
#include <napi/native_api.h>

#include <cstring>
#include <string>
#include <thread>

#include "lumi_core.h"

namespace {

std::string Text(napi_env env, napi_value v) {
    size_t n = 0;
    if (napi_get_value_string_utf8(env, v, nullptr, 0, &n) != napi_ok) {
        return {};
    }
    std::string s(n + 1, '\0');
    napi_get_value_string_utf8(env, v, &s[0], n + 1, &n);
    s.resize(n);
    return s;
}

napi_value Str(napi_env env, const std::string &s) {
    napi_value v = nullptr;
    napi_create_string_utf8(env, s.c_str(), s.size(), &v);
    return v;
}

std::string Request(const std::string &name, const std::string &args) {
    char *p = lumi_call(name.c_str(), args.c_str());
    std::string answer = p == nullptr ? "" : p;
    lumi_free(p);
    return answer;
}

napi_value Call(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value argv[2] = {nullptr};
    napi_get_cb_info(env, info, &argc, argv, nullptr, nullptr);
    return Str(env, Request(Text(env, argv[0]), Text(env, argv[1])));
}

// glass(under, across, pane): the pane of glass over a picture, {width, height, pixels}, or undefined. On the
// thread that asks: a pane takes a few milliseconds and has to be there with the frame it belongs to.
napi_value Glass(napi_env env, napi_callback_info info) {
    size_t argc = 3;
    napi_value argv[3] = {nullptr};
    napi_get_cb_info(env, info, &argc, argv, nullptr, nullptr);
    void *under = nullptr;
    size_t size = 0;
    int32_t across = 0;
    napi_value answer = nullptr;
    napi_get_undefined(env, &answer);
    if (napi_get_arraybuffer_info(env, argv[0], &under, &size) != napi_ok || under == nullptr ||
        napi_get_value_int32(env, argv[1], &across) != napi_ok) {
        return answer;
    }
    int32_t w = 0;
    int32_t h = 0;
    uint8_t *pixels = lumi_glass(static_cast<uint8_t *>(under), size, across, Text(env, argv[2]).c_str(), &w, &h);
    if (pixels == nullptr) {
        return answer;
    }
    void *out = nullptr;
    napi_value buffer = nullptr;
    const size_t bytes = static_cast<size_t>(w) * static_cast<size_t>(h) * 4;
    if (napi_create_arraybuffer(env, bytes, &out, &buffer) == napi_ok && out != nullptr) {
        std::memcpy(out, pixels, bytes);
        napi_value width = nullptr;
        napi_value height = nullptr;
        napi_create_int32(env, w, &width);
        napi_create_int32(env, h, &height);
        napi_create_object(env, &answer);
        napi_set_named_property(env, answer, "width", width);
        napi_set_named_property(env, answer, "height", height);
        napi_set_named_property(env, answer, "pixels", buffer);
    }
    lumi_free_glass(pixels, w, h);
    return answer;
}

struct Work {
    napi_async_work work = nullptr;
    napi_deferred deferred = nullptr;
    std::string name;
    std::string args;
    std::string answer;
};

napi_value CallAsync(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value argv[2] = {nullptr};
    napi_get_cb_info(env, info, &argc, argv, nullptr, nullptr);
    auto *w = new Work;
    w->name = Text(env, argv[0]);
    w->args = Text(env, argv[1]);
    napi_value promise = nullptr;
    napi_create_promise(env, &w->deferred, &promise);
    napi_create_async_work(
        env, nullptr, Str(env, "lumi"),
        [](napi_env, void *data) {
            auto *w = static_cast<Work *>(data);
            w->answer = Request(w->name, w->args);
        },
        [](napi_env env, napi_status, void *data) {
            auto *w = static_cast<Work *>(data);
            napi_resolve_deferred(env, w->deferred, Str(env, w->answer));
            napi_delete_async_work(env, w->work);
            delete w;
        },
        w, &w->work);
    napi_queue_async_work(env, w->work);
    return promise;
}

// A run lasts for hours: it has its own thread, not one of the few that serve async work.
struct Run {
    napi_deferred deferred = nullptr;
    napi_threadsafe_function toJs = nullptr;
    std::string config;
    std::string dataDir;
    std::string pauseFile;
};

struct Message {
    std::string json;
    bool last = false;
    int32_t code = 0;
};

void Deliver(napi_env env, napi_value onEvent, void *context, void *data) {
    auto *run = static_cast<Run *>(context);
    auto *m = static_cast<Message *>(data);
    if (env != nullptr) {
        napi_handle_scope scope = nullptr;
        napi_open_handle_scope(env, &scope);
        if (m->last) {
            napi_value code = nullptr;
            napi_create_int32(env, m->code, &code);
            napi_resolve_deferred(env, run->deferred, code);
        } else {
            napi_value undefined = nullptr;
            napi_get_undefined(env, &undefined);
            napi_value arg = Str(env, m->json);
            napi_call_function(env, undefined, onEvent, 1, &arg, nullptr);
        }
        napi_close_handle_scope(env, scope);
    }
    delete m;
}

void OnEvent(void *user, const char *json) {
    auto *m = new Message;
    m->json = json;
    if (napi_call_threadsafe_function(static_cast<Run *>(user)->toJs, m, napi_tsfn_nonblocking) != napi_ok) {
        delete m;
    }
}

napi_value StartRun(napi_env env, napi_callback_info info) {
    size_t argc = 4;
    napi_value argv[4] = {nullptr};
    napi_get_cb_info(env, info, &argc, argv, nullptr, nullptr);
    auto *run = new Run;
    run->config = Text(env, argv[0]);
    run->dataDir = Text(env, argv[1]);
    run->pauseFile = Text(env, argv[2]);
    napi_value promise = nullptr;
    napi_create_promise(env, &run->deferred, &promise);
    napi_create_threadsafe_function(
        env, argv[3], nullptr, Str(env, "lumi-run"), 0, 1, nullptr,
        [](napi_env, void *, void *context) { delete static_cast<Run *>(context); }, run, Deliver, &run->toJs);
    std::thread([run] {
        auto *m = new Message;
        m->last = true;
        m->code = lumi_run(run->config.c_str(), run->dataDir.c_str(), run->pauseFile.c_str(), OnEvent, run);
        if (napi_call_threadsafe_function(run->toJs, m, napi_tsfn_nonblocking) != napi_ok) {
            delete m;
        }
        napi_release_threadsafe_function(run->toJs, napi_tsfn_release);  // frees `run`
    }).detach();
    return promise;
}

napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor all[] = {
        {"call", nullptr, Call, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"glass", nullptr, Glass, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"callAsync", nullptr, CallAsync, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"run", nullptr, StartRun, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(all) / sizeof(all[0]), all);
    return exports;
}

napi_module lumiModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "lumi",
    .nm_priv = nullptr,
    .reserved = {nullptr},
};

}  // namespace

extern "C" __attribute__((constructor)) void RegisterLumi() { napi_module_register(&lumiModule); }
