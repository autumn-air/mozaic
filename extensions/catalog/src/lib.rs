#[allow(dead_code)]
mod mozaic_catalog {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(feature = "reactor")]
mod about;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "folds")]
mod page;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "reactor")]
mod wit_docs;
#[cfg(feature = "folds")]
mod yours;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Catalog, mozaic_catalog);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Pages, mozaic_catalog);
