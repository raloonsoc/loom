use std::sync::Arc;

use loom_domain::{Share, ShareTarget};
use loom_subsonic::SubsonicError;
use rune::Tx;

use super::Shell;
use super::library::PageId;
use crate::background::{Change, Task};

pub(super) const LINK_COPIED: &str = "Share link copied to the clipboard.";
const SHARE_FAILED: &str = "Couldn't create a share link.";
const SHARES_TASK: &str = "loom-shares";
const CREATE_SHARE_TASK: &str = "loom-create-share";

pub(crate) struct Shares {
    pub(crate) list: Vec<Share>,
    available: bool,
    loading: Option<Task>,
    creating: Option<Task>,
}

impl Shares {
    pub(super) const fn new() -> Self {
        Self {
            list: Vec::new(),
            available: false,
            loading: None,
            creating: None,
        }
    }

    #[must_use]
    pub const fn available(&self) -> bool {
        self.available
    }

    fn finish_loading(&mut self, result: Result<Vec<Share>, SubsonicError>) {
        self.loading = None;
        match result {
            Ok(list) => {
                self.list = list;
                self.available = true;
            }
            Err(error) => tracing::debug!(%error, "the server does not share links"),
        }
    }
}

impl Default for Shares {
    fn default() -> Self {
        Self::new()
    }
}

impl Shell {
    pub(super) fn reload_shares(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            SHARES_TASK,
            move || library.shares(),
            move |shell, result, _| shell.finish_shares(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.shares.loading = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not check sharing support"),
        }
    }

    fn finish_shares(
        &mut self,
        owner: PageId,
        result: Result<Vec<Share>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.extras.shares.finish_loading(result);
        Change::Visible
    }

    pub fn create_share(&mut self, target: ShareTarget) {
        let Some((owner, library)) = self
            .browser()
            .filter(|browser| browser.extras.shares.available())
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            CREATE_SHARE_TASK,
            move || library.create_share(&target),
            move |shell, result, tx| shell.finish_creating_share(owner, result, tx),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.shares.creating = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not create a share link");
                self.show_notice(SHARE_FAILED);
            }
        }
    }

    fn finish_creating_share(
        &mut self,
        owner: PageId,
        result: Result<Option<Share>, SubsonicError>,
        tx: &mut Tx,
    ) -> Change {
        let created = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            let shares = &mut browser.extras.shares;
            shares.creating = None;
            match result {
                Ok(Some(share)) => {
                    let link = share.url.clone();
                    shares.list.push(share);
                    Ok(link)
                }
                Ok(None) => {
                    tracing::warn!("the server created a share without returning it");
                    Err(())
                }
                Err(error) => {
                    tracing::warn!(%error, "could not create a share link");
                    Err(())
                }
            }
        };
        match created {
            Ok(link) => {
                tx.copy(link);
                self.show_notice(LINK_COPIED);
            }
            Err(()) => self.show_notice(SHARE_FAILED),
        }
        Change::Visible
    }

    pub fn copy_share(&mut self, index: usize, tx: &mut Tx) {
        let Some(link) = self
            .browser()
            .and_then(|browser| browser.extras.shares.list.get(index))
            .map(|share| share.url.clone())
        else {
            return;
        };
        tx.copy(link);
        self.show_notice(LINK_COPIED);
    }
}

#[cfg(test)]
mod tests;
