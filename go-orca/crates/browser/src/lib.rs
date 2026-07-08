//! browser crate — CDP-based browser automation via chromiumoxide
//!
//! Round 1: Browser lifecycle (launch/kill/version)
//! Round 2: Page navigation (goto/wait/url)
//! Round 3: Accessibility tree (snapshot/element-ref)
//! Round 4: Interaction (click/type/select)

pub mod error;
pub mod process;
pub mod config;
pub mod page;
pub mod snapshot;
pub mod interaction;

pub use error::BrowserError;
pub use process::BrowserProcess;
pub use config::BrowserConfig;
pub use page::Page;
pub use snapshot::{Snapshot, SnapshotNode, SnapshotOptions};
pub use interaction::{click, type_text, fill, resolve_backend_node_id};
