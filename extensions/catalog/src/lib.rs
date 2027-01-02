#[allow(dead_code)]
mod mozaic_catalog {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod about;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod adds;
#[cfg(feature = "reactor")]
mod asking;
#[cfg(feature = "reactor")]
mod fetching;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod folder;
#[cfg(feature = "folds")]
mod folds;
#[cfg(feature = "folds")]
mod gallery;
#[cfg(feature = "reactor")]
mod guide;
#[cfg(feature = "reactor")]
mod inbox;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod newer;
#[cfg(feature = "folds")]
mod offer;
#[cfg(feature = "folds")]
mod page;
#[cfg(feature = "reactor")]
mod panels;
#[cfg(feature = "reactor")]
mod parts;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod problems;
#[cfg(feature = "reactor")]
mod reactor;
#[cfg(feature = "folds")]
mod reads;
#[cfg(feature = "folds")]
mod replies;
#[cfg(feature = "reactor")]
mod rust_shapes;
#[cfg(feature = "folds")]
mod scripts;
#[cfg(feature = "reactor")]
mod showagent;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod showme;
#[cfg(any(feature = "folds", feature = "reactor"))]
#[cfg_attr(not(all(feature = "folds", feature = "reactor")), allow(dead_code))]
mod store;
#[cfg(feature = "folds")]
mod store_page;
#[cfg(feature = "folds")]
mod updates;
#[cfg(feature = "reactor")]
mod wit_docs;
#[cfg(feature = "folds")]
mod yours;

#[cfg(feature = "folds")]
mozaic_fold::fold!(folds::Catalog, mozaic_catalog);
#[cfg(feature = "reactor")]
mozaic_reactor::reactor!(reactor::Pages, mozaic_catalog);
