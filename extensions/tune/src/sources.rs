pub struct Index {
    pub url: &'static str,
    pub follow: &'static [&'static str],
}

pub const ARXIV_QUERIES: [&str; 2] = [
    "https://export.arxiv.org/api/query?search_query=all:%22agent+memory%22&sortBy=submittedDate&sortOrder=descending&max_results=6",
    "https://export.arxiv.org/api/query?search_query=all:%22coding+agents%22+AND+all:%22instruction+files%22&sortBy=submittedDate&sortOrder=descending&max_results=6",
];

pub const INDEXES: [Index; 5] = [
    Index {
        url: "https://www.anthropic.com/news",
        follow: &["/news/"],
    },
    Index {
        url: "https://www.anthropic.com/engineering",
        follow: &["/engineering/", "/research/"],
    },
    Index {
        url: "https://code.claude.com/docs/en/changelog",
        follow: &[],
    },
    Index {
        url: ARXIV_QUERIES[0],
        follow: &["/abs/"],
    },
    Index {
        url: ARXIV_QUERIES[1],
        follow: &["/abs/"],
    },
];

pub const ADDED_FOLLOW: &[&str] = &["/"];
pub const LINKS_PER_INDEX: usize = 6;
pub const ADDED_SITES_READ: usize = 8;
