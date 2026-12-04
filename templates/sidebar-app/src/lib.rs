#[allow(dead_code)]
mod me_branch_notes {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Notes, me_branch_notes);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Noter, me_branch_notes);
