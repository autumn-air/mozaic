#[allow(dead_code)]
mod me_jot {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Notebook, me_jot);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Writer, me_jot);
