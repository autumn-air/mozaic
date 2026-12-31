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
mod fetch;
#[cfg(feature = "reactor")]
mod files;
mod findings;
#[cfg(feature = "folds")]
mod flips;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod habits;
mod ideas;
#[cfg(feature = "reactor")]
mod ideascheck;
mod impact;
#[cfg(feature = "reactor")]
mod inventory;
mod ledger;
#[cfg(feature = "reactor")]
mod modelcheck;
mod models;
#[cfg(feature = "folds")]
mod names;
#[cfg(feature = "reactor")]
mod noticing;
mod outcomes;
#[cfg(feature = "folds")]
mod page;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod research;
#[cfg(feature = "reactor")]
mod review;
#[cfg(feature = "folds")]
mod rooms;
#[cfg(all(test, feature = "folds"))]
mod saved_tests;
#[cfg(feature = "reactor")]
mod scriptfix;
#[cfg(feature = "reactor")]
mod shelf;
#[cfg(feature = "reactor")]
mod sites;
#[cfg(feature = "reactor")]
mod sources;
mod tidy;
#[cfg(feature = "folds")]
mod trouble;
#[cfg(feature = "reactor")]
mod urlguard;
mod usage;
#[cfg(feature = "reactor")]
mod usagecheck;
mod words;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Tuning, mozaic_tune);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Tuner, mozaic_tune);
