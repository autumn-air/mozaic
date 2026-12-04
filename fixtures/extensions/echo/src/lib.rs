#[allow(dead_code)]
mod fixture_echo {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Echoes, fixture_echo);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Echo, fixture_echo);
