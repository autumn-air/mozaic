#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Anthropic,
    Paper,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guarded {
    pub url: String,
    pub host: String,
    pub site: Site,
}

pub const URL_LIMIT: usize = 300;
const ANTHROPIC_SUBDOMAINS_OF: [&str; 1] = ["anthropic.com"];
const ANTHROPIC_HOSTS: [&str; 4] = [
    "claude.com",
    "docs.claude.com",
    "code.claude.com",
    "anthropic.com",
];
const GITHUB_HOSTS: [&str; 2] = ["github.com", "raw.githubusercontent.com"];
const GITHUB_OWNER: &str = "/anthropics/";
const PAPER_HOSTS: [&str; 8] = [
    "arxiv.org",
    "export.arxiv.org",
    "openreview.net",
    "aclanthology.org",
    "proceedings.neurips.cc",
    "proceedings.mlr.press",
    "jmlr.org",
    "dl.acm.org",
];
const LOCAL_ENDINGS: [&str; 5] = [".local", ".internal", ".lan", ".localhost", ".home.arpa"];

pub fn fixed_queries() -> &'static [&'static str] {
    &crate::sources::ARXIV_QUERIES
}

fn plain_host(host: &str) -> Option<String> {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.starts_with('-') {
        return None;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    let well_made = labels.iter().all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    });
    let top = labels[labels.len() - 1];
    let named = top.len() >= 2 && top.chars().all(|c| c.is_ascii_lowercase());
    let local = LOCAL_ENDINGS
        .iter()
        .any(|ending| host.ends_with(ending) || format!(".{host}") == *ending)
        || host == "localhost";
    (well_made && named && !local).then_some(host)
}

pub fn clean_host(input: &str) -> Option<String> {
    let typed = input.trim();
    let typed = typed
        .strip_prefix("https://")
        .or_else(|| typed.strip_prefix("HTTPS://"))
        .unwrap_or(typed);
    let typed = typed.strip_suffix('/').unwrap_or(typed);
    if typed.contains(['/', '?', '#', '@', ':', '%', ' ', '\\']) {
        return None;
    }
    plain_host(typed)
}

fn anthropic_host(host: &str) -> bool {
    ANTHROPIC_HOSTS.contains(&host)
        || ANTHROPIC_SUBDOMAINS_OF.iter().any(|base| {
            host.strip_suffix(base)
                .is_some_and(|rest| rest.ends_with('.'))
        })
}

fn site_of(host: &str, path: &str, added: &[String]) -> Option<Site> {
    if GITHUB_HOSTS.contains(&host) {
        return path
            .to_ascii_lowercase()
            .starts_with(GITHUB_OWNER)
            .then_some(Site::Anthropic);
    }
    if anthropic_host(host) {
        return Some(Site::Anthropic);
    }
    if PAPER_HOSTS.contains(&host) {
        return Some(Site::Paper);
    }
    added.iter().any(|each| each == host).then_some(Site::Added)
}

fn split(url: &str) -> Result<(String, String, Option<String>), String> {
    if url.len() > URL_LIMIT {
        return Err("the address is too long".to_owned());
    }
    if !url.chars().all(|c| c.is_ascii_graphic()) || url.contains('\\') {
        return Err("the address holds a space, a control, or a non-ASCII character".to_owned());
    }
    let lowered = url.to_ascii_lowercase();
    let rest = if lowered.starts_with("https://") {
        &url["https://".len()..]
    } else {
        return Err("only https addresses are read".to_owned());
    };
    let rest = rest.split('#').next().unwrap_or("");
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err("the address names a user".to_owned());
    }
    let host = match authority.rsplit_once(':') {
        Some((host, "443")) => host,
        Some(_) => return Err("the address names a port".to_owned()),
        None => authority,
    };
    if host.starts_with('[') {
        return Err("the address is an IP number".to_owned());
    }
    let (path, query) = match tail.split_once('?') {
        Some((path, query)) => (path, Some(query.to_owned())),
        None => (tail, None),
    };
    let path = if path.is_empty() { "/" } else { path };
    Ok((host.to_owned(), path.to_owned(), query))
}

fn dotted_path(path: &str) -> bool {
    path.split('/').any(|part| part == ".." || part == ".")
}

pub fn guard(url: &str, added: &[String]) -> Result<Guarded, String> {
    let (host, path, query) = split(url)?;
    if query.is_some() {
        return Err("the address has a query".to_owned());
    }
    if path.contains('%') || dotted_path(&path) {
        return Err("the address has an encoded or relative path".to_owned());
    }
    let host = plain_host(&host).ok_or_else(|| "the host isn't a public name".to_owned())?;
    let site = site_of(&host, &path, added)
        .ok_or_else(|| format!("{host} isn't a site Tune-ups may read"))?;
    Ok(Guarded {
        url: format!("https://{host}{path}"),
        host,
        site,
    })
}

pub fn guard_fixed(url: &str, added: &[String]) -> Result<Guarded, String> {
    if fixed_queries().contains(&url) {
        let (host, path, _) = split(url)?;
        let host = plain_host(&host).ok_or_else(|| "the host isn't a public name".to_owned())?;
        let site = site_of(&host, &path, added)
            .ok_or_else(|| format!("{host} isn't a site Tune-ups may read"))?;
        return Ok(Guarded {
            url: url.to_owned(),
            host,
            site,
        });
    }
    guard(url, added)
}

pub fn private_ip(ip: &str) -> bool {
    let ip = ip.trim().trim_start_matches('[').trim_end_matches(']');
    if ip.is_empty() {
        return false;
    }
    if let Ok(v4) = ip.parse::<std::net::Ipv4Addr>() {
        return v4.is_private()
            || v4.is_loopback()
            || v4.is_link_local()
            || v4.is_unspecified()
            || v4.is_broadcast()
            || v4.octets()[0] == 0
            || (v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]));
    }
    if let Ok(v6) = ip.parse::<std::net::Ipv6Addr>() {
        if let Some(mapped) = v6.to_ipv4_mapped() {
            return private_ip(&mapped.to_string());
        }
        let first = v6.segments()[0];
        return v6.is_loopback()
            || v6.is_unspecified()
            || (first & 0xfe00) == 0xfc00
            || (first & 0xffc0) == 0xfe80;
    }
    true
}

pub fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let lowered = href.to_ascii_lowercase();
    if let Some(rest) = lowered.strip_prefix("http://") {
        return Some(format!("https://{}", &href[href.len() - rest.len()..]));
    }
    if lowered.starts_with("https://") {
        return Some(href.to_owned());
    }
    if lowered.contains(':') && !lowered.starts_with('/') {
        return None;
    }
    let after = &base["https://".len()..];
    let host = &after[..after.find('/').unwrap_or(after.len())];
    if let Some(rest) = href.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    if href.starts_with('/') {
        return Some(format!("https://{host}{href}"));
    }
    let directory = base
        .rsplit_once('/')
        .map_or(base, |(directory, _)| directory);
    Some(format!("{directory}/{href}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(url: &str) -> bool {
        guard(url, &[]).is_err()
    }

    #[test]
    fn only_https_on_listed_hosts_with_a_plain_path_passes_and_the_address_is_normalized() {
        let ok = guard("HTTPS://WWW.Anthropic.com/news/a-b#top", &[]).unwrap();
        assert_eq!(ok.url, "https://www.anthropic.com/news/a-b");
        assert_eq!(ok.site, Site::Anthropic);
        assert_eq!(
            guard("https://anthropic.com./news", &[]).unwrap().host,
            "anthropic.com"
        );
        assert_eq!(
            guard("https://arxiv.org:443/abs/2401.00001", &[])
                .unwrap()
                .site,
            Site::Paper
        );
        assert_eq!(
            guard("https://code.claude.com", &[]).unwrap().url,
            "https://code.claude.com/"
        );
        assert!(
            guard(
                "https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md",
                &[]
            )
            .is_ok()
        );
        assert!(
            guard(
                "https://raw.githubusercontent.com/anthropics/x/main/a.md",
                &[]
            )
            .is_ok()
        );
    }

    #[test]
    fn lookalike_hosts_userinfo_ports_schemes_and_queries_fail() {
        for url in [
            "https://anthropic.com.evil.com/news",
            "https://evilanthropic.com/",
            "https://anthropic.com@evil.com/",
            "https://evil.com@anthropic.com/",
            "https://evil.com#@anthropic.com/",
            "https://anthropic.com:8443/",
            "https://anthropic.com:80/",
            "http://www.anthropic.com/news",
            "ftp://anthropic.com/",
            "//anthropic.com/",
            "https://notclaude.com/",
            "https://x.claude.com/",
            "https://www.anthropic.com/news?x=1",
            "https://github.com/evil/repo",
            "https://github.com/anthropics-evil/repo",
            "https://raw.githubusercontent.com/other/x/main/a.md",
            "https://arxiv.org.evil.com/abs/1",
            "https://www.anthropic.com/%2e%2e/secret",
            "https://www.anthropic.com/a/../b",
            "https://www.anthropic.com/a b",
            "https://www.anthropic.com\\@evil.com/",
            "https://www.anthropic.com/\u{202e}x",
        ] {
            assert!(refused(url), "{url} should be refused");
        }
    }

    #[test]
    fn ip_numbers_local_names_and_one_label_hosts_fail_even_when_added() {
        let added: Vec<String> = Vec::new();
        for url in [
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://[2001:db8::1]/",
            "https://2130706433/",
            "https://0x7f.0.0.1/",
            "https://127.1/",
            "https://localhost/",
            "https://intranet/",
            "https://printer.local/",
            "https://wiki.internal/",
            "https://nas.lan/",
        ] {
            assert!(guard(url, &added).is_err(), "{url} should be refused");
        }
        for typed in [
            "127.0.0.1",
            "localhost",
            "wiki.internal",
            "a b.com",
            "evil.com/x",
            "u@evil.com",
            "evil.com:8080",
            "[::1]",
            "-a.com",
            "a..com",
        ] {
            assert_eq!(clean_host(typed), None, "{typed}");
        }
    }

    #[test]
    fn an_added_site_is_read_by_its_exact_host_only() {
        let added = vec!["blog.example.org".to_owned()];
        assert_eq!(
            guard("https://blog.example.org/post", &added).unwrap().site,
            Site::Added
        );
        assert!(guard("https://example.org/post", &added).is_err());
        assert!(guard("https://x.blog.example.org/post", &added).is_err());
        assert!(guard("https://blog.example.org.evil.com/", &added).is_err());
        assert_eq!(
            clean_host(" https://Blog.Example.org/ "),
            Some("blog.example.org".to_owned())
        );
        assert_eq!(
            clean_host("blog.example.org."),
            Some("blog.example.org".to_owned())
        );
    }

    #[test]
    fn only_the_fixed_queries_may_carry_a_query() {
        for query in fixed_queries() {
            assert_eq!(guard_fixed(query, &[]).unwrap().site, Site::Paper);
            assert!(guard(query, &[]).is_err());
        }
        let edited = format!("{}&x=1", fixed_queries()[0]);
        assert!(guard_fixed(&edited, &[]).is_err());
        assert!(
            guard_fixed(
                "https://export.arxiv.org/api/query?search_query=all:secret",
                &[]
            )
            .is_err()
        );
    }

    #[test]
    fn private_and_loopback_numbers_are_told_from_public_ones() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.0.5",
            "172.16.0.1",
            "169.254.1.1",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "::ffff:10.0.0.1",
            "[::1]",
            "nonsense",
        ] {
            assert!(private_ip(ip), "{ip}");
        }
        for ip in ["", "160.79.104.10", "151.101.1.1", "2606:4700::1"] {
            assert!(!private_ip(ip), "{ip}");
        }
    }

    #[test]
    fn links_are_resolved_against_their_page_and_a_plain_http_one_is_upgraded() {
        let base = "https://www.anthropic.com/news";
        assert_eq!(
            resolve(base, "/news/a").as_deref(),
            Some("https://www.anthropic.com/news/a")
        );
        assert_eq!(
            resolve(base, "http://arxiv.org/abs/1").as_deref(),
            Some("https://arxiv.org/abs/1")
        );
        assert_eq!(
            resolve(base, "//claude.com/x").as_deref(),
            Some("https://claude.com/x")
        );
        assert_eq!(
            resolve(base, "b").as_deref(),
            Some("https://www.anthropic.com/b")
        );
        assert_eq!(resolve(base, "mailto:a@b.c"), None);
        assert_eq!(resolve(base, "javascript:alert(1)"), None);
        assert_eq!(resolve(base, "#top"), None);
    }
}
