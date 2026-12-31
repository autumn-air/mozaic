#[allow(dead_code)]
mod mozaic_git {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod following;
#[cfg(feature = "reactor")]
mod menu;
#[cfg(feature = "reactor")]
mod porcelain;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Repos, mozaic_git);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Git, mozaic_git);
