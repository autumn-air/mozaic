#[allow(dead_code)]
mod mozaic_web {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Page, mozaic_web);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Web, mozaic_web);
