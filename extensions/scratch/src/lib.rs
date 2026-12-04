#[allow(dead_code)]
mod mozaic_scratch {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod http;
#[cfg(feature = "reactor")]
mod menus;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Scratches, mozaic_scratch);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Scratcher, mozaic_scratch);
