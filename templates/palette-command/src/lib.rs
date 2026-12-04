#[allow(dead_code)]
mod me_snippet_jar {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Jar, me_snippet_jar);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Keeper, me_snippet_jar);
