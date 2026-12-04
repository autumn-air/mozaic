#[allow(dead_code)]
mod me_command_log {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Log, me_command_log);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Logger, me_command_log);
