#[allow(dead_code)]
mod me_file_watch {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Changes, me_file_watch);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Watcher, me_file_watch);
