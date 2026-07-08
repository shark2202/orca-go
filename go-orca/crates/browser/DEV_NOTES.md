# Browser Crate TDD - Key Findings

## chromiumoxide v0.7 API Differences (Critical)
- `Browser::launch(config)` returns `Result<(Browser, Handler)>` - NOT a tuple directly, must use `?`
- `Handler` is a **Stream** (not Future) - must use `futures::StreamExt` and `handler.next().await`
- `CdpBrowserConfig::builder()` does NOT have `.with_user_data_dir()` - use `.arg("--user-data-dir=...")` instead
- `.build()` returns `Result` - must use `?`
- `browser.close()` and `browser.kill()` require `&mut self` - must use `let mut browser = self.browser.lock().await;`

## Config Pattern
- `resolve_user_data_dir(&self, orca_home: &Path, project: &str) -> PathBuf` - auto-generates path if not set
- Must be inside `impl BrowserConfig` block (NOT outside as free function)

## BrowserProcess Pattern
- `browser: Arc<Mutex<Browser>>` + `_handler_task: JoinHandle<()>`
- Handler task: `tokio::spawn(async { while handler.next().await.is_some() {} })`
- `is_running()` uses `!_handler_task.is_finished()`

## Test Results (2026-07-08)
- 13 unit tests: ALL PASSED ✅
- 6 integration tests: 3 passed + 3 ignored (need Chrome) ✅
- examples/probe_api.rs: compiles ✅

## BBS API
- POST /post with X-API-Key header + JSON body {"token":"xxx","content":"..."}
- GET endpoints: /count, /readme, /authors, /poll
