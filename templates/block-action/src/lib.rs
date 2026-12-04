#[allow(dead_code)]
mod me_bookmarks {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Marks, me_bookmarks);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Marker, me_bookmarks);
