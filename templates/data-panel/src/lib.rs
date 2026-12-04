#[allow(dead_code)]
mod me_word_count {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Counts, me_word_count);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Counter, me_word_count);
