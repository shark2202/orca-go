// Minimal CEF C API bridge.
// Based on cefcapi pattern (github.com/cztomczak/cefcapi):
// - 4-function fake refcounting (add_ref, release, has_one_ref, has_at_least_one_ref)
// - life_span_handler with on_before_close → quit_message_loop
// - client returns life_span_handler
#include <string.h>
#include <stdlib.h>
#include "include/capi/cef_app_capi.h"
#include "include/capi/cef_client_capi.h"
#include "include/capi/cef_browser_capi.h"
#include "include/capi/cef_life_span_handler_capi.h"
#include "include/cef_api_hash.h"

// --- Windows: dynamic loading of libcef.dll ---
// zig cc (clang/LLD) cannot link MSVC's libcef.lib, and CEF ships no
// MinGW-compatible import library. Instead we LoadLibrary at runtime and
// route every cef_* call through function pointers. cef_bridge_load() must
// be called once before any other cef_bridge_* function. On Linux/macOS the
// library is linked statically at build time (#cgo LDFLAGS: -lcef), so
// cef_bridge_load is a no-op and the macros below are not defined.
#ifdef _WIN32
#include <windows.h>

typedef int  (*fn_execute_process)(const cef_main_args_t*, cef_app_t*, void*);
typedef int  (*fn_initialize)(const cef_main_args_t*, const struct _cef_settings_t*, cef_app_t*, void*);
typedef int  (*fn_create_browser)(const cef_window_info_t*, struct _cef_client_t*, const cef_string_t*, const struct _cef_browser_settings_t*, struct _cef_dictionary_value_t*, struct _cef_request_context_t*);
typedef void (*fn_run_message_loop)(void);
typedef void (*fn_quit_message_loop)(void);
typedef void (*fn_do_message_loop_work)(void);
typedef void (*fn_shutdown)(void);
typedef int  (*fn_string_from_utf8)(const char*, size_t, cef_string_t*);
typedef void (*fn_string_clear)(cef_string_t*);
typedef const char* (*fn_api_hash)(int version, int entry);

static fn_execute_process      p_cef_execute_process;
static fn_initialize           p_cef_initialize;
static fn_create_browser       p_cef_browser_host_create_browser;
static fn_run_message_loop     p_cef_run_message_loop;
static fn_quit_message_loop    p_cef_quit_message_loop;
static fn_do_message_loop_work p_cef_do_message_loop_work;
static fn_shutdown             p_cef_shutdown;
static fn_string_from_utf8     p_cef_string_from_utf8;
static fn_string_clear         p_cef_string_clear;
static fn_api_hash             p_cef_api_hash;

// cef_bridge_load resolves all CEF symbols from libcef.dll. Call once before
// any other cef_bridge_* function. Returns 1 on success, 0 on failure.
int cef_bridge_load(const char* path) {
    HMODULE h = LoadLibraryA(path);
    if (!h) return 0;
    p_cef_execute_process = (fn_execute_process)GetProcAddress(h, "cef_execute_process");
    p_cef_initialize = (fn_initialize)GetProcAddress(h, "cef_initialize");
    p_cef_browser_host_create_browser = (fn_create_browser)GetProcAddress(h, "cef_browser_host_create_browser");
    p_cef_run_message_loop = (fn_run_message_loop)GetProcAddress(h, "cef_run_message_loop");
    p_cef_quit_message_loop = (fn_quit_message_loop)GetProcAddress(h, "cef_quit_message_loop");
    p_cef_do_message_loop_work = (fn_do_message_loop_work)GetProcAddress(h, "cef_do_message_loop_work");
    p_cef_shutdown = (fn_shutdown)GetProcAddress(h, "cef_shutdown");
    p_cef_string_from_utf8 = (fn_string_from_utf8)GetProcAddress(h, "cef_string_utf8_to_utf16");
    p_cef_string_clear = (fn_string_clear)GetProcAddress(h, "cef_string_utf16_clear");
    p_cef_api_hash = (fn_api_hash)GetProcAddress(h, "cef_api_hash");
    if (!p_cef_api_hash) return 0;
    // Configure the API version before any CEF call. Without this, CEF's
    // CToCpp wrappers reject our structs with "invalid version -1" because
    // cef_api_version() returns -1 until cef_api_hash() is called once.
    p_cef_api_hash(CEF_API_VERSION, 0);
    return (p_cef_execute_process && p_cef_initialize && p_cef_browser_host_create_browser
            && p_cef_run_message_loop && p_cef_quit_message_loop && p_cef_do_message_loop_work
            && p_cef_shutdown && p_cef_string_from_utf8 && p_cef_string_clear);
}

// Route every cef_* call below through the loaded pointers. The header
// declarations are already processed, so this only affects subsequent calls.
// cef_string_from_utf8 / cef_string_clear are themselves header macros (UTF16
// mode → cef_string_utf8_to_utf16 / cef_string_utf16_clear), so we redirect
// the underlying names the macros expand to. String literals like
// "cef_execute_process" in GetProcAddress above are NOT expanded by these
// macros (C preprocessor never expands inside string literals).
#define cef_execute_process             p_cef_execute_process
#define cef_initialize                  p_cef_initialize
#define cef_browser_host_create_browser p_cef_browser_host_create_browser
#define cef_run_message_loop            p_cef_run_message_loop
#define cef_quit_message_loop           p_cef_quit_message_loop
#define cef_do_message_loop_work        p_cef_do_message_loop_work
#define cef_shutdown                    p_cef_shutdown
#define cef_string_utf8_to_utf16        p_cef_string_from_utf8
#define cef_string_utf16_clear          p_cef_string_clear
#else
// Non-Windows: CEF is linked statically at build time (#cgo LDFLAGS: -lcef),
// so loading is a no-op that always succeeds.
int cef_bridge_load(const char* path) { (void)path; return 1; }
#endif /* _WIN32 */

// --- fake refcounting (4 functions, all no-op) ---

static void CEF_CALLBACK noop_add_ref(cef_base_ref_counted_t* self) { (void)self; }
static int  CEF_CALLBACK noop_release(cef_base_ref_counted_t* self) { (void)self; return 1; }
static int  CEF_CALLBACK noop_has_one_ref(cef_base_ref_counted_t* self) { (void)self; return 1; }
static int  CEF_CALLBACK noop_has_at_least_one_ref(cef_base_ref_counted_t* self) { (void)self; return 1; }

#define INIT_BASE(s) \
    memset(&(s), 0, sizeof(s)); \
    (s).base.size = sizeof(s); \
    (s).base.add_ref = noop_add_ref; \
    (s).base.release = noop_release; \
    (s).base.has_one_ref = noop_has_one_ref; \
    (s).base.has_at_least_one_ref = noop_has_at_least_one_ref;

// --- on_before_command_line_processing: inject switches ---
// --in-process-gpu: run GPU in main process, avoiding macOS Helper code signing.
// --no-sandbox: required for in-process GPU on macOS.
static void CEF_CALLBACK on_before_command_line_processing(
        cef_app_t* self,
        const cef_string_t* process_type,
        cef_command_line_t* command_line) {
    (void)self; (void)process_type;

    cef_string_t sw;
    memset(&sw, 0, sizeof(sw));

    cef_string_from_utf8("in-process-gpu", 14, &sw);
    command_line->append_switch(command_line, &sw);
    cef_string_clear(&sw);

    cef_string_from_utf8("no-sandbox", 10, &sw);
    command_line->append_switch(command_line, &sw);
    cef_string_clear(&sw);
}

// --- life_span_handler: quit when browser closes ---

static void CEF_CALLBACK on_before_close(cef_life_span_handler_t* self, cef_browser_t* browser) {
    (void)self;
    browser->base.release(&browser->base);
    cef_quit_message_loop();
}

// --- static structs (single-window app) ---

static cef_app_t              g_app;
static cef_client_t           g_client;
static cef_life_span_handler_t g_life_span_handler;

static cef_life_span_handler_t* CEF_CALLBACK get_life_span_handler(cef_client_t* self) {
    (void)self;
    return &g_life_span_handler;
}

// --- bridge API ---

int cef_bridge_execute_process(int argc, char** argv) {
#ifdef _WIN32
    // Windows cef_main_args_t is { HINSTANCE instance; } — no argc/argv.
    (void)argc; (void)argv;
    cef_main_args_t args = { .instance = GetModuleHandle(NULL) };
#else
    cef_main_args_t args = { .argc = argc, .argv = argv };
#endif
    INIT_BASE(g_app);
    return cef_execute_process(&args, &g_app, NULL);
}

int cef_bridge_initialize(int argc, char** argv,
                          const char* framework_dir,
                          const char* resources_dir,
                          const char* locales_dir,
                          const char* subprocess_path) {
#ifdef _WIN32
    (void)argc; (void)argv;
    cef_main_args_t args = { .instance = GetModuleHandle(NULL) };
#else
    cef_main_args_t args = { .argc = argc, .argv = argv };
#endif
    INIT_BASE(g_app);
    INIT_BASE(g_client);
    INIT_BASE(g_life_span_handler);

    // app: inject command-line switches before CEF processes them
    g_app.on_before_command_line_processing = on_before_command_line_processing;

    // life_span_handler: quit when browser closes
    g_life_span_handler.on_before_close = on_before_close;

    // client: return life_span_handler
    g_client.get_life_span_handler = get_life_span_handler;

    cef_settings_t settings;
    memset(&settings, 0, sizeof(settings));
    settings.size = sizeof(settings);
    settings.no_sandbox = 1;

    if (framework_dir) {
        cef_string_from_utf8(framework_dir, strlen(framework_dir), &settings.framework_dir_path);
    }
    if (resources_dir) {
        cef_string_from_utf8(resources_dir, strlen(resources_dir), &settings.resources_dir_path);
    }
    if (locales_dir) {
        cef_string_from_utf8(locales_dir, strlen(locales_dir), &settings.locales_dir_path);
    }
    if (subprocess_path) {
        cef_string_from_utf8(subprocess_path, strlen(subprocess_path), &settings.browser_subprocess_path);
    }

    return cef_initialize(&args, &settings, &g_app, NULL);
}

int cef_bridge_create_browser(const char* url, int width, int height) {
    cef_window_info_t window_info;
    memset(&window_info, 0, sizeof(window_info));
#ifdef _WIN32
    // Windows requires .size and .style (cefcapi pattern). Without WS_VISIBLE
    // the browser host creates no top-level window.
    window_info.size = sizeof(window_info);
    window_info.style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_VISIBLE;
    window_info.bounds.x = CW_USEDEFAULT;
    window_info.bounds.y = CW_USEDEFAULT;
#endif
    window_info.bounds.width  = width;
    window_info.bounds.height = height;

    cef_browser_settings_t browser_settings;
    memset(&browser_settings, 0, sizeof(browser_settings));
    browser_settings.size = sizeof(browser_settings);

    cef_string_t url_str;
    memset(&url_str, 0, sizeof(url_str));
    cef_string_from_utf8(url, strlen(url), &url_str);

    int result = cef_browser_host_create_browser(
        &window_info, &g_client, &url_str, &browser_settings, NULL, NULL);

    cef_string_clear(&url_str);
    return result;
}

void cef_bridge_run_message_loop(void) {
    cef_run_message_loop();
}

void cef_bridge_quit_message_loop(void) {
    cef_quit_message_loop();
}

void cef_bridge_do_message_loop_work(void) {
    cef_do_message_loop_work();
}

void cef_bridge_shutdown(void) {
    cef_shutdown();
}
