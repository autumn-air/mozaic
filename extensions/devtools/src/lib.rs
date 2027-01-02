#[allow(dead_code)]
mod mozaic_devtools {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

mod agent_only;
#[cfg(feature = "reactor")]
mod asked;
#[cfg(feature = "reactor")]
mod catchagent;
#[cfg(feature = "reactor")]
mod catchinbox;
#[cfg(feature = "reactor")]
mod catching;
#[cfg(feature = "reactor")]
mod catchingup;
#[cfg(feature = "reactor")]
mod catchrun;
#[cfg(feature = "reactor")]
mod changes;
#[cfg(feature = "reactor")]
mod checkout;
#[cfg(feature = "reactor")]
mod closedpr;
#[cfg(feature = "reactor")]
mod customizing;
#[cfg(feature = "folds")]
mod deploys;
#[cfg(feature = "reactor")]
mod feedback;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod listing;
mod names;
#[cfg(feature = "reactor")]
mod origin;
#[cfg(all(test, feature = "reactor"))]
mod outside_hooks;
#[cfg(feature = "reactor")]
mod progress;
#[cfg(feature = "reactor")]
mod pushing;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod reads;
#[cfg(feature = "reactor")]
mod replies;
#[cfg(feature = "reactor")]
mod reports;
#[cfg(feature = "reactor")]
mod sharing;
#[cfg(feature = "reactor")]
mod suggesting;
#[cfg(feature = "reactor")]
mod tooling;
#[cfg(feature = "reactor")]
mod update_inbox;
#[cfg(feature = "reactor")]
mod update_page;
#[cfg(feature = "reactor")]
mod updating;
#[cfg(feature = "reactor")]
mod watched;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Builds, mozaic_devtools);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Builder, mozaic_devtools);
