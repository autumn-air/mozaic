use std::collections::BTreeMap;

use semver::Version;
use wit_parser::{
    AstItem, PackageId, PackageName, Resolve, Type, TypeDefKind, TypeOwner, UnresolvedPackageGroup,
    WorldItem,
};

use crate::uses::{OutOfRange, Range, Uses};

const USES: &str = "uses";
const OPTIONAL: &str = "optional";
const HEARD: [&str; 2] = ["reacts", "logs"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub package: String,
    pub optional: bool,
    pub installed: bool,
}

pub fn package_of(name: &PackageName) -> String {
    format!("{}:{}", name.namespace, name.name)
}

pub fn optional_packages(main: &UnresolvedPackageGroup) -> Vec<String> {
    let imported: Vec<_> = main
        .main
        .worlds
        .iter()
        .filter(|(_, world)| world.name == OPTIONAL)
        .flat_map(|(_, world)| world.imports.values())
        .filter_map(|item| match item {
            WorldItem::Interface { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    main.main
        .foreign_deps
        .iter()
        .filter(|(_, items)| {
            items.values().any(|(item, _)| match item {
                AstItem::Interface(id) => imported.contains(id),
                AstItem::World(_) => false,
            })
        })
        .map(|(name, _)| package_of(name))
        .collect()
}

pub struct Settled {
    pub text: String,
    pub missing: Vec<String>,
    pub out_of_range: Option<OutOfRange>,
}

pub fn settled(
    text: &str,
    main: &UnresolvedPackageGroup,
    available: &[PackageName],
    optional: &[String],
    uses: &Uses,
) -> Settled {
    let mut text = text.to_owned();
    let mut missing = Vec::new();
    let mut outside = Vec::new();
    for wanted in main.main.foreign_deps.keys() {
        let package = package_of(wanted);
        let pinned = wanted.version.as_ref();
        let range = pinned.and(uses.range(&package));
        if range.is_none() && available.contains(wanted) {
            continue;
        }
        let versions: Vec<&Version> = available
            .iter()
            .filter(|have| package_of(have) == package)
            .filter_map(|have| have.version.as_ref())
            .collect();
        let fits = pinned.and_then(|pinned| match range {
            Some(range) => in_range(range, pinned, &versions),
            None => versions.iter().copied().find(|have| caret(pinned, have)),
        });
        if fits.is_none() && optional.contains(&package) {
            text = without(&text, &package);
            missing.push(package);
            continue;
        }
        let newest = range.and(versions.iter().copied().max());
        if let (None, Some(range)) = (fits, range) {
            outside.push(OutOfRange::new(&package, range, newest));
        }
        if let (Some(from), Some(to)) = (pinned, fits.or(newest)) {
            text = repinned(&text, &package, &from.to_string(), &to.to_string());
        }
    }
    Settled {
        text,
        missing,
        out_of_range: outside.into_iter().min_by(|a, b| a.package.cmp(&b.package)),
    }
}

fn in_range<'a>(range: &Range, pinned: &Version, versions: &[&'a Version]) -> Option<&'a Version> {
    let held = || versions.iter().copied().filter(|have| range.holds(have));
    held().find(|have| *have == pinned).or_else(|| held().max())
}

pub(crate) fn caret(wanted: &Version, have: &Version) -> bool {
    let same = if wanted.major == 0 {
        have.major == 0 && have.minor == wanted.minor
    } else {
        have.major == wanted.major
    };
    same && have >= wanted
}

fn statements(text: &str, package: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for keyword in ["use ", "import "] {
        let mut from = 0;
        while let Some(at) = text[from..].find(keyword).map(|at| at + from) {
            from = at + keyword.len();
            let starts_word = text[..at]
                .chars()
                .next_back()
                .is_none_or(|before| before.is_whitespace() || before == '{');
            let names = text[from..]
                .trim_start()
                .starts_with(&format!("{package}/"));
            if let (true, true, Some(end)) = (starts_word, names, text[at..].find(';')) {
                found.push((at, at + end + 1));
            }
        }
    }
    found
}

fn without(text: &str, package: &str) -> String {
    let mut found = statements(text, package);
    found.sort_unstable();
    let mut kept = text.to_owned();
    for (start, end) in found.into_iter().rev() {
        kept.replace_range(start..end, "");
    }
    kept
}

fn repinned(text: &str, package: &str, from: &str, to: &str) -> String {
    let named = format!("{package}/");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(&named) {
        let after = at + named.len();
        let interface = rest[after..]
            .find(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
            .map_or(rest.len(), |end| after + end);
        out.push_str(&rest[..interface]);
        rest = &rest[interface..];
        let pinned = format!("@{from}");
        let tail = &rest[pinned.len().min(rest.len())..];
        let digit = |text: &str| text.starts_with(|next: char| next.is_ascii_digit());
        let ends = !digit(tail) && !(tail.starts_with('.') && digit(&tail[1..]));
        if rest.starts_with(&pinned) && ends {
            out.push('@');
            out.push_str(to);
            rest = &rest[pinned.len()..];
        }
    }
    out.push_str(rest);
    out
}

pub fn asked(resolve: &Resolve, package: PackageId) -> Vec<Used> {
    let own = package_of(&resolve.packages[package].name);
    let mut asked: BTreeMap<String, bool> = BTreeMap::new();
    for world in resolve.packages[package].worlds.values() {
        let world = &resolve.worlds[*world];
        if world.name != USES && world.name != OPTIONAL {
            continue;
        }
        for item in world.imports.values() {
            let WorldItem::Interface { id, .. } = item else {
                continue;
            };
            let interface = &resolve.interfaces[*id];
            let Some(other) = interface
                .package
                .filter(|_| !interface.functions.is_empty())
            else {
                continue;
            };
            let name = package_of(&resolve.packages[other].name);
            if name != own {
                *asked.entry(name).or_insert(true) &= world.name == OPTIONAL;
            }
        }
    }
    asked
        .into_iter()
        .map(|(package, optional)| Used {
            package,
            optional,
            installed: true,
        })
        .collect()
}

pub fn uses(
    resolve: &Resolve,
    package: PackageId,
    optional: &[String],
    missing: &[String],
) -> Vec<Used> {
    let own = package_of(&resolve.packages[package].name);
    let mut used: BTreeMap<String, bool> = BTreeMap::new();
    let mut note = |other: Option<PackageId>| {
        if let Some(other) = other {
            let name = package_of(&resolve.packages[other].name);
            if name != own {
                let optional = optional.contains(&name);
                used.entry(name).or_insert(optional);
            }
        }
    };
    let interfaces = &resolve.packages[package].interfaces;
    for heard in HEARD.iter().filter_map(|name| interfaces.get(*name)) {
        for typ in resolve.interfaces[*heard].types.values() {
            if let TypeDefKind::Type(Type::Id(original)) = resolve.types[*typ].kind
                && let TypeOwner::Interface(owner) = resolve.types[original].owner
            {
                note(resolve.interfaces[owner].package);
            }
        }
    }
    for world in resolve.packages[package].worlds.values() {
        let world = &resolve.worlds[*world];
        if world.name != USES && world.name != OPTIONAL {
            continue;
        }
        for item in world.imports.values() {
            if let WorldItem::Interface { id, .. } = item {
                note(resolve.interfaces[*id].package);
            }
        }
    }
    let mut uses: Vec<Used> = used
        .into_iter()
        .map(|(package, optional)| Used {
            package,
            optional,
            installed: true,
        })
        .collect();
    uses.extend(missing.iter().map(|package| Used {
        package: package.clone(),
        optional: true,
        installed: false,
    }));
    uses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_moves_to_a_compatible_version_and_no_further() {
        let at = |text: &str| Version::parse(text).unwrap();
        assert!(caret(&at("0.5.0"), &at("0.5.3")));
        assert!(!caret(&at("0.5.0"), &at("0.6.0")));
        assert!(!caret(&at("0.5.2"), &at("0.5.1")));
        assert!(caret(&at("1.2.0"), &at("1.9.0")));
        assert!(!caret(&at("1.2.0"), &at("2.0.0")));
        assert_eq!(
            repinned(
                "use mozaic:terminal/facts@0.5.0.{a};\nuse mozaic:terminal/facts@0.5.01.{b};\nimport mozaic:git/queries@0.5.0;",
                "mozaic:terminal",
                "0.5.0",
                "0.5.2"
            ),
            "use mozaic:terminal/facts@0.5.2.{a};\nuse mozaic:terminal/facts@0.5.01.{b};\nimport mozaic:git/queries@0.5.0;"
        );
    }

    #[test]
    fn a_missing_package_loses_every_use_and_import_of_it_and_nothing_else() {
        let wit = "interface reacts {\n  use mozaic:terminal/facts@0.5.0.{a};\n  use mozaic:agent/facts@0.8.0.{\n    b as c\n  };\n}\nworld optional {\n  import mozaic:agent/requests@0.8.0;\n}\n// reuse mozaic:agent/x\n";
        assert_eq!(
            without(wit, "mozaic:agent"),
            "interface reacts {\n  use mozaic:terminal/facts@0.5.0.{a};\n  \n}\nworld optional {\n  \n}\n// reuse mozaic:agent/x\n"
        );
    }
}
