#[allow(dead_code)]
mod mozaic_queue {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
mod page;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Queue, mozaic_queue);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Writer, mozaic_queue);
