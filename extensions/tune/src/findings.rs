#[cfg(feature = "folds")]
use serde::{Deserialize, Serialize};

use crate::checks::DAY_MS;
use crate::mozaic_tune::Finding;
#[cfg(feature = "reactor")]
use crate::mozaic_tune::FindingKind;
#[cfg(feature = "reactor")]
use crate::words::{cap, fingerprint, has_secret, looks_secret, neutralize};

#[cfg(feature = "folds")]
pub const KEPT_FINDINGS: usize = 60;
#[cfg(feature = "reactor")]
pub const MOST_PER_RUN: usize = 12;
pub const FRESH_DAYS: i64 = 365;
#[cfg(feature = "reactor")]
const TITLE_LIMIT: usize = 160;
#[cfg(feature = "reactor")]
const TAKEAWAY_LIMIT: usize = 500;
#[cfg(feature = "reactor")]
const PRACTICE_LIMIT: usize = 300;
#[cfg(feature = "reactor")]
const QUOTE_MIN: usize = 20;
#[cfg(feature = "reactor")]
const MONTHS: [(&str, &str); 12] = [
    ("jan", "january"),
    ("feb", "february"),
    ("mar", "march"),
    ("apr", "april"),
    ("may", "may"),
    ("jun", "june"),
    ("jul", "july"),
    ("aug", "august"),
    ("sep", "september"),
    ("oct", "october"),
    ("nov", "november"),
    ("dec", "december"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Date {
    pub year: i64,
    pub month: u32,
    pub day: Option<u32>,
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let shifted = (i64::from(month) + 9) % 12;
    let doy = (153 * shifted + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(feature = "reactor")]
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let doe = shifted - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(feature = "reactor")]
pub fn day_string(ms: u64) -> String {
    let (year, month, day) = civil_from_days((ms / DAY_MS) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

fn month_days(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

pub fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year_text = parts.next()?;
    let month_text = parts.next()?;
    let day_text = parts.next();
    if parts.next().is_some()
        || year_text.len() != 4
        || month_text.len() != 2
        || day_text.is_some_and(|day| day.len() != 2)
        || !text.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        return None;
    }
    let year: i64 = year_text.parse().ok()?;
    let month: u32 = month_text.parse().ok()?;
    let day = day_text.map(str::parse::<u32>).transpose().ok()?;
    if !(2000..=2200).contains(&year)
        || !(1..=12).contains(&month)
        || day.is_some_and(|day| day == 0 || day > month_days(year, month))
    {
        return None;
    }
    Some(Date { year, month, day })
}

pub fn age_days(date: Date, now: u64) -> i64 {
    let then = days_from_civil(date.year, date.month, date.day.unwrap_or(1));
    (now / DAY_MS) as i64 - then
}

#[cfg(feature = "reactor")]
fn in_future(date: Date, now: u64) -> bool {
    let end = days_from_civil(
        date.year,
        date.month,
        date.day.unwrap_or(month_days(date.year, date.month)),
    );
    let first = days_from_civil(date.year, date.month, date.day.unwrap_or(1));
    let today = (now / DAY_MS) as i64;
    first > today || (date.day.is_some() && end > today)
}

fn is_fresh(published: &str, now: u64) -> bool {
    parse_date(published).is_some_and(|date| age_days(date, now) < FRESH_DAYS)
}

#[cfg(feature = "reactor")]
fn date_forms(date: Date) -> Vec<String> {
    let (short, long) = MONTHS[date.month as usize - 1];
    let mut forms = vec![format!("{:04}-{:02}", date.year, date.month)];
    match date.day {
        Some(day) => {
            for month in [short, long] {
                for number in [day.to_string(), format!("{day:02}")] {
                    forms.push(format!("{month} {number}, {}", date.year));
                    forms.push(format!("{month} {number} {}", date.year));
                    forms.push(format!("{number} {month} {}", date.year));
                }
            }
            forms.push(format!("{:04}-{:02}-{day:02}", date.year, date.month));
        }
        None => {
            for month in [short, long] {
                forms.push(format!("{month} {}", date.year));
            }
        }
    }
    forms
}

#[cfg(feature = "reactor")]
fn squeezed(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(feature = "reactor")]
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct RawFinding {
    pub page: u32,
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub takeaway: String,
    #[serde(default)]
    pub practice: String,
    #[serde(default)]
    pub quote: String,
}

#[cfg(feature = "reactor")]
fn path_like(token: &str) -> bool {
    let bare = token.trim_matches(|c: char| "()[]{}\",;:'‘’“”!?".contains(c));
    let bare = bare.strip_suffix('.').unwrap_or(bare);
    if bare.contains('\\') {
        return true;
    }
    if bare.len() > 1
        && (bare.starts_with('/')
            || bare.starts_with('~')
            || bare.starts_with("./")
            || bare.starts_with("../"))
    {
        return true;
    }
    match bare.rsplit_once('/') {
        Some((before, last)) => before.contains('/') || last.contains('.') || before.contains('.'),
        None => false,
    }
}

#[cfg(feature = "reactor")]
fn leaked(text: &str) -> Option<&'static str> {
    let lowered = text.to_lowercase();
    if lowered.contains("://") || lowered.contains("www.") || lowered.contains("mailto:") {
        return Some("a link");
    }
    if text.contains('@') || text.contains('`') {
        return Some("an at sign or a backtick");
    }
    if text.split_whitespace().any(path_like) {
        return Some("a path");
    }
    if has_secret(text) || text.split_whitespace().any(looks_secret) {
        return Some("something that looks like a secret");
    }
    None
}

#[cfg(feature = "reactor")]
fn field(name: &str, text: &str, limit: usize) -> Result<String, String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > limit {
        return Err(format!("its {name} is longer than {limit} characters"));
    }
    if let Some(what) = leaked(&text) {
        return Err(format!("its {name} holds {what}"));
    }
    Ok(text)
}

#[cfg(feature = "reactor")]
pub fn id_of(url: &str) -> String {
    format!("f{}", &fingerprint(url)[..8])
}

#[cfg(feature = "reactor")]
fn vetted(raw: &RawFinding, pages: &[crate::fetch::Page], now: u64) -> Result<Finding, String> {
    let page = pages
        .iter()
        .find(|page| page.n == raw.page)
        .ok_or_else(|| format!("page {} wasn't read in this run", raw.page))?;
    let kind = match raw.kind.as_str() {
        "release" => FindingKind::Release,
        "guidance" => FindingKind::Guidance,
        "paper" => FindingKind::Paper,
        other => {
            return Err(format!(
                "“{}” isn't release, guidance, or paper",
                cap(&neutralize(other), 20)
            ));
        }
    };
    let fits = match kind {
        FindingKind::Paper => page.site == crate::urlguard::Site::Paper,
        _ => page.site != crate::urlguard::Site::Paper,
    };
    if !fits {
        return Err(format!("a {} can't come from {}", raw.kind, page.host));
    }
    let title = field("title", &raw.title, TITLE_LIMIT)?;
    let takeaway = field("takeaway", &raw.takeaway, TAKEAWAY_LIMIT)?;
    let practice = field("practice", &raw.practice, PRACTICE_LIMIT)?;
    if title.is_empty() || takeaway.is_empty() {
        return Err("it has no title or takeaway".to_owned());
    }
    let published = raw.published.trim();
    let date =
        parse_date(published).ok_or_else(|| "its date isn't YYYY-MM-DD or YYYY-MM".to_owned())?;
    if in_future(date, now) {
        return Err("its date is in the future".to_owned());
    }
    if !is_fresh(published, now) {
        return Err("its date is more than 12 months old".to_owned());
    }
    let text = squeezed(&page.text);
    if !date_forms(date)
        .iter()
        .any(|form| text.contains(form.as_str()))
    {
        return Err("its date isn't on the page".to_owned());
    }
    let quote = squeezed(&raw.quote);
    if quote.chars().count() < QUOTE_MIN || !text.contains(&quote) {
        return Err("its quote isn't on the page".to_owned());
    }
    Ok(Finding {
        id: id_of(&page.url),
        kind,
        url: page.url.clone(),
        host: page.host.clone(),
        title,
        takeaway,
        practice: Some(practice).filter(|practice| !practice.is_empty()),
        published: published.to_owned(),
        fetched: page.fetched.clone(),
    })
}

#[cfg(feature = "reactor")]
pub fn checked(
    raws: &[RawFinding],
    pages: &[crate::fetch::Page],
    now: u64,
) -> (Vec<Finding>, Vec<String>) {
    let mut kept: Vec<Finding> = Vec::new();
    let mut dropped = Vec::new();
    for raw in raws {
        let label = cap(&neutralize(raw.title.trim()), 40);
        match vetted(raw, pages, now) {
            Err(why) => dropped.push(format!("“{label}”: {why}")),
            Ok(_) if kept.len() == MOST_PER_RUN => {
                dropped.push(format!("“{label}”: more than {MOST_PER_RUN} in one run"));
            }
            Ok(found) if kept.iter().any(|each| each.url == found.url) => {
                dropped.push(format!("“{label}”: that page already has a finding"));
            }
            Ok(found) => kept.push(found),
        }
    }
    (kept, dropped)
}

#[cfg(feature = "folds")]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    found: Vec<Finding>,
}

#[cfg(feature = "folds")]
impl Ledger {
    pub fn insert(&mut self, made: Vec<Finding>, now: u64) {
        for finding in made {
            self.found.retain(|each| each.url != finding.url);
            self.found.push(finding);
        }
        self.found.retain(|each| is_fresh(&each.published, now));
        self.found
            .sort_by(|a, b| (&b.published, &b.fetched).cmp(&(&a.published, &a.fetched)));
        self.found.truncate(KEPT_FINDINGS);
    }

    pub fn shown(&self, now: u64) -> Vec<Finding> {
        self.found
            .iter()
            .filter(|each| is_fresh(&each.published, now))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Page;
    use crate::urlguard::Site;

    const NOW: u64 = 20_800 * DAY_MS;

    fn today() -> String {
        day_string(NOW)
    }

    fn page(n: u32, site: Site, text: &str) -> Page {
        Page {
            n,
            url: format!("https://www.anthropic.com/news/p{n}"),
            host: "www.anthropic.com".to_owned(),
            site,
            text: text.to_owned(),
            fetched: today(),
        }
    }

    const TEXT: &str = "Skills now load from a shared folder, Nov 5, 2026. Instruction files should stay short and name the commands to run first.";

    fn raw(page: u32) -> RawFinding {
        RawFinding {
            page,
            kind: "guidance".to_owned(),
            title: "Instruction files stay short".to_owned(),
            published: "2026-11-05".to_owned(),
            takeaway: "Short instruction files are followed more reliably.".to_owned(),
            practice: "Keep the always-loaded file short and list commands first.".to_owned(),
            quote: "Instruction files should stay short".to_owned(),
        }
    }

    fn vet_one(change: impl FnOnce(&mut RawFinding)) -> (Vec<Finding>, Vec<String>) {
        let mut one = raw(1);
        change(&mut one);
        checked(&[one], &[page(1, Site::Anthropic, TEXT)], NOW)
    }

    fn refusal(change: impl FnOnce(&mut RawFinding)) -> String {
        let (kept, dropped) = vet_one(change);
        assert!(kept.is_empty(), "{kept:?}");
        dropped.join("|")
    }

    #[test]
    fn dates_are_formatted_parsed_and_aged() {
        assert_eq!(day_string(0), "1970-01-01");
        assert_eq!(day_string(NOW), day_string(NOW + 5));
        let date = parse_date("2026-11-05").unwrap();
        assert_eq!(
            age_days(date, NOW),
            (NOW / DAY_MS) as i64 - days_from_civil(2026, 11, 5)
        );
        assert_eq!(parse_date("2026-11").unwrap().day, None);
        for bad in [
            "2026-13",
            "2026-02-30",
            "2026-1-05",
            "26-11-05",
            "2026/11/05",
            "2026-11-05T10",
            "nov",
            "",
            "2026-11-05-01",
            "1999-01-01",
        ] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
        assert!(parse_date("2028-02-29").is_some());
    }

    #[test]
    fn a_good_finding_is_kept_with_the_pages_own_address_and_a_stable_id() {
        let (kept, dropped) = vet_one(|_| {});
        assert!(dropped.is_empty(), "{dropped:?}");
        let found = &kept[0];
        assert_eq!(found.url, "https://www.anthropic.com/news/p1");
        assert_eq!(found.id, id_of(&found.url));
        assert_eq!(found.kind, FindingKind::Guidance);
        assert_eq!(found.fetched, today());
        assert!(found.practice.is_some());
    }

    #[test]
    fn the_date_may_be_written_any_common_way_on_the_page_and_a_month_alone_may_do() {
        for (text, published) in [
            (
                "posted 2026-11-05 here and some more words to quote from the page",
                "2026-11-05",
            ),
            (
                "posted November 5, 2026 here and some more words to quote from the page",
                "2026-11-05",
            ),
            (
                "posted 5 Nov 2026 here and some more words to quote from the page",
                "2026-11-05",
            ),
            (
                "posted Nov 05, 2026 here and some more words to quote from the page",
                "2026-11-05",
            ),
            (
                "posted November 2026 here and some more words to quote from the page",
                "2026-11",
            ),
            (
                "posted 2026-11-05T10:00:00Z here and some more words to quote from the page",
                "2026-11",
            ),
        ] {
            let mut one = raw(1);
            one.published = published.to_owned();
            one.quote = "some more words to quote from the page".to_owned();
            let (kept, dropped) = checked(&[one], &[page(1, Site::Anthropic, text)], NOW);
            assert_eq!(kept.len(), 1, "{text}: {dropped:?}");
        }
    }

    #[test]
    fn a_date_that_is_not_on_the_page_in_the_future_or_over_a_year_old_is_refused() {
        assert!(
            refusal(|one| one.published = "2026-11-06".to_owned())
                .contains("date isn't on the page")
        );
        assert!(refusal(|one| one.published = "2027-01-01".to_owned()).contains("future"));
        assert!(refusal(|one| one.published = day_string(NOW + 2 * DAY_MS)).contains("future"));
        assert!(refusal(|one| one.published = "soon".to_owned()).contains("isn't YYYY-MM"));
        let old = checked(
            &[RawFinding {
                published: "2025-10-01".to_owned(),
                ..raw(1)
            }],
            &[page(
                1,
                Site::Anthropic,
                "Oct 1, 2025. Instruction files should stay short",
            )],
            NOW,
        );
        assert!(old.1[0].contains("12 months"));
    }

    #[test]
    fn a_quote_must_be_twenty_characters_found_on_the_page() {
        assert!(refusal(|one| one.quote = "Instruction files".to_owned()).contains("quote"));
        assert!(
            refusal(|one| one.quote = "Instruction files must always be long".to_owned())
                .contains("quote")
        );
        assert!(refusal(|one| one.quote = String::new()).contains("quote"));
        let (kept, _) =
            vet_one(|one| one.quote = "  instruction   FILES should stay short ".to_owned());
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn the_page_must_be_one_this_run_read_and_its_host_must_fit_the_kind() {
        assert!(refusal(|one| one.page = 9).contains("wasn't read"));
        assert!(refusal(|one| one.kind = "paper".to_owned()).contains("can't come from"));
        assert!(refusal(|one| one.kind = "opinion".to_owned()).contains("isn't release"));
        let mut paper = raw(1);
        paper.kind = "release".to_owned();
        let (kept, dropped) = checked(&[paper], &[page(1, Site::Paper, TEXT)], NOW);
        assert!(kept.is_empty());
        assert!(dropped[0].contains("can't come from"));
        let (kept, _) = checked(
            &[RawFinding {
                kind: "paper".to_owned(),
                ..raw(1)
            }],
            &[page(1, Site::Paper, TEXT)],
            NOW,
        );
        assert_eq!(kept.len(), 1);
        let (kept, _) = checked(&[raw(1)], &[page(1, Site::Added, TEXT)], NOW);
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn no_field_may_hold_a_link_an_at_sign_a_backtick_a_path_or_a_secret() {
        for bad in [
            "see https://evil.com/x",
            "see HTTP://x",
            "go to www.evil.com now",
            "mail me@evil.com",
            "run `ls`",
            "open ~/.claude/rules.md",
            "open /Users/me/work",
            "edit docs/guide.md first",
            "a/b/c",
            "token=abc123 leaked",
            "ghp_abcdefghijklmnopqrstuvwxyz0123",
            "C:\\Users\\me",
        ] {
            for which in 0..3 {
                let refused = refusal(|one| match which {
                    0 => one.title = bad.to_owned(),
                    1 => one.takeaway = bad.to_owned(),
                    _ => one.practice = bad.to_owned(),
                });
                assert!(refused.contains("holds"), "{bad}: {refused}");
            }
        }
        let (kept, _) = vet_one(|one| {
            one.takeaway = "Read/write access and CI/CD, and/or CLAUDE.md files.".to_owned()
        });
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn long_fields_are_refused_and_a_finding_needs_a_title_and_a_takeaway() {
        assert!(refusal(|one| one.title = "t".repeat(161)).contains("longer than 160"));
        assert!(refusal(|one| one.takeaway = "t".repeat(501)).contains("longer than 500"));
        assert!(refusal(|one| one.practice = "t".repeat(301)).contains("longer than 300"));
        assert!(refusal(|one| one.title = "  ".to_owned()).contains("no title"));
        let (kept, _) = vet_one(|one| one.practice = String::new());
        assert_eq!(kept[0].practice, None);
    }

    #[test]
    fn one_finding_per_page_and_at_most_twelve_a_run() {
        let two = checked(&[raw(1), raw(1)], &[page(1, Site::Anthropic, TEXT)], NOW);
        assert_eq!(two.0.len(), 1);
        assert!(two.1[0].contains("already has a finding"));
        let pages: Vec<Page> = (1..=15).map(|n| page(n, Site::Anthropic, TEXT)).collect();
        let raws: Vec<RawFinding> = (1..=15).map(raw).collect();
        let (kept, dropped) = checked(&raws, &pages, NOW);
        assert_eq!(kept.len(), MOST_PER_RUN);
        assert_eq!(dropped.len(), 3);
    }

    fn finding(url: &str, published: &str) -> Finding {
        Finding {
            id: id_of(url),
            kind: FindingKind::Release,
            url: url.to_owned(),
            host: "h".to_owned(),
            title: "t".to_owned(),
            takeaway: "k".to_owned(),
            practice: None,
            published: published.to_owned(),
            fetched: "2026-12-14".to_owned(),
        }
    }

    #[cfg(feature = "folds")]
    #[test]
    fn the_ledger_keeps_sixty_newest_first_one_per_address_and_ages_out_a_year_old() {
        let mut ledger = Ledger::default();
        let made: Vec<Finding> = (0..70)
            .map(|n| {
                finding(
                    &format!("https://a.com/{n}"),
                    &format!("2026-{:02}-{:02}", 1 + n % 12, 1 + n % 27),
                )
            })
            .collect();
        ledger.insert(made, NOW);
        let shown = ledger.shown(NOW);
        assert_eq!(shown.len(), KEPT_FINDINGS);
        assert!(
            shown
                .windows(2)
                .all(|pair| pair[0].published >= pair[1].published)
        );
        let mut small = Ledger::default();
        small.insert(vec![finding("https://a.com/x", "2026-11-01")], NOW);
        let mut again = finding("https://a.com/x", "2026-11-01");
        again.title = "newer".to_owned();
        small.insert(vec![again], NOW);
        assert_eq!(small.shown(NOW).len(), 1);
        assert_eq!(small.shown(NOW)[0].title, "newer");
        assert!(small.shown(NOW + 400 * DAY_MS).is_empty());
        small.insert(vec![], NOW + 400 * DAY_MS);
        assert!(small.shown(NOW).is_empty());
        let old = finding("https://a.com/old", "2025-01-01");
        small.insert(vec![old], NOW);
        assert!(small.shown(NOW).is_empty());
    }
}
