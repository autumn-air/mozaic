pub fn last_name(path: &str) -> &str {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
}

pub fn maker_said(project: Option<&str>, given: Option<&str>) -> String {
    given
        .or_else(|| project.map(last_name))
        .map_or_else(|| "Claude".to_owned(), |name| format!("Claude in {name}"))
}

pub const BUILD: &str = "mozaic:sketch/build-prototype";
pub const DROP: &str = "mozaic:sketch/drop-prototype";
const PLACE_MARK: &str = "#place-";

pub fn place_address(file: &str, index: usize) -> String {
    format!("{file}{PLACE_MARK}{index}")
}

pub fn file_of(address: &str) -> &str {
    split_place(address).0
}

pub fn place_in(address: &str) -> Option<usize> {
    split_place(address).1
}

fn split_place(address: &str) -> (&str, Option<usize>) {
    match address.rsplit_once(PLACE_MARK) {
        Some((file, index)) => match index.parse() {
            Ok(index) => (file, Some(index)),
            Err(_) => (address, None),
        },
        None => (address, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_the_file_with_the_places_number_after_a_mark() {
        let address = place_address("/s/ports.sketch.json", 2);
        assert_eq!(address, "/s/ports.sketch.json#place-2");
        assert_eq!(file_of(&address), "/s/ports.sketch.json");
        assert_eq!(place_in(&address), Some(2));
        assert_eq!(place_in("/s/ports.sketch.json"), None);
        assert_eq!(file_of("/s/a#place-x"), "/s/a#place-x");
    }
}
