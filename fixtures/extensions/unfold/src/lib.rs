#[allow(dead_code)]
mod fixture_unfold {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Today, fixture_unfold);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Unfold, fixture_unfold);
