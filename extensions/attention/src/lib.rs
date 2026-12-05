#[allow(dead_code)]
mod mozaic_attention {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
mod kept;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Signals, mozaic_attention);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Attention, mozaic_attention);
