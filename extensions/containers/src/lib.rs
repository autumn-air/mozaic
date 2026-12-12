#[allow(dead_code)]
mod mozaic_containers {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "reactor")]
mod adapter;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod place;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod runtimes;
#[cfg(feature = "reactor")]
mod servers;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Placed, mozaic_containers);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Containers, mozaic_containers);
