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
    cef_main_args_t args = { .argc = argc, .argv = argv };
    INIT_BASE(g_app);
    return cef_execute_process(&args, &g_app, NULL);
}

int cef_bridge_initialize(int argc, char** argv,
                          const char* framework_dir,
                          const char* resources_dir,
                          const char* locales_dir,
                          const char* subprocess_path) {
    cef_main_args_t args = { .argc = argc, .argv = argv };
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
