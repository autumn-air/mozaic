#[allow(dead_code)]
mod mozaic_workspace {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "reactor")]
mod compose;
#[cfg(feature = "reactor")]
mod folders;
#[cfg(feature = "folds")]
mod folds;
mod menu;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "folds")]
mod suggest;
#[cfg(feature = "reactor")]
mod templates;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Pool, mozaic_workspace);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Pool, mozaic_workspace);
