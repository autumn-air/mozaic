#[allow(dead_code)]
mod mozaic_tune {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

mod checks;
#[cfg(feature = "reactor")]
mod cli;
#[cfg(feature = "folds")]
mod counting;
#[cfg(feature = "reactor")]
mod daily;
#[cfg(feature = "reactor")]
mod files;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod habits;
#[allow(dead_code)]
mod ideas;
#[cfg(feature = "reactor")]
#[allow(dead_code)]
mod ideascheck;
#[cfg(feature = "reactor")]
mod inventory;
mod ledger;
#[cfg(feature = "reactor")]
mod modelcheck;
mod models;
#[cfg(feature = "reactor")]
mod noticing;
#[cfg(feature = "folds")]
mod page;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod review;
#[cfg(feature = "folds")]
mod trouble;
mod usage;
#[cfg(feature = "reactor")]
mod usagecheck;
mod words;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Tuning, mozaic_tune);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Tuner, mozaic_tune);
