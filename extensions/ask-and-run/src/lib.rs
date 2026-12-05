#[allow(dead_code)]
mod mozaic_ask_and_run {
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
mozaic_fold::fold!(folds::Scratches, mozaic_ask_and_run);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Scratcher, mozaic_ask_and_run);
