#[cfg(feature = "folds")]
mod folds;
mod ran;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "folds")]
mod stream;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Terminal, mozaic_terminal);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Shells, mozaic_terminal);
