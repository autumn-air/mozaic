#[allow(dead_code)]
mod mozaic_sticky {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "reactor")]
mod notes;
#[cfg(feature = "reactor")]
mod reactor;

const TEXT: &str = "note-text";
const COLORS: [&str; 9] = [
    "red", "orange", "yellow", "green", "teal", "cyan", "blue", "purple", "pink",
];

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Notes, mozaic_sticky);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Notes, mozaic_sticky);
