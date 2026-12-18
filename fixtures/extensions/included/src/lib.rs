#[allow(dead_code)]
mod fixture_included {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Page, fixture_included);
