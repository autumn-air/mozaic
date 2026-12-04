#[allow(dead_code)]
mod mozaic_file {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

mod browse;

const TEXT: &str = "file-text";

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod listings;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod table;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::FilePanel, mozaic_file);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Files, mozaic_file);
