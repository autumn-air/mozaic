#[allow(dead_code)]
mod fixture_provider {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Provisions, fixture_provider);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Provider, fixture_provider);
