//! Heading ids: the rule is the core's ([`heading_id`]); here, unique within a page.

use std::collections::HashSet;

pub use agent_tale_core::heading_id;

/// Ids given so far in one page: a repeat gets `-1`, then `-2`, and so on.
#[derive(Default)]
pub(crate) struct Ids {
    used: HashSet<String>,
}

impl Ids {
    pub(crate) fn unique(&mut self, text: &str) -> String {
        let base = heading_id(text);
        let mut id = base.clone();
        let mut n = 0;
        while self.used.contains(&id) {
            n += 1;
            id = format!("{base}-{n}");
        }
        self.used.insert(id.clone());
        id
    }
}
