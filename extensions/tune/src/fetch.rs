use std::path::Path;

use mozaic_reactor::Output;

use crate::mozaic_tune::SourceNote;
use crate::sources::{ADDED_FOLLOW, ADDED_SITES_READ, INDEXES, LINKS_PER_INDEX};
use crate::urlguard::{self, Guarded, Site};
use crate::words::{cap, neutralize};

pub const PAGE_CHARS: usize = 8_000;
pub const RUN_CHARS: usize = 60_000;
pub const MAX_REDIRECTS: usize = 3;
pub const MAX_FETCHES: usize = 40;
pub const MAX_BYTES: u64 = 2_000_000;
pub const MAX_SECONDS: &str = "20";
pub const AGENT: &str = "Mozaic-Tune-ups";
const MARK: &str = "MOZAIC ";
const HREF_LIMIT: usize = 500;
const NOTE_LIMIT: usize = 80;
const SKIPPED_ENDINGS: [&str; 12] = [
    ".pdf", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", ".css", ".js", ".ico", ".zip", ".xml",
];

pub trait Getter {
    async fn get(&self, arguments: Vec<String>) -> Output;
}

pub struct Curl<'a> {
    pub folder: &'a Path,
}

impl Getter for Curl<'_> {
    async fn get(&self, arguments: Vec<String>) -> Output {
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let command =
            mozaic_reactor::Command::new("curl", &arguments, &self.folder.display().to_string());
        mozaic_reactor::Process::run(&command).await
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub n: u32,
    pub url: String,
    pub host: String,
    pub site: Site,
    pub text: String,
    pub fetched: String,
}

#[derive(Debug, Default)]
pub struct Pages {
    pub pages: Vec<Page>,
    pub read: Vec<SourceNote>,
}

pub fn curl_arguments(url: &str, out: &Path) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "-q",
        "--silent",
        "--show-error",
        "--proto",
        "=https",
        "--max-time",
        MAX_SECONDS,
        "--max-filesize",
    ]
    .iter()
    .map(|each| (*each).to_owned())
    .collect();
    arguments.push(MAX_BYTES.to_string());
    for each in [
        "--user-agent",
        AGENT,
        "--output",
        &out.display().to_string(),
        "--write-out",
        &format!("{MARK}%{{http_code}} %{{remote_ip}} %{{redirect_url}}\\n"),
        "--url",
        url,
    ] {
        arguments.push(each.to_owned());
    }
    arguments
}

#[derive(Debug, PartialEq)]
struct Reply {
    status: u16,
    remote_ip: String,
    redirect: String,
}

fn reply_of(output: &Output) -> Option<Reply> {
    let line = output
        .lines
        .iter()
        .rev()
        .find_map(|line| line.strip_prefix(MARK))?;
    let mut parts = line.splitn(3, ' ');
    Some(Reply {
        status: parts.next()?.trim().parse().ok()?,
        remote_ip: parts.next()?.trim().to_owned(),
        redirect: parts.next().unwrap_or("").trim().to_owned(),
    })
}

fn short(reason: &str) -> String {
    cap(&neutralize(reason.trim()), NOTE_LIMIT)
}

struct Body {
    guarded: Guarded,
    raw: String,
}

struct Budget {
    fetches: usize,
    chars: usize,
}

async fn fetch_one<G: Getter>(
    getter: &G,
    folder: &Path,
    first: Guarded,
    added: &[String],
    budget: &mut Budget,
) -> Result<Body, String> {
    let mut at = first;
    for hop in 0..=MAX_REDIRECTS {
        if budget.fetches >= MAX_FETCHES {
            return Err("read enough pages for one run".to_owned());
        }
        budget.fetches += 1;
        let out = folder.join(format!("page-{}.body", budget.fetches));
        let _ = std::fs::remove_file(&out);
        let output = getter.get(curl_arguments(&at.url, &out)).await;
        let reply = reply_of(&output);
        let body = std::fs::read(&out);
        let _ = std::fs::remove_file(&out);
        let Some(reply) = reply else {
            return Err(match output.code {
                Some(code) => format!("curl stopped with {code}"),
                None => "curl didn't answer".to_owned(),
            });
        };
        if urlguard::private_ip(&reply.remote_ip) && !reply.remote_ip.is_empty() {
            return Err("answered from a private address".to_owned());
        }
        if (300..400).contains(&reply.status) {
            if reply.redirect.is_empty() {
                return Err("redirected nowhere".to_owned());
            }
            if hop == MAX_REDIRECTS {
                return Err("too many redirects".to_owned());
            }
            let target = urlguard::resolve(&at.url, &reply.redirect)
                .ok_or_else(|| "redirected somewhere unreadable".to_owned())?;
            at = urlguard::guard(&target, added).map_err(|why| format!("redirect: {why}"))?;
            continue;
        }
        if reply.status != 200 {
            return Err(format!("status {}", reply.status));
        }
        if reply.remote_ip.is_empty() {
            return Err("no address answered".to_owned());
        }
        let bytes = body.map_err(|_| "no page came back".to_owned())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("the page was too large".to_owned());
        }
        return Ok(Body {
            guarded: at,
            raw: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    Err("too many redirects".to_owned())
}

fn decoded(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

pub fn plain_text(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut text = String::with_capacity(html.len() / 2);
    let mut at = 0;
    while let Some(found) = lower[at..].find('<') {
        let start = at + found;
        text.push_str(&html[at..start]);
        let rest = &lower[start..];
        if rest.starts_with("<!--") {
            match rest.find("-->") {
                Some(end) => at = start + end + 3,
                None => return decoded(&text),
            }
            text.push(' ');
            continue;
        }
        let block = ["<script", "<style"]
            .iter()
            .find(|name| rest.starts_with(**name))
            .map(|name| format!("</{}", &name[1..]));
        if let Some(closer) = block {
            match rest.find(&closer) {
                Some(end) => at = start + end,
                None => return decoded(&text),
            }
        }
        match lower[at.max(start)..].find('>') {
            Some(end) => at = at.max(start) + end + 1,
            None => return decoded(&text),
        }
        text.push(' ');
    }
    text.push_str(&html[at..]);
    decoded(&text)
}

pub fn fenced_text(html: &str, limit: usize) -> String {
    let flat = neutralize(&plain_text(html));
    let squeezed = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    cap(&squeezed, limit)
}

pub fn hrefs(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(index) = lower[at..].find("href=") {
        let start = at + index + "href=".len();
        at = start;
        let Some(quote) = html[start..].chars().next() else {
            break;
        };
        if quote != '"' && quote != '\'' {
            continue;
        }
        let value = &html[start + 1..];
        let Some(end) = value.find(quote) else {
            break;
        };
        if end <= HREF_LIMIT {
            found.push(decoded(&value[..end]));
        }
        at = start + 1 + end;
    }
    found
}

pub fn followed(
    page: &Guarded,
    html: &str,
    follow: &[&str],
    added: &[String],
    already: &[String],
) -> Vec<Guarded> {
    let mut links: Vec<Guarded> = Vec::new();
    for href in hrefs(html) {
        if links.len() == LINKS_PER_INDEX {
            break;
        }
        let Some(target) = urlguard::resolve(&page.url, &href) else {
            continue;
        };
        let Ok(guarded) = urlguard::guard(&target, added) else {
            continue;
        };
        let path = &guarded.url["https://".len() + guarded.host.len()..];
        let lowered = path.to_ascii_lowercase();
        let wanted = follow.iter().any(|prefix| lowered.starts_with(prefix))
            && path.len() > 1
            && !SKIPPED_ENDINGS.iter().any(|end| lowered.ends_with(end));
        let same = guarded.host == page.host || guarded.site != Site::Added;
        if wanted
            && same
            && guarded.url != page.url
            && !already.contains(&guarded.url)
            && !links.iter().any(|each| each.url == guarded.url)
        {
            links.push(guarded);
        }
    }
    links
}

struct Run<'a, G> {
    getter: &'a G,
    folder: &'a Path,
    added: &'a [String],
    day: &'a str,
    budget: Budget,
    out: Pages,
}

impl<G: Getter> Run<'_, G> {
    fn note(&mut self, host: &str, status: &str) {
        self.out.read.push(SourceNote {
            host: host.to_owned(),
            status: status.to_owned(),
        });
    }

    fn has(&self, url: &str) -> bool {
        self.out.pages.iter().any(|page| page.url == url)
    }

    async fn page(&mut self, wanted: Result<Guarded, String>) -> Option<(Guarded, String)> {
        let first = match wanted {
            Ok(first) => first,
            Err(why) => {
                self.note("refused", &short(&why));
                return None;
            }
        };
        if self.budget.chars >= RUN_CHARS {
            self.note(&first.host, "left for the next run");
            return None;
        }
        let host = first.host.clone();
        match fetch_one(
            self.getter,
            self.folder,
            first,
            self.added,
            &mut self.budget,
        )
        .await
        {
            Ok(body) => {
                if self.has(&body.guarded.url) {
                    return None;
                }
                let room = RUN_CHARS - self.budget.chars;
                let text = fenced_text(&body.raw, PAGE_CHARS.min(room));
                self.budget.chars += text.chars().count();
                self.out.pages.push(Page {
                    n: self.out.pages.len() as u32 + 1,
                    url: body.guarded.url.clone(),
                    host: body.guarded.host.clone(),
                    site: body.guarded.site,
                    text,
                    fetched: self.day.to_owned(),
                });
                self.note(&body.guarded.host, "read");
                Some((body.guarded, body.raw))
            }
            Err(why) => {
                self.note(&host, &short(&why));
                None
            }
        }
    }

    async fn index(&mut self, first: Result<Guarded, String>, follow: &[&str]) {
        let Some((guarded, raw)) = self.page(first).await else {
            return;
        };
        if follow.is_empty() {
            return;
        }
        let already: Vec<String> = self.out.pages.iter().map(|page| page.url.clone()).collect();
        for link in followed(&guarded, &raw, follow, self.added, &already) {
            self.page(Ok(link)).await;
        }
    }
}

pub async fn read_all<G: Getter>(getter: &G, folder: &Path, added: &[String], day: &str) -> Pages {
    let mut reading = Run {
        getter,
        folder,
        added,
        day,
        budget: Budget {
            fetches: 0,
            chars: 0,
        },
        out: Pages::default(),
    };
    for index in &INDEXES {
        reading
            .index(urlguard::guard_fixed(index.url, added), index.follow)
            .await;
    }
    for host in added.iter().take(ADDED_SITES_READ) {
        let url = format!("https://{host}/");
        reading
            .index(urlguard::guard(&url, added), ADDED_FOLLOW)
            .await;
    }
    reading.out
}

#[cfg(test)]
pub mod fake {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use super::*;

    const SCRIPT: &str = "#!/bin/sh\nurl=''\nout=''\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --url) url=\"$2\"; shift;;\n    --output) out=\"$2\"; shift;;\n  esac\n  shift\ndone\nkey=$(printf %s \"$url\" | tr -c 'A-Za-z0-9' '_')\nprintf '%s\\n' \"$url\" >> \"$FAKE/log\"\nif [ -f \"$FAKE/$key.meta\" ]; then\n  [ -f \"$FAKE/$key.body\" ] && cp \"$FAKE/$key.body\" \"$out\"\n  printf 'MOZAIC %s\\n' \"$(cat \"$FAKE/$key.meta\")\"\nelse\n  exit 22\nfi\n";

    pub struct Fake {
        pub dir: tempfile::TempDir,
        pub calls: RefCell<Vec<Vec<String>>>,
    }

    pub fn key(url: &str) -> String {
        url.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }

    impl Fake {
        pub fn new() -> Fake {
            let dir = tempfile::tempdir().unwrap();
            let script = dir.path().join("curl");
            std::fs::write(&script, SCRIPT).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            Fake {
                dir,
                calls: RefCell::new(Vec::new()),
            }
        }

        pub fn page(&self, url: &str, ip: &str, body: &str) {
            self.answer(url, &format!("200 {ip} "), Some(body));
        }

        pub fn redirect(&self, url: &str, to: &str) {
            self.answer(url, &format!("302 93.184.216.34 {to}"), None);
        }

        pub fn answer(&self, url: &str, meta: &str, body: Option<&str>) {
            let name = key(url);
            std::fs::write(self.dir.path().join(format!("{name}.meta")), meta).unwrap();
            if let Some(body) = body {
                std::fs::write(self.dir.path().join(format!("{name}.body")), body).unwrap();
            }
        }

        pub fn fetched(&self) -> Vec<String> {
            std::fs::read_to_string(self.dir.path().join("log"))
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        }

        pub fn folder(&self) -> PathBuf {
            let folder = self.dir.path().join("work");
            std::fs::create_dir_all(&folder).unwrap();
            folder
        }

        pub fn path(&self) -> &Path {
            self.dir.path()
        }

        pub fn script(&self) -> PathBuf {
            self.dir.path().join("curl")
        }
    }

    impl Getter for Fake {
        async fn get(&self, arguments: Vec<String>) -> Output {
            self.calls.borrow_mut().push(arguments.clone());
            let result = std::process::Command::new(self.script())
                .args(&arguments)
                .env("FAKE", self.dir.path())
                .output()
                .unwrap();
            Output {
                code: result.status.code(),
                lines: String::from_utf8_lossy(&result.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::fake::Fake;
    use super::*;

    const IP: &str = "160.79.104.10";
    const NEWS: &str = "https://www.anthropic.com/news";

    fn read(fake: &Fake, added: &[String]) -> Pages {
        block_on(read_all(fake, &fake.folder(), added, "2026-12-14"))
    }

    fn only_news(fake: &Fake) {
        for index in INDEXES.iter().skip(1) {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
    }

    #[test]
    fn curl_gets_its_address_after_url_and_never_follows_or_sends_anything_of_ours() {
        let arguments = curl_arguments("-oops", Path::new("/tmp/x"));
        assert_eq!(arguments[0], "-q");
        assert_eq!(arguments[arguments.len() - 2..], ["--url", "-oops"]);
        for banned in [
            "--location",
            "-L",
            "--cookie",
            "-b",
            "--referer",
            "-e",
            "--header",
            "-H",
            "--user",
            "-u",
            "--data",
            "-d",
        ] {
            assert!(!arguments.iter().any(|each| each == banned), "{banned}");
        }
        let proto = arguments.iter().position(|each| each == "--proto").unwrap();
        assert_eq!(arguments[proto + 1], "=https");
        assert!(arguments.contains(&"--max-time".to_owned()));
        assert!(arguments.contains(&"--max-filesize".to_owned()));
        assert!(arguments.contains(&AGENT.to_owned()));
    }

    #[test]
    fn a_page_is_turned_into_plain_fenced_text_with_scripts_comments_and_tags_gone() {
        let html = "<html><head><style>p{x:y}</style><script>alert('<b>')</script></head><body><!-- hidden <b> --><h1>Hi &amp; bye</h1><p>one</p>  <p>two &lt;/page&gt;</p></body></html>";
        let text = fenced_text(html, 1000);
        assert_eq!(text, "Hi & bye one two ‹/page›");
        assert!(!text.contains('<') && !text.contains('>'));
    }

    #[test]
    fn an_unclosed_tag_script_or_comment_drops_the_rest_and_a_huge_page_is_cut() {
        assert_eq!(fenced_text("a <script>never closes b", 100), "a");
        assert_eq!(fenced_text("a <!-- never closes b", 100), "a");
        assert_eq!(fenced_text("a <b never closes", 100), "a");
        let long = format!("<p>{}</p>", "word ".repeat(5000));
        assert!(fenced_text(&long, PAGE_CHARS).chars().count() <= PAGE_CHARS + 1);
        let nested = "<".repeat(100_000);
        assert_eq!(fenced_text(&nested, 100), "");
    }

    #[test]
    fn links_are_taken_from_href_values_only() {
        let html = "<a href=\"/news/a\">x</a> <a HREF='/news/b'>y</a> <a href=/news/c>z</a> <a href=\"/news/a&amp;b\">w</a>";
        assert_eq!(hrefs(html), ["/news/a", "/news/b", "/news/a&b"]);
    }

    #[test]
    fn an_index_is_read_and_at_most_six_of_its_matching_same_host_links_are_followed() {
        let fake = Fake::new();
        only_news(&fake);
        let mut html = String::from(
            "<a href=\"/careers\">c</a><a href=\"https://evil.com/news/x\">e</a><a href=\"https://user@www.anthropic.com/news/u\">u</a><a href=\"javascript:alert(1)\">j</a><a href=\"/news/photo.png\">p</a>",
        );
        for n in 0..9 {
            html.push_str(&format!("<a href=\"/news/post-{n}\">post</a>"));
            fake.page(
                &format!("{NEWS}/post-{n}"),
                IP,
                &format!("<p>Post {n} Nov 2, 2026</p>"),
            );
        }
        fake.page(NEWS, IP, &html);
        let pages = read(&fake, &[]);
        let urls: Vec<&str> = pages.pages.iter().map(|page| page.url.as_str()).collect();
        assert_eq!(urls.len(), 7, "{urls:?}");
        assert_eq!(urls[0], NEWS);
        assert_eq!(urls[1], format!("{NEWS}/post-0"));
        assert_eq!(pages.pages[2].n, 3);
        assert!(fake.fetched().iter().all(|url| !url.contains("evil")
            && !url.contains("careers")
            && !url.contains("user@")));
        assert!(pages.pages[1].text.contains("Post 0 Nov 2, 2026"));
        assert!(
            pages
                .read
                .iter()
                .any(|note| note.status == "read" && note.host == "www.anthropic.com")
        );
    }

    #[test]
    fn a_redirect_is_guarded_at_every_step_and_there_are_at_most_three() {
        let fake = Fake::new();
        only_news(&fake);
        fake.redirect(NEWS, "https://anthropic.com.evil.com/x");
        let pages = read(&fake, &[]);
        assert!(pages.pages.is_empty());
        assert!(!fake.fetched().iter().any(|url| url.contains("evil")));
        assert!(
            pages
                .read
                .iter()
                .any(|note| note.status.starts_with("redirect:"))
        );

        let fake = Fake::new();
        only_news(&fake);
        fake.redirect(NEWS, "https://www.anthropic.com/a");
        fake.redirect("https://www.anthropic.com/a", "/b");
        fake.redirect("https://www.anthropic.com/b", "https://www.anthropic.com/c");
        fake.page("https://www.anthropic.com/c", IP, "<p>ok</p>");
        let pages = read(&fake, &[]);
        assert_eq!(pages.pages[0].url, "https://www.anthropic.com/c");

        let fake = Fake::new();
        only_news(&fake);
        fake.redirect(NEWS, "https://www.anthropic.com/a");
        fake.redirect("https://www.anthropic.com/a", "/b");
        fake.redirect("https://www.anthropic.com/b", "/c");
        fake.redirect("https://www.anthropic.com/c", "/d");
        fake.page("https://www.anthropic.com/d", IP, "<p>ok</p>");
        let pages = read(&fake, &[]);
        assert!(pages.pages.is_empty());
        assert!(
            pages
                .read
                .iter()
                .any(|note| note.status == "too many redirects")
        );
        assert!(
            !fake
                .fetched()
                .contains(&"https://www.anthropic.com/d".to_owned())
        );
    }

    #[test]
    fn a_page_from_a_private_address_is_dropped_even_for_a_site_she_added() {
        let fake = Fake::new();
        only_news(&fake);
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        fake.page(
            "https://wiki.example.org/",
            "10.0.0.7",
            "<p>secret wiki Dec 1, 2026</p>",
        );
        let pages = read(&fake, &["wiki.example.org".to_owned()]);
        assert!(pages.pages.is_empty());
        assert!(pages.read.iter().any(|note| note.host == "wiki.example.org"
            && note.status == "answered from a private address"));
    }

    #[test]
    fn a_failed_page_is_noted_and_skipped_and_a_run_reads_at_most_sixty_thousand_characters() {
        let fake = Fake::new();
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        for (index, prefix) in [
            (NEWS, "news"),
            ("https://www.anthropic.com/engineering", "engineering"),
        ] {
            let mut html = String::new();
            for n in 0..6 {
                html.push_str(&format!("<a href=\"/{prefix}/p{n}\">p</a>"));
                let page = format!("https://www.anthropic.com/{prefix}/p{n}");
                fake.page(&page, IP, &format!("<p>{}</p>", "x ".repeat(20_000)));
            }
            fake.page(index, IP, &html);
        }
        fake.answer(
            "https://code.claude.com/docs/en/changelog",
            "500 160.79.104.10 ",
            Some("oops"),
        );
        let pages = read(&fake, &[]);
        let total: usize = pages
            .pages
            .iter()
            .map(|page| page.text.chars().count())
            .sum();
        assert!(total <= RUN_CHARS + 1, "{total}");
        assert!(total > RUN_CHARS - 2 * PAGE_CHARS);
        assert!(
            pages
                .pages
                .iter()
                .all(|page| page.text.chars().count() <= PAGE_CHARS + 1)
        );
        assert!(
            pages
                .read
                .iter()
                .any(|note| note.status == "left for the next run")
        );
    }

    #[test]
    fn a_page_that_errors_or_is_not_there_is_noted_by_host_and_skipped() {
        let fake = Fake::new();
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        fake.answer(NEWS, "500 160.79.104.10 ", Some("oops"));
        let engineering = "https://www.anthropic.com/engineering";
        fake.answer(engineering, "200 160.79.104.10 ", None);
        std::fs::remove_file(fake.path().join(format!("{}.body", fake::key(engineering)))).unwrap();
        let pages = read(&fake, &[]);
        assert!(pages.pages.is_empty());
        let said: Vec<&str> = pages.read.iter().map(|note| note.status.as_str()).collect();
        assert_eq!(said[0], "status 500");
        assert_eq!(said[1], "no page came back");
        assert!(said.contains(&"status 404"));
        assert!(pages.read.iter().all(|note| !note.host.contains('/')));
    }

    #[test]
    fn an_added_site_is_read_at_its_root_and_only_its_own_links_followed() {
        let fake = Fake::new();
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        fake.page(
            "https://blog.example.org/",
            IP,
            "<a href=\"/2026/post\">a</a><a href=\"https://other.example.net/x\">b</a><a href=\"https://www.anthropic.com/news/z\">c</a>",
        );
        fake.page("https://blog.example.org/2026/post", IP, "<p>a post</p>");
        fake.page("https://www.anthropic.com/news/z", IP, "<p>z</p>");
        let pages = read(&fake, &["blog.example.org".to_owned()]);
        let urls: Vec<&str> = pages.pages.iter().map(|page| page.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://blog.example.org/",
                "https://blog.example.org/2026/post",
                "https://www.anthropic.com/news/z"
            ]
        );
        assert!(
            !fake
                .fetched()
                .iter()
                .any(|url| url.contains("other.example.net"))
        );
    }

    #[test]
    fn a_site_that_is_not_a_public_name_is_refused_without_a_request() {
        let fake = Fake::new();
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        let pages = read(&fake, &["localhost".to_owned(), "127.0.0.1".to_owned()]);
        assert!(pages.pages.is_empty());
        assert!(
            !fake
                .fetched()
                .iter()
                .any(|url| url.contains("localhost") || url.contains("127.0.0.1"))
        );
        assert!(
            pages
                .read
                .iter()
                .filter(|note| note.host == "refused")
                .count()
                >= 2
        );
    }

    #[test]
    fn every_request_goes_to_a_fixed_index_or_a_link_found_on_one() {
        let fake = Fake::new();
        for index in INDEXES.iter() {
            fake.answer(index.url, "404 160.79.104.10 ", Some("none"));
        }
        read(&fake, &[]);
        let fetched = fake.fetched();
        assert_eq!(fetched.len(), INDEXES.len());
        for (asked, index) in fetched.iter().zip(INDEXES.iter()) {
            assert_eq!(asked, index.url);
        }
    }
}
