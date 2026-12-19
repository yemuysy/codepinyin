// SPDX-License-Identifier: MIT
// Per-target ABI shim. Compile against the header that shipped with the library.
// 所有返回值均先复制，随后释放原生对象，不向上层暴露 Rime 指针。
#ifdef _WIN32
#define _WIN32_WINNT 0x0a00
#endif
#include <stdint.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#endif
#include <rime_api.h>

typedef struct {
    int32_t count, focus, cursor;
    char code[512], preedit[1024], commit[4096], options[10][512];
} Frame;
typedef RimeApi *(*GetApi)(void);
static RimeApi *api;
static RimeSessionId sid;
static RimeTraits traits;

void cp_finish(void) {
    if (!api) return;
    if (sid) {
        api->clear_composition(sid);
        api->destroy_session(sid);
        sid = 0;
    }
    api->finalize();
    api = NULL;
    // Keep the module mapped to process exit. No unloading with pending TLS.
}

int cp_ascii_punct(int enabled) {
    api->set_option(sid, "ascii_punct", enabled);
    return !!api->get_option(sid, "ascii_punct") == enabled &&
        !api->get_option(sid, "full_shape");
}

int cp_session(int code_mode) {
    if (sid) {
        api->clear_composition(sid);
        if (!api->destroy_session(sid)) return 0;
        sid = 0;
    }
    sid = api->create_session();
    char name[64] = {0};
    if (!sid || !api->select_schema(sid, "codepinyin") ||
        !api->get_current_schema(sid, name, sizeof(name)) ||
        strcmp(name, "codepinyin")) return 0;
    return !api->get_option(sid, "ascii_mode") &&
        cp_ascii_punct(code_mode);
}

// Only an absolute path to a pinned private runtime is supplied by Rust.
int cp_start(const void *library, const char *expected, const char *shared,
             const char *state, int deploy, size_t frame_bytes) {
    if (frame_bytes != sizeof(Frame)) return 0;
#ifdef _WIN32
    HMODULE lib = LoadLibraryExW((LPCWSTR)library, NULL,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!lib) return 0;
    GetApi get = (GetApi)(void*)GetProcAddress(lib, "rime_get_api");
#else
    void *lib = dlopen((const char *)library, RTLD_NOW | RTLD_LOCAL);
    if (!lib) return 0;
    GetApi get = (GetApi)dlsym(lib, "rime_get_api");
#endif
    RimeApi *table = get ? get() : NULL;
#define HAS(fn) RIME_API_AVAILABLE(table, fn)
    if (!table || !HAS(setup) || !HAS(initialize) || !HAS(finalize) ||
        !HAS(start_maintenance) || !HAS(join_maintenance_thread) ||
        !HAS(get_version) || !HAS(get_context) || !HAS(free_context) ||
        !HAS(get_input) || !HAS(get_commit) || !HAS(free_commit) ||
        !HAS(create_session) || !HAS(destroy_session) || !HAS(select_schema) ||
        !HAS(get_current_schema) || !HAS(process_key) || !HAS(set_option) || !HAS(get_option) ||
        !HAS(clear_composition) || !HAS(select_candidate_on_current_page)) return 0;
    const char *version = table->get_version();
    if (!version || strcmp(version, expected)) return 0;
    api = table;
    RIME_STRUCT_INIT(RimeTraits, traits);
    traits.shared_data_dir = shared;
    traits.user_data_dir = state;
    traits.distribution_name = "CodePinyin Lab";
    traits.distribution_code_name = "codepinyin_lab";
    traits.distribution_version = "0.1.1";
    traits.app_name = "rime.codepinyin_lab";
    traits.min_log_level = 2;
    traits.log_dir = "";
    api->setup(&traits);
    api->initialize(&traits);
    if (deploy) {
        if (!api->start_maintenance(1)) { cp_finish(); return 0; }
        api->join_maintenance_thread();
    }
    if (!cp_session(1)) { cp_finish(); return 0; }
    return 1;
}
int cp_key(int key, int mods) { return api->process_key(sid, key, mods); }
void cp_cancel(void) { api->clear_composition(sid); }
int cp_pick(size_t i) { return api->select_candidate_on_current_page(sid, i); }

static int put(char *dest, size_t size, const char *s) {
    if (!s) { dest[0]=0; return 1; }
    size_t n = 0;
    while (n < size && s[n]) ++n;
    if (n == size) return 0;
    memcpy(dest,s,n+1);
    return 1;
}
#define COPY(field, text) put((field),sizeof(field),(text))
int cp_read(Frame *out) {
    memset(out, 0, sizeof(*out));
    int ok = 1;
    RIME_STRUCT(RimeCommit, m)
    if (api->get_commit(sid, &m)) {
        ok = COPY(out->commit,m.text);
        api->free_commit(&m);
    }
    if (!ok || !COPY(out->code,api->get_input(sid))) return 0;
    RIME_STRUCT(RimeContext, c)
    if (!api->get_context(sid, &c)) return 0;
    out->count = c.menu.num_candidates;
    out->focus = c.menu.highlighted_candidate_index;
    out->cursor = c.composition.cursor_pos;
    ok = COPY(out->preedit,c.composition.preedit) &&
        out->count >= 0 && out->count <= 10 &&
        (!out->count || c.menu.candidates);
    for (int i=0; ok && i<out->count; ++i)
        ok = COPY(out->options[i],c.menu.candidates[i].text);
    api->free_context(&c);
    return ok;
}
