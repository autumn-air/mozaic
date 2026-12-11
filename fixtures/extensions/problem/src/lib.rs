#[allow(dead_code)]
mod fixture_problem {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Broken, fixture_problem);
