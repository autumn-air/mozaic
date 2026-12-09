#[allow(dead_code)]
mod mozaic_diagram {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "reactor")]
mod checks;
mod drawing;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "folds")]
mod graph;
#[cfg(feature = "reactor")]
mod reactor;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::DiagramPanel, mozaic_diagram);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Drawer, mozaic_diagram);
